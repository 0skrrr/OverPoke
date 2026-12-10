// Developer tool: OCR a screenshot on the Mac with Apple Vision and print lines in the same
// format the Android app passes to the Rust parser:  left top right bottom<TAB>text
// (coordinates normalised 0..1, origin top-left). Used to create parser test fixtures.
//
//   swift tools/ocr.swift screenshot.png
import Foundation
import Vision
import AppKit

guard CommandLine.arguments.count > 1,
      let img = NSImage(contentsOfFile: CommandLine.arguments[1]),
      let cg = img.cgImage(forProposedRect: nil, context: nil, hints: nil) else {
    FileHandle.standardError.write("usage: swift ocr.swift <image>\n".data(using: .utf8)!)
    exit(1)
}
let req = VNRecognizeTextRequest()
req.recognitionLevel = .accurate
req.usesLanguageCorrection = false
try VNImageRequestHandler(cgImage: cg).perform([req])
for obs in (req.results ?? []) {
    guard let t = obs.topCandidates(1).first?.string else { continue }
    let b = obs.boundingBox  // origin bottom-left
    print(String(format: "%.4f %.4f %.4f %.4f\t%@", b.minX, 1 - b.maxY, b.maxX, 1 - b.minY, t))
}
