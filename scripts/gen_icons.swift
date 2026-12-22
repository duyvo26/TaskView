#!/usr/bin/env swift
// gen_icons.swift - programmatic icon generator for TaskView.
//
// Generates:
//   assets/icons/{cpu,ram,gpu,temp}.pdf   18x18 pt vector template glyphs (menu bar + popover)
//   assets/AppIcon-1024.png               1024x1024 master app icon
//   assets/AppIcon.icns                   macOS icon bundle (via iconutil)
//
// Usage: gen_icons <project-root>   (defaults to current working directory)
// Author: duyvo26

import CoreGraphics
import Foundation
import ImageIO

// MARK: - Helpers

let colorSpace = CGColorSpaceCreateDeviceRGB()
let fileManager = FileManager.default

func rgba(_ r: CGFloat, _ g: CGFloat, _ b: CGFloat, _ a: CGFloat = 1.0) -> CGColor {
    return CGColor(colorSpace: colorSpace, components: [r, g, b, a])!
}

func fail(_ message: String) -> Never {
    FileHandle.standardError.write(Data(("error: " + message + "\n").utf8))
    exit(1)
}

func line(_ ctx: CGContext, _ x1: CGFloat, _ y1: CGFloat, _ x2: CGFloat, _ y2: CGFloat) {
    ctx.move(to: CGPoint(x: x1, y: y1))
    ctx.addLine(to: CGPoint(x: x2, y: y2))
    ctx.strokePath()
}

func roundedRect(_ x: CGFloat, _ y: CGFloat, _ w: CGFloat, _ h: CGFloat, _ r: CGFloat) -> CGPath {
    return CGPath(
        roundedRect: CGRect(x: x, y: y, width: w, height: h),
        cornerWidth: r,
        cornerHeight: r,
        transform: nil
    )
}

// MARK: - Glyphs (drawn in an 18x18 pt grid, y axis pointing down)

/// CPU chip: rounded die, inner square, three pins per side.
func drawCPU(_ ctx: CGContext) {
    ctx.addPath(roundedRect(4.6, 4.6, 8.8, 8.8, 1.7))
    ctx.strokePath()

    ctx.addPath(roundedRect(7.35, 7.35, 3.3, 3.3, 0.6))
    ctx.fillPath()

    for p: CGFloat in [6.4, 9.0, 11.6] {
        line(ctx, p, 2.0, p, 4.6)
        line(ctx, p, 13.4, p, 16.0)
        line(ctx, 2.0, p, 4.6, p)
        line(ctx, 13.4, p, 16.0, p)
    }
}

/// RAM module: DIMM stick with four memory chips and five edge contacts.
func drawRAM(_ ctx: CGContext) {
    ctx.addPath(roundedRect(1.8, 3.8, 14.4, 9.2, 1.4))
    ctx.strokePath()

    let chipW: CGFloat = 2.2
    let chipH: CGFloat = 3.2
    let gap: CGFloat = 0.7
    let startX: CGFloat = 1.8 + (14.4 - (4 * chipW + 3 * gap)) / 2.0
    for i in 0..<4 {
        let x = startX + CGFloat(i) * (chipW + gap)
        ctx.addPath(roundedRect(x, 5.7, chipW, chipH, 0.45))
        ctx.fillPath()
    }

    for x: CGFloat in [3.7, 6.35, 9.0, 11.65, 14.3] {
        line(ctx, x, 13.1, x, 15.9)
    }
}

/// GPU card: rounded card body with a fan ring and two vent slots.
func drawGPU(_ ctx: CGContext) {
    ctx.addPath(roundedRect(1.7, 4.0, 14.6, 10.2, 2.0))
    ctx.strokePath()

    // Fan ring + hub
    let fanCenter = CGPoint(x: 8.3, y: 9.1)
    ctx.addEllipse(in: CGRect(x: fanCenter.x - 2.5, y: fanCenter.y - 2.5, width: 5.0, height: 5.0))
    ctx.strokePath()
    ctx.addEllipse(in: CGRect(x: fanCenter.x - 0.95, y: fanCenter.y - 0.95, width: 1.9, height: 1.9))
    ctx.fillPath()

    // Vent slots on the right side of the card
    line(ctx, 12.4, 7.5, 15.0, 7.5)
    line(ctx, 12.4, 10.7, 15.0, 10.7)
}

