// Draws the g3data-rs application icon.
//
// Usage: swift scripts/make-icon.swift <output.iconset>
//
// The icon is a small graph being digitized: axis frame, a curve, and the red
// square marker g3data uses for a data point.

import AppKit
import Foundation

let size = 1024.0
let output = CommandLine.arguments.count > 1 ? CommandLine.arguments[1] : "g3data.iconset"

guard let rep = NSBitmapImageRep(
    bitmapDataPlanes: nil,
    pixelsWide: Int(size),
    pixelsHigh: Int(size),
    bitsPerSample: 8,
    samplesPerPixel: 4,
    hasAlpha: true,
    isPlanar: false,
    colorSpaceName: .deviceRGB,
    bytesPerRow: 0,
    bitsPerPixel: 0
) else {
    FileHandle.standardError.write("cannot create bitmap\n".data(using: .utf8)!)
    exit(1)
}

NSGraphicsContext.saveGraphicsState()
NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: rep)

let ctx = NSGraphicsContext.current!.cgContext

// Rounded, slightly warm "paper" background.
let card = CGRect(x: 40, y: 40, width: size - 80, height: size - 80)
let cardPath = CGPath(roundedRect: card, cornerWidth: 170, cornerHeight: 170, transform: nil)
ctx.setFillColor(CGColor(red: 0.976, green: 0.969, blue: 0.949, alpha: 1))
ctx.addPath(cardPath)
ctx.fillPath()

ctx.setStrokeColor(CGColor(red: 0.604, green: 0.592, blue: 0.561, alpha: 1))
ctx.setLineWidth(12)
ctx.addPath(cardPath)
ctx.strokePath()

// Plot area.
let plot = CGRect(x: 210, y: 210, width: 604, height: 604)

// Grid.
ctx.setStrokeColor(CGColor(red: 0.78, green: 0.77, blue: 0.74, alpha: 1))
ctx.setLineWidth(6)
for step in 1..<4 {
    let t = CGFloat(step) / 4.0
    ctx.move(to: CGPoint(x: plot.minX + plot.width * t, y: plot.minY))
    ctx.addLine(to: CGPoint(x: plot.minX + plot.width * t, y: plot.maxY))
    ctx.move(to: CGPoint(x: plot.minX, y: plot.minY + plot.height * t))
    ctx.addLine(to: CGPoint(x: plot.minX + plot.width, y: plot.minY + plot.height * t))
}
ctx.strokePath()

// Axes.
ctx.setStrokeColor(CGColor(red: 0.106, green: 0.106, blue: 0.106, alpha: 1))
ctx.setLineWidth(20)
ctx.setLineCap(.square)
ctx.move(to: CGPoint(x: plot.minX, y: plot.maxY))
ctx.addLine(to: CGPoint(x: plot.minX, y: plot.minY))
ctx.addLine(to: CGPoint(x: plot.maxX, y: plot.minY))
ctx.strokePath()

// Data curve.
let curve = CGMutablePath()
curve.move(to: CGPoint(x: plot.minX + 30, y: plot.minY + 120))
curve.addCurve(
    to: CGPoint(x: plot.maxX - 20, y: plot.maxY - 90),
    control1: CGPoint(x: plot.minX + 250, y: plot.minY + 470),
    control2: CGPoint(x: plot.maxX - 260, y: plot.maxY - 360)
)
ctx.setStrokeColor(CGColor(red: 0.361, green: 0.420, blue: 0.588, alpha: 1))
ctx.setLineWidth(26)
ctx.setLineCap(.round)
ctx.addPath(curve)
ctx.strokePath()

// The red square marker the app draws on digitized points.
func marker(at point: CGPoint) {
    let side: CGFloat = 92
    let rect = CGRect(x: point.x - side / 2, y: point.y - side / 2, width: side, height: side)
    ctx.setStrokeColor(CGColor(red: 0.851, green: 0.157, blue: 0.157, alpha: 1))
    ctx.setLineWidth(22)
    ctx.stroke(rect)
}

marker(at: CGPoint(x: plot.minX + 150, y: plot.minY + 235))
marker(at: CGPoint(x: plot.maxX - 130, y: plot.maxY - 175))

NSGraphicsContext.restoreGraphicsState()

// Write the sizes an .iconset needs.
let variants: [(Int, String)] = [
    (16, "icon_16x16.png"),
    (32, "icon_16x16@2x.png"),
    (32, "icon_32x32.png"),
    (64, "icon_32x32@2x.png"),
    (128, "icon_128x128.png"),
    (256, "icon_128x128@2x.png"),
    (256, "icon_256x256.png"),
    (512, "icon_256x256@2x.png"),
    (512, "icon_512x512.png"),
    (1024, "icon_512x512@2x.png"),
]

let fm = FileManager.default
try? fm.createDirectory(atPath: output, withIntermediateDirectories: true)

let full = rep.representation(using: .png, properties: [:])!
let tmp = URL(fileURLWithPath: NSTemporaryDirectory()).appendingPathComponent("g3data-icon-1024.png")
try! full.write(to: tmp)

for (pixels, name) in variants {
    let dest = URL(fileURLWithPath: output).appendingPathComponent(name)
    if pixels == 1024 {
        try! fm.copyItem(at: tmp, to: dest)
    } else {
        let task = Process()
        task.executableURL = URL(fileURLWithPath: "/usr/bin/sips")
        task.arguments = ["-z", "\(pixels)", "\(pixels)", tmp.path, "--out", dest.path]
        task.standardOutput = FileHandle.nullDevice
        task.standardError = FileHandle.nullDevice
        try! task.run()
        task.waitUntilExit()
    }
}
