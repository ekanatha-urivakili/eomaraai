import Foundation
import ImageIO
import UniformTypeIdentifiers

let args = CommandLine.arguments
guard args.count >= 4, let delay = Double(args[2]) else {
    fputs("Usage: swift pngs-to-gif.swift <output.gif> <delay_sec> <frame1.png> [frame2.png ...]\n", stderr)
    exit(1)
}

let outUrl = URL(fileURLWithPath: args[1])
let framePaths = Array(args[3...])

guard let dest = CGImageDestinationCreateWithURL(outUrl as CFURL, UTType.gif.identifier as CFString, framePaths.count, nil) else {
    fputs("Failed to create GIF destination\n", stderr)
    exit(1)
}

let fileProps: [CFString: Any] = [
    kCGImagePropertyGIFDictionary: [kCGImagePropertyGIFLoopCount: 0]
]
CGImageDestinationSetProperties(dest, fileProps as CFDictionary)

let frameProps: [CFString: Any] = [
    kCGImagePropertyGIFDictionary: [
        kCGImagePropertyGIFDelayTime: delay,
        kCGImagePropertyGIFUnclampedDelayTime: delay
    ]
]

for path in framePaths {
    let url = URL(fileURLWithPath: path)
    guard let src = CGImageSourceCreateWithURL(url as CFURL, nil),
          let img = CGImageSourceCreateImageAtIndex(src, 0, nil) else {
        fputs("Failed to read frame: \(path)\n", stderr)
        exit(1)
    }
    CGImageDestinationAddImage(dest, img, frameProps as CFDictionary)
}

if !CGImageDestinationFinalize(dest) {
    fputs("Failed to finalize GIF\n", stderr)
    exit(1)
}