/// Thermometer: outlined stem, solid bulb, mercury column and two ticks.
func drawTemp(_ ctx: CGContext) {
    // Stem outline
    ctx.addPath(roundedRect(7.2, 1.7, 3.6, 11.3, 1.8))
    ctx.strokePath()

    // Mercury column
    ctx.setLineWidth(1.1)
    line(ctx, 9.0, 5.6, 9.0, 12.6)
    ctx.setLineWidth(1.5)

    // Solid bulb (covers the bottom of the stem outline)
    ctx.addEllipse(in: CGRect(x: 9.0 - 2.95, y: 13.2 - 2.95, width: 5.9, height: 5.9))
    ctx.fillPath()

    // Ticks
    line(ctx, 11.9, 5.4, 13.4, 5.4)
    line(ctx, 11.9, 8.0, 13.4, 8.0)
}

func styleGlyph(_ ctx: CGContext) {
    ctx.setLineWidth(1.5)
    ctx.setLineCap(.round)
    ctx.setLineJoin(.round)
}

// MARK: - PDF export

func writePDF(url: URL, draw: (CGContext) -> Void) {
    var box = CGRect(x: 0, y: 0, width: 18, height: 18)
    guard let consumer = CGDataConsumer(url: url as CFURL),
          let ctx = CGContext(consumer: consumer, mediaBox: &box, nil)
    else {
        fail("cannot create PDF context for \(url.lastPathComponent)")
    }

    ctx.beginPDFPage(nil)

    // Flip to a top-left origin so the glyph code can use y-down coordinates.
    ctx.translateBy(x: 0, y: 18)
    ctx.scaleBy(x: 1, y: -1)

    ctx.setFillColor(rgba(0, 0, 0))
    ctx.setStrokeColor(rgba(0, 0, 0))
    styleGlyph(ctx)
    draw(ctx)

    ctx.endPDFPage()
    ctx.closePDF()
    normalize_pdf_dates(url)
}

// Quartz always embeds the current time in /CreationDate and /ModDate. Rewriting
// the 14-digit timestamp in place (same byte length, so PDF xref offsets stay
// valid) makes regenerated glyphs byte-identical across builds, keeping the git
// working tree clean after `bundle.sh`.
func normalize_pdf_dates(_ url: URL) {
    guard var bytes = try? [UInt8](Data(contentsOf: url)) else {
        fail("cannot read back PDF \(url.lastPathComponent)")
    }
    let stamp = Array("20260101000000".utf8)
    var i = 0
    while i + 16 <= bytes.count {
        if bytes[i] == 0x44 && bytes[i + 1] == 0x3A { // "D:"
            var is_digits = true
            for k in 0..<14 where bytes[i + 2 + k] < 0x30 || bytes[i + 2 + k] > 0x39 {
                is_digits = false
                break
            }
            if is_digits {
                for k in 0..<14 { bytes[i + 2 + k] = stamp[k] }
                i += 16
                continue
            }
        }
        i += 1
    }

    // Quartz also derives a random trailer /ID from the document; zeroing the
    // hex digits keeps the same byte length and a valid cross-reference table.
    let marker = Array("/ID [".utf8)
    var j = 0
    while j + marker.count <= bytes.count {
        if bytes[j] == marker[0] && Array(bytes[j..<(j + marker.count)]) == marker {
            var k = j + marker.count
            let limit = min(bytes.count, k + 128)
            while k < limit && bytes[k] != 0x5D { // ']'
                let b = bytes[k]
                let is_hex = (b >= 0x30 && b <= 0x39) || (b >= 0x41 && b <= 0x46) || (b >= 0x61 && b <= 0x66)
                if is_hex { bytes[k] = 0x30 } // '0'
                k += 1
            }
            j = k
            continue
        }
        j += 1
    }

    do {
        try Data(bytes).write(to: url, options: .atomic)
    } catch {
        fail("cannot normalize PDF dates in \(url.lastPathComponent): \(error)")
    }
}

// MARK: - App icon (1024x1024)

func writePNG(url: URL, image: CGImage) {
    guard let dest = CGImageDestinationCreateWithURL(url as CFURL, "public.png" as CFString, 1, nil) else {
        fail("cannot create PNG destination for \(url.path)")
    }
    CGImageDestinationAddImage(dest, image, nil)
    if !CGImageDestinationFinalize(dest) {
        fail("cannot write PNG \(url.path)")
    }
}

