//! Sampling engine for TaskView.
//!
//! [`Sampler`] produces a [`Snapshot`] from CPU, memory, GPU and temperature
//! sources. [`SamplerHandle`] runs it on a single background thread with a
//! condvar-free `mpsc` command channel so the UI can change cadence, pause on
//! sleep and shut it down cleanly.

pub mod cpu;
pub mod gpu;
pub mod memory;
pub mod sensors;
pub mod snapshot;

pub use snapshot::*;

use std::sync::Mutex;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use cpu::CpuSampler;
use gpu::GpuSampler;
use sensors::TempSampler;

/// Runtime sampling options controlled by the UI settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SampleOptions {
    /// Cadence of the sampler thread in milliseconds (clamped to 100..=10_000).
    pub interval_ms: u64,
    /// Minimum time between temperature reads in milliseconds (`0` = every sample).
    pub temp_interval_ms: u64,
    /// When true, a due temperature read refreshes all sensors (popover open / `--dump`).
    pub full_temps: bool,
}

impl Default for SampleOptions {
    fn default() -> Self {
        Self {
            interval_ms: 1000,
            temp_interval_ms: 3000,
            full_temps: false,
        }
    }
}

impl SampleOptions {
    fn interval(&self) -> Duration {
        Duration::from_millis(self.interval_ms.clamp(100, 10_000))
    }
}

#[derive(Clone, Copy, Debug)]
enum Command {
    SetOptions(SampleOptions),
    Pause,
    Resume,
    Shutdown,
}

/// Synchronous sampling engine. Owns the native source handles.
pub struct Sampler {
    cpu: CpuSampler,
    gpu: GpuSampler,
    temps: TempSampler,
}

impl Sampler {
    /// Initialises all sources. Unavailable sources simply yield `None` frames.
    pub fn new() -> Self {
        Self {
            cpu: CpuSampler::new(),
            gpu: GpuSampler::new(),
            temps: TempSampler::new(),
        }
    }

    /// Produces one frame.
    ///
    /// CPU, memory and GPU are refreshed on every call. Temperatures are
    /// throttled by `temp_interval_ms` and reuse the cached readings between
    /// reads; the first call always performs a full sensor read when HID is
    /// available.
    pub fn sample(&mut self, options: &SampleOptions) -> Snapshot {
        let cpu = self.cpu.sample();
        let memory = memory::sample();
        let gpu = self.gpu.sample();
        let temps = self
            .temps
            .sample(options.temp_interval_ms, options.full_temps);
        Snapshot {
            cpu,
            memory,
            gpu,
            temps,
        }
    }

    /// Discards delta baselines so the next frame does not include time spent
    /// asleep or paused.
    fn reset_baselines(&mut self) {
        self.cpu.reset();
        self.temps.reset();
    }

    /// Number of temperature sensors discovered at startup.
    #[allow(dead_code)]
    pub fn sensor_count(&self) -> usize {
        self.temps.sensor_count()
    }
}

impl Default for Sampler {
    fn default() -> Self {
        Self::new()
    }
}

/// Handle to the single background sampler thread.
pub struct SamplerHandle {
    cmd_tx: Sender<Command>,
    thread: Mutex<Option<JoinHandle<()>>>,
}

impl SamplerHandle {
    /// Spawns the sampler thread.
    ///
    /// `on_snapshot` is invoked from the sampler thread after every sample; it
    /// must not call AppKit. `stop()` joins the thread.
    pub fn spawn(
        options: SampleOptions,
        on_snapshot: Box<dyn Fn(Snapshot) + Send + 'static>,
    ) -> Self {
        let (cmd_tx, cmd_rx) = mpsc::channel::<Command>();
        let thread = thread::Builder::new()
            .name("taskview-sampler".to_string())
            .spawn(move || sampler_thread(options, cmd_rx, on_snapshot))
            .ok();
        Self {
            cmd_tx,
            thread: Mutex::new(thread),
        }
    }

    /// Updates cadence and temperature options; takes effect immediately.
    pub fn set_options(&self, options: SampleOptions) {
        let _ = self.cmd_tx.send(Command::SetOptions(options));
    }

    /// Stops sampling until [`Self::resume`] is called (used when sleeping).
    pub fn pause(&self) {
        let _ = self.cmd_tx.send(Command::Pause);
    }

    /// Resumes sampling and resets delta baselines.
    pub fn resume(&self) {
        let _ = self.cmd_tx.send(Command::Resume);
    }

    /// Signals shutdown and waits for the sampler thread to exit.
    pub fn stop(&self) {
        let _ = self.cmd_tx.send(Command::Shutdown);
        if let Ok(mut guard) = self.thread.lock()
            && let Some(handle) = guard.take()
        {
            let _ = handle.join();
        }
    }
}

