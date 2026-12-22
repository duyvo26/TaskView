//! TaskView binary entry point. Author: duyvo26.

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(code) = taskview::cli::try_run(&args) {
        std::process::exit(code);
    }
    std::process::exit(taskview::app::run());
}
