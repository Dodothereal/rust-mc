// Input: raw 1280 × 720 RGBA at 30 Hz from cairncurrent --film, no screen capture.
// Output: H.264 with matching presentation timestamps. Reject truncated frames.
import Foundation
import AVFoundation
import CoreVideo
import CoreMedia

struct EncodeFailure: Error, CustomStringConvertible {
    let description: String
    init(_ reason:String){ description=reason }
}
let w = 1280, h = 720
let rate: Int32 = 30
let size = w*h*4
func encode(_ destination:URL) throws {
    guard !FileManager.default.fileExists(atPath:destination.path) else {throw EncodeFailure("Output already exists. Choose a new path.")}
    let media = try AVAssetWriter(outputURL:destination,fileType:.mp4)
    let stream = AVAssetWriterInput(mediaType:.video,outputSettings:[
        AVVideoCodecKey:AVVideoCodecType.h264,AVVideoWidthKey:w,AVVideoHeightKey:h,
        AVVideoCompressionPropertiesKey:[
            AVVideoAverageBitRateKey:8_000_000,AVVideoMaxKeyFrameIntervalKey:60,
            AVVideoExpectedSourceFrameRateKey:rate,
            AVVideoProfileLevelKey:AVVideoProfileLevelH264HighAutoLevel,
        ],
    ])
    stream.expectsMediaDataInRealTime=false
    let format = kCVPixelFormatType_32BGRA
    let frames = AVAssetWriterInputPixelBufferAdaptor(assetWriterInput:stream,sourcePixelBufferAttributes:[
        kCVPixelBufferPixelFormatTypeKey as String:format,
        kCVPixelBufferWidthKey as String:w,
        kCVPixelBufferHeightKey as String:h,
        kCVPixelBufferIOSurfacePropertiesKey as String:[:],
    ])
    guard media.canAdd(stream) else{throw EncodeFailure("H.264 unavailable")}
    media.add(stream)
    media.shouldOptimizeForNetworkUse=true
    guard media.startWriting() else{throw media.error ?? EncodeFailure("Writer failed")}
    media.startSession(atSourceTime:.zero)
    let input=FileHandle.standardInput
    var index:Int64 = 0
    var data=Data(count:size)
    while true {
        let bytes = try data.withUnsafeMutableBytes { (dest:UnsafeMutableRawBufferPointer) -> Int in
            var got=0
            while got<size {
                let readCount=read(input.fileDescriptor,dest.baseAddress!.advanced(by:got),size-got)
                if readCount==0 {break}
                if readCount<0 {if errno==EINTR {continue};throw EncodeFailure("Cannot read input")}
                got+=readCount
            }
            return got
        }
        if bytes==0 {break}
        guard bytes==size else{throw EncodeFailure("Truncated input at frame \(index)")}
        let deadline=Date().addingTimeInterval(30)
        while !stream.isReadyForMoreMediaData {
            guard media.status == .writing && Date()<deadline else {throw media.error ?? EncodeFailure("Encoder not accepting data")}
            Thread.sleep(forTimeInterval:0.001)
        }
        try autoreleasepool {
            var next:CVPixelBuffer?
            guard let pool=frames.pixelBufferPool, CVPixelBufferPoolCreatePixelBuffer(kCFAllocatorDefault,pool,&next)==kCVReturnSuccess, let b=next else{throw EncodeFailure("Pixel buffer unavailable")}
            CVPixelBufferLockBaseAddress(b,[])
            let stride=CVPixelBufferGetBytesPerRow(b)
            let dest=CVPixelBufferGetBaseAddress(b)!
            data.withUnsafeBytes { (rgba:UnsafeRawBufferPointer) in
                let pixels=rgba.bindMemory(to:UInt32.self)
                for y in 0..<h {
                    let row=dest.advanced(by:y*stride).assumingMemoryBound(to:UInt32.self)
                    for x in 0..<w {
                        let p=pixels[y*w+x]
                        row[x]=(p & 0xFF00FF00)|((p & 0xFF)<<16)|((p>>16)&0xFF)
                    }
                }
            }
            CVPixelBufferUnlockBaseAddress(b,[])
            guard frames.append(b,withPresentationTime:CMTime(value:index,timescale:rate)) else {throw media.error ?? EncodeFailure("Frame \(index) failed")}
        }
        index+=1
    }
    guard index>0 else{throw EncodeFailure("No frames received")}
    stream.markAsFinished()
    media.endSession(atSourceTime:CMTime(value:index,timescale:rate))
    let sem=DispatchSemaphore(value:0)
    media.finishWriting{sem.signal()}
    guard sem.wait(timeout:.now()+90) == .success && media.status == .completed else {throw media.error ?? EncodeFailure("Writer failed")}
    let source=AVURLAsset(url:destination)
    let tracks=source.tracks(withMediaType:.video)
    guard let track=tracks.first,track.naturalSize.width==CGFloat(w),track.naturalSize.height==CGFloat(h),
      abs(source.duration.seconds-Double(index)/Double(rate))<0.02 else {throw EncodeFailure("Encoded duration or size mismatch")}
    let reader=try AVAssetReader(asset:source)
    let output=AVAssetReaderTrackOutput(track:track,outputSettings:[kCVPixelBufferPixelFormatTypeKey as String:format])
    reader.add(output)
    guard reader.startReading() else{throw reader.error ?? EncodeFailure("Cannot reopen video")}
    var n=0
    while autoreleasepool(invoking:{output.copyNextSampleBuffer() != nil}){n+=1}
    guard reader.status == .completed && n==Int(index) else{throw EncodeFailure("Decoded \(n)/\(index) frames")}
    print("Validated H.264: \(w)×\(h), \(n) decoded frames at \(rate) fps; duration \(source.duration.seconds) s.")
}
do {
    guard CommandLine.arguments.count==2 else {throw EncodeFailure("encode-film <destination.mp4>")}
    try encode(URL(fileURLWithPath:CommandLine.arguments[1]))
}catch{
    FileHandle.standardError.write(Data("\(error)\n".utf8))
    exit(1)
}
