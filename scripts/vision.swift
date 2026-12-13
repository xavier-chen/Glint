// macOS supplies the recognition engine and its language models.
import Foundation
import Vision

let args = CommandLine.arguments
guard args.count == 3 else { exit(2) }
let request = VNRecognizeTextRequest()
request.recognitionLevel = .accurate
request.recognitionLanguages = args[1] == "eng" ? ["en-US"] :
    (args[1] == "chi_sim" ? ["zh-Hans"] : ["zh-Hans", "en-US"])
let handler = VNImageRequestHandler(url: URL(fileURLWithPath: args[2]), options: [:])
do {
    try handler.perform([request])
    for observation in request.results ?? [] {
        if let candidate = observation.topCandidates(1).first {
            print(candidate.string)
        }
    }
} catch {
    exit(1)
}