func makeIconImage() -> CGImage {
    let size = 1024
    guard let ctx = CGContext(
        data: nil,
        width: size,
        height: size,
        bitsPerComponent: 8,
        bytesPerRow: 0,
        space: colorSpace,
        bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue
    ) else {
        fail("cannot create bitmap context")
    }

    ctx.clear(CGRect(x: 0, y: 0, width: size, height: size))
    ctx.setShouldAntialias(true)
    ctx.interpolationQuality = .high

    // macOS style grid: 824x824 rounded square inset 100 px.
    let body = CGRect(x: 100, y: 100, width: 824, height: 824)
    let bodyRadius: CGFloat = 185
    let bodyPath = CGPath(roundedRect: body, cornerWidth: bodyRadius, cornerHeight: bodyRadius, transform: nil)

    // Soft drop shadow under the body.
    ctx.saveGState()
    ctx.setShadow(offset: CGSize(width: 0, height: -22), blur: 46, color: rgba(0, 0, 0, 0.55))
    ctx.addPath(bodyPath)
    ctx.setFillColor(rgba(0.04, 0.06, 0.11, 1.0))
    ctx.fillPath()
    ctx.restoreGState()

    // Body background gradient (top-left lighter to bottom-right darker).
    ctx.saveGState()
    ctx.addPath(bodyPath)
    ctx.clip()

    let bgColors = [
        rgba(0.16, 0.21, 0.33),
        rgba(0.07, 0.10, 0.18),
        rgba(0.035, 0.05, 0.09),
    ] as CFArray
    let bgLocations: [CGFloat] = [0.0, 0.5, 1.0]
    if let bgGrad = CGGradient(colorsSpace: colorSpace, colors: bgColors, locations: bgLocations) {
        ctx.drawLinearGradient(
            bgGrad,
            start: CGPoint(x: body.minX, y: body.maxY),
            end: CGPoint(x: body.maxX, y: body.minY),
            options: []
        )
    }

    // Soft top sheen.
    let sheenColors = [rgba(1, 1, 1, 0.16), rgba(1, 1, 1, 0.0)] as CFArray
    if let sheen = CGGradient(colorsSpace: colorSpace, colors: sheenColors, locations: [0.0, 1.0]) {
        ctx.drawLinearGradient(
            sheen,
            start: CGPoint(x: body.midX, y: body.maxY),
            end: CGPoint(x: body.midX, y: body.midY - 40),
            options: []
        )
    }

    // Metric tiles, 2x2 grid.
    let tile: CGFloat = 300
    let gap: CGFloat = 44
    let startX: CGFloat = body.minX + (body.width - (2 * tile + gap)) / 2.0
    let startY: CGFloat = body.minY + (body.height - (2 * tile + gap)) / 2.0
    let lowerY = startY
    let upperY = startY + tile + gap

    let accents: [(CGRect, CGColor, (CGContext) -> Void)] = [
        (CGRect(x: startX, y: upperY, width: tile, height: tile), rgba(1.0, 0.71, 0.28), drawCPU),
        (CGRect(x: startX + tile + gap, y: upperY, width: tile, height: tile), rgba(0.25, 0.88, 0.66), drawRAM),
        (CGRect(x: startX, y: lowerY, width: tile, height: tile), rgba(0.50, 0.56, 1.0), drawGPU),
        (CGRect(x: startX + tile + gap, y: lowerY, width: tile, height: tile), rgba(1.0, 0.42, 0.48), drawTemp),
    ]

    let tileRadius: CGFloat = 66
    for (rect, accent, glyph) in accents {
        let tilePath = CGPath(roundedRect: rect, cornerWidth: tileRadius, cornerHeight: tileRadius, transform: nil)

        // Tile glass fill + accent glow.
        ctx.saveGState()
        ctx.addPath(tilePath)
        ctx.clip()
        ctx.setFillColor(rgba(1, 1, 1, 0.055))
        ctx.fill(rect)
        let glowColors = [
            accent.copy(alpha: 0.30)!,
            accent.copy(alpha: 0.07)!,
            accent.copy(alpha: 0.02)!,
        ] as CFArray
        if let glow = CGGradient(colorsSpace: colorSpace, colors: glowColors, locations: [0.0, 0.55, 1.0]) {
            let center = CGPoint(x: rect.midX, y: rect.midY)
            ctx.drawRadialGradient(
                glow,
                startCenter: center,
                startRadius: 0,
                endCenter: center,
                endRadius: tile * 0.62,
                options: []
            )
        }
        ctx.restoreGState()

        // Accent border.
        let inset = rect.insetBy(dx: 2.5, dy: 2.5)
        ctx.addPath(CGPath(roundedRect: inset, cornerWidth: tileRadius - 2.5, cornerHeight: tileRadius - 2.5, transform: nil))
        ctx.setStrokeColor(accent.copy(alpha: 0.58)!)
        ctx.setLineWidth(5)
        ctx.strokePath()

        // White glyph scaled from the 18x18 grid, with a soft accent glow.
        ctx.saveGState()
        ctx.translateBy(x: rect.midX, y: rect.midY)
        ctx.scaleBy(x: 9.2, y: -9.2)
        ctx.translateBy(x: -9, y: -9)
        ctx.setShadow(offset: .zero, blur: 1.4, color: accent.copy(alpha: 0.95)!)
        ctx.setFillColor(rgba(1, 1, 1, 0.97))
        ctx.setStrokeColor(rgba(1, 1, 1, 0.97))
        styleGlyph(ctx)
        glyph(ctx)
        ctx.restoreGState()
    }

    // Inner glass rim highlight.
    let rim = body.insetBy(dx: 3, dy: 3)
    ctx.addPath(CGPath(roundedRect: rim, cornerWidth: bodyRadius - 3, cornerHeight: bodyRadius - 3, transform: nil))
    ctx.setStrokeColor(rgba(1, 1, 1, 0.20))
    ctx.setLineWidth(5)
    ctx.strokePath()

    ctx.restoreGState()

    guard let image = ctx.makeImage() else { fail("cannot snapshot icon image") }
    return image
}

