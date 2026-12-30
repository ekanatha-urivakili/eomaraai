// Makes a film with sound of pictures and sounds that each have a time: swift frames-to-mp4.swift <film.json> <output.mp4>
// film.json: { "seconds": 40, "frames": [{ "file": "a.png", "at": 0 }], "sounds": [{ "file": "a.wav", "at": 1.5 }] }
import AVFoundation
import ImageIO

struct Part: Decodable { let file: String; let at: Double }
struct Film: Decodable { let seconds: Double; let frames: [Part]; let sounds: [Part] }
func fail(_ why: String) -> Never { fputs(why + "\n", stderr); exit(1) }

let args = CommandLine.arguments
guard args.count == 3 else { fail("Usage: swift frames-to-mp4.swift <film.json> <output.mp4>") }
let film = try JSONDecoder().decode(Film.self, from: Data(contentsOf: URL(fileURLWithPath: args[1])))
let out = URL(fileURLWithPath: args[2])
let silent = FileManager.default.temporaryDirectory.appendingPathComponent("silent-\(UUID().uuidString).mp4")
defer { try? FileManager.default.removeItem(at: silent) }
let time = { (s: Double) in CMTime(seconds: s, preferredTimescale: 600) }

func picture(_ path: String) -> CGImage {
    guard let src = CGImageSourceCreateWithURL(URL(fileURLWithPath: path) as CFURL, nil),
          let img = CGImageSourceCreateImageAtIndex(src, 0, nil) else { fail("Failed to read frame: \(path)") }
    return img
}
guard let first = film.frames.first else { fail("There are no frames") }
let size = { let i = picture(first.file); return (i.width / 2 * 2, i.height / 2 * 2) }()

let writer = try AVAssetWriter(outputURL: silent, fileType: .mp4)
let input = AVAssetWriterInput(mediaType: .video, outputSettings: [
    AVVideoCodecKey: AVVideoCodecType.h264, AVVideoWidthKey: size.0, AVVideoHeightKey: size.1,
    AVVideoCompressionPropertiesKey: [AVVideoAverageBitRateKey: max(700_000, size.0 * size.1 * 6 / 10), AVVideoProfileLevelKey: AVVideoProfileLevelH264HighAutoLevel],
])
let adaptor = AVAssetWriterInputPixelBufferAdaptor(assetWriterInput: input, sourcePixelBufferAttributes: [
    kCVPixelBufferPixelFormatTypeKey as String: kCVPixelFormatType_32ARGB, kCVPixelBufferWidthKey as String: size.0, kCVPixelBufferHeightKey as String: size.1,
])
writer.add(input)
guard writer.startWriting() else { fail("The film could not be started: \(String(describing: writer.error))") }
writer.startSession(atSourceTime: .zero)
var last = CMTime.invalid
for f in film.frames {
    let now = time(f.at)
    if last.isValid && now <= last { continue } // two pictures of the same moment: the writer refuses the second
    last = now
    while !input.isReadyForMoreMediaData { Thread.sleep(forTimeInterval: 0.005) }
    var made: CVPixelBuffer?
    CVPixelBufferPoolCreatePixelBuffer(nil, adaptor.pixelBufferPool!, &made)
    guard let buffer = made else { fail("No memory for a frame") }
    CVPixelBufferLockBaseAddress(buffer, [])
    let c = CGContext(data: CVPixelBufferGetBaseAddress(buffer), width: size.0, height: size.1, bitsPerComponent: 8, bytesPerRow: CVPixelBufferGetBytesPerRow(buffer),
                      space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.noneSkipFirst.rawValue)!
    c.draw(picture(f.file), in: CGRect(x: 0, y: 0, width: size.0, height: size.1))
    CVPixelBufferUnlockBaseAddress(buffer, [])
    if !adaptor.append(buffer, withPresentationTime: now) { fail("A frame was refused: \(String(describing: writer.error))") }
}
writer.endSession(atSourceTime: time(film.seconds))
input.markAsFinished()
await writer.finishWriting()

let whole = AVMutableComposition()
// One track for each kind, because browsers play only the first sound track of a film.
var tracks: [AVMediaType: AVMutableCompositionTrack] = [:]
func add(_ file: URL, _ type: AVMediaType, at: Double) async throws {
    let asset = AVURLAsset(url: file)
    guard let track = try await asset.loadTracks(withMediaType: type).first else { fail("Nothing to use in \(file.path)") }
    let length = try await asset.load(.duration)
    let to = tracks[type] ?? whole.addMutableTrack(withMediaType: type, preferredTrackID: kCMPersistentTrackID_Invalid)!
    tracks[type] = to
    // Two voices never speak at once, so a sound that would begin too early waits for the one before it.
    let from = type == .audio && to.timeRange.duration.isNumeric ? CMTimeMaximum(time(at), to.timeRange.end) : time(at)
    try to.insertTimeRange(CMTimeRange(start: .zero, duration: length), of: track, at: from)
}
try await add(silent, .video, at: 0)
for s in film.sounds.sorted(by: { $0.at < $1.at }) { try await add(URL(fileURLWithPath: s.file), .audio, at: s.at) }
try? FileManager.default.removeItem(at: out)
guard let export = AVAssetExportSession(asset: whole, presetName: AVAssetExportPresetHighestQuality) else { fail("The film cannot be exported") }
export.shouldOptimizeForNetworkUse = true
try await export.export(to: out, as: .mp4)