impl Drop for SamplerHandle {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Body of the sampler thread: sample, notify, wait for the interval or a command.
fn sampler_thread(
    mut options: SampleOptions,
    cmd_rx: Receiver<Command>,
    on_snapshot: Box<dyn Fn(Snapshot) + Send + 'static>,
) {
    let mut sampler = Sampler::new();
    let mut paused = false;

    loop {
        // Drain queued commands before taking a sample.
        let mut shutdown = false;
        loop {
            match cmd_rx.try_recv() {
                Ok(Command::SetOptions(next)) => options = next,
                Ok(Command::Pause) => paused = true,
                Ok(Command::Resume) => {
                    if paused {
                        paused = false;
                        sampler.reset_baselines();
                    }
                }
                Ok(Command::Shutdown) => {
                    shutdown = true;
                    break;
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    shutdown = true;
                    break;
                }
            }
        }
        if shutdown {
            return;
        }

        if paused {
            // Block without sampling until resumed or shut down.
            loop {
                match cmd_rx.recv() {
                    Ok(Command::Resume) => {
                        paused = false;
                        sampler.reset_baselines();
                        break;
                    }
                    Ok(Command::SetOptions(next)) => options = next,
                    Ok(Command::Pause) => {}
                    Ok(Command::Shutdown) | Err(_) => return,
                }
            }
            // Resume immediately (no extra interval wait after waking).
            continue;
        }

        let snapshot = sampler.sample(&options);
        on_snapshot(snapshot);

        // Wait until the next tick, staying responsive to commands.
        let mut deadline = Instant::now() + options.interval();
        loop {
            let now = Instant::now();
            if now >= deadline {
                break;
            }
            match cmd_rx.recv_timeout(deadline.saturating_duration_since(now)) {
                Ok(Command::SetOptions(next)) => {
                    options = next;
                    deadline = Instant::now() + options.interval();
                }
                Ok(Command::Pause) => {
                    paused = true;
                    break;
                }
                Ok(Command::Resume) => {
                    // Already running: restart baselines and sample right away.
                    sampler.reset_baselines();
                    break;
                }
                Ok(Command::Shutdown) => return,
                Err(RecvTimeoutError::Timeout) => break,
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex as StdMutex};

    #[test]
    fn sampler_produces_a_frame() {
        let mut sampler = Sampler::new();
        let opts = SampleOptions {
            interval_ms: 1000,
            temp_interval_ms: 0,
            full_temps: true,
        };
        let first = sampler.sample(&opts);
        assert!(first.cpu.is_some(), "CPU ticks should be available");
        assert!(
            first.memory.is_some(),
            "memory statistics should be available"
        );
        if let Some(cpu) = &first.cpu {
            assert!(
                cpu.core_count() > 0,
                "at least one logical core is expected"
            );
            assert_eq!(cpu.total_pct, 0.0, "first frame has no delta yet");
        }
        if let Some(mem) = &first.memory {
            assert!(mem.total_bytes > 0, "hw.memsize should be available");
            assert!(mem.used_pct() > 0.0);
        }
        // Temperature sensors are optional: GitHub Actions runners and other
        // Macs may not expose IOHID sensors. The sampler must degrade to
        // `None` without panicking, so no assertion is made on `first.temps`.
        let _ = first.temps.is_some();
    }

    fn wait_for_frames(frames: &StdMutex<usize>, minimum: usize, timeout: Duration) -> bool {
        let start = Instant::now();
        while start.elapsed() < timeout {
            if *frames.lock().unwrap() >= minimum {
                return true;
            }
            thread::sleep(Duration::from_millis(20));
        }
        *frames.lock().unwrap() >= minimum
    }

    #[test]
    fn worker_thread_starts_pauses_and_stops() {
        let frames = Arc::new(StdMutex::new(0_usize));
        let sink = Arc::clone(&frames);
        let handle = SamplerHandle::spawn(
            SampleOptions {
                interval_ms: 100,
                temp_interval_ms: 0,
                full_temps: false,
            },
            Box::new(move |_| {
                *sink.lock().unwrap() += 1;
            }),
        );

        // Poll instead of relying on fixed sleeps so slow CI runners cannot make
        // the test flaky while the sampler thread is starting up.
        assert!(
            wait_for_frames(&frames, 2, Duration::from_secs(10)),
            "expected at least two samples"
        );

        handle.pause();
        // Let any in-flight sample finish and the Pause command be processed.
        thread::sleep(Duration::from_millis(400));
        let paused_count = *frames.lock().unwrap();
        thread::sleep(Duration::from_millis(400));
        assert_eq!(
            *frames.lock().unwrap(),
            paused_count,
            "no frames while paused"
        );

        handle.resume();
        assert!(
            wait_for_frames(&frames, paused_count + 1, Duration::from_secs(10)),
            "frames resume after resume()"
        );

        handle.stop();
        let stopped_count = *frames.lock().unwrap();
        thread::sleep(Duration::from_millis(300));
        assert_eq!(
            *frames.lock().unwrap(),
            stopped_count,
            "no frames after stop()"
        );
    }
}