func makeResized(_ image: CGImage, pixels: Int) -> CGImage {
    guard let ctx = CGContext(
        data: nil,
        width: pixels,
        height: pixels,
        bitsPerComponent: 8,
        bytesPerRow: 0,
        space: colorSpace,
        bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue
    ) else {
        fail("cannot create resize context for \(pixels)px")
    }
    ctx.interpolationQuality = .high
    ctx.draw(image, in: CGRect(x: 0, y: 0, width: pixels, height: pixels))
    guard let out = ctx.makeImage() else { fail("cannot snapshot \(pixels)px icon") }
    return out
}

// MARK: - Main

let arguments = CommandLine.arguments
let rootPath = arguments.count > 1 ? arguments[1] : fileManager.currentDirectoryPath
let rootURL = URL(fileURLWithPath: rootPath, isDirectory: true).standardizedFileURL
let assetsURL = rootURL.appendingPathComponent("assets", isDirectory: true)
let iconsURL = assetsURL.appendingPathComponent("icons", isDirectory: true)
let iconsetURL = rootURL.appendingPathComponent("_tmp/iconset/AppIcon.iconset", isDirectory: true)

do {
    try fileManager.createDirectory(at: iconsURL, withIntermediateDirectories: true)
    if fileManager.fileExists(atPath: iconsetURL.path) {
        try fileManager.removeItem(at: iconsetURL)
    }
    try fileManager.createDirectory(at: iconsetURL, withIntermediateDirectories: true)
} catch {
    fail("cannot prepare output directories: \(error)")
}

// 1. Template PDF icons.
let glyphs: [(String, (CGContext) -> Void)] = [
    ("cpu", drawCPU),
    ("ram", drawRAM),
    ("gpu", drawGPU),
    ("temp", drawTemp),
]
for (name, draw) in glyphs {
    let url = iconsURL.appendingPathComponent("\(name).pdf")
    writePDF(url: url, draw: draw)
    print("icon pdf: \(name).pdf")
}

// 2. Master app icon PNG.
let master = makeIconImage()
let masterURL = assetsURL.appendingPathComponent("AppIcon-1024.png")
writePNG(url: masterURL, image: master)
print("app icon: AppIcon-1024.png (1024x1024)")

// 3. Iconset PNGs for iconutil.
let variants: [(String, Int)] = [
    ("icon_16x16.png", 16),
    ("icon_16x16@2x.png", 32),
    ("icon_32x32.png", 32),
    ("icon_32x32@2x.png", 64),
    ("icon_128x128.png", 128),
    ("icon_128x128@2x.png", 256),
    ("icon_256x256.png", 256),
    ("icon_256x256@2x.png", 512),
    ("icon_512x512.png", 512),
    ("icon_512x512@2x.png", 1024),
]
for (name, px) in variants {
    let url = iconsetURL.appendingPathComponent(name)
    writePNG(url: url, image: makeResized(master, pixels: px))
}

// 4. Bundle the iconset into AppIcon.icns.
let icnsURL = assetsURL.appendingPathComponent("AppIcon.icns")
let iconutil = Process()
iconutil.executableURL = URL(fileURLWithPath: "/usr/bin/iconutil")
iconutil.arguments = ["-c", "icns", "-o", icnsURL.path, iconsetURL.path]
do {
    try iconutil.run()
} catch {
    fail("cannot run iconutil: \(error)")
}
iconutil.waitUntilExit()
guard iconutil.terminationStatus == 0, fileManager.fileExists(atPath: icnsURL.path) else {
    fail("iconutil failed with status \(iconutil.terminationStatus)")
}
print("app icon: AppIcon.icns")
print("done")
