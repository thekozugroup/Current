// Gives the main display of a build machine a mode in which Current's window fits, on a Retina scale if there is one.
//
//   swift packaging/macos/screen-mode.swift
//
// Keeps the current mode, and says so, if none is large enough.
import CoreGraphics

let needed = (width: 1280, height: 860)
let display = CGMainDisplayID()
let everyMode = [kCGDisplayShowDuplicateLowResolutionModes as String: true] as CFDictionary
let modes = (CGDisplayCopyAllDisplayModes(display, everyMode) as? [CGDisplayMode] ?? [])

func describe(_ mode: CGDisplayMode) -> String {
    "\(mode.width) × \(mode.height) points, \(mode.pixelWidth) × \(mode.pixelHeight) pixels"
}

for mode in modes { print("Available: \(describe(mode))") }

let large = modes.filter { $0.width >= needed.width && $0.height >= needed.height }
let best = large.min { a, b in
    let (scaleA, scaleB) = (a.pixelWidth / a.width, b.pixelWidth / b.width)
    return scaleA != scaleB ? scaleA > scaleB : a.width * a.height < b.width * b.height
}

if let best {
    // CGDisplaySetDisplayMode would only last as long as this program.
    var change: CGDisplayConfigRef?
    CGBeginDisplayConfiguration(&change)
    CGConfigureDisplayWithDisplayMode(change, display, best, nil)
    let result = CGCompleteDisplayConfiguration(change, .permanently)
    print(result == .success ? "Chosen: \(describe(best))" : "Could not change the mode: error \(result.rawValue)")
} else if let current = CGDisplayCopyDisplayMode(display) {
    print("No mode is large enough. Kept: \(describe(current))")
}
