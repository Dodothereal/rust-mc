// Join a frame-accurate game score with its matching H.264 recording.
// Neither the display, the microphone nor another application is captured.
import Foundation
import AVFoundation

struct MuxError: Error, CustomStringConvertible {
    let description: String
    init(_ reason:String){ description=reason }
}
func join(_ input:URL,_ wave:URL,_ final:URL)throws {
    let picture=AVURLAsset(url:input)
    let sound=AVURLAsset(url:wave)
    let duration=picture.duration
    guard !FileManager.default.fileExists(atPath:final.path) else{throw MuxError("Output already exists")}
    guard abs(duration.seconds-sound.duration.seconds)<0.001 else{throw MuxError("Duration mismatch")}
    let media=AVMutableComposition()
    for (asset,type) in [(picture,AVMediaType.video),(sound,AVMediaType.audio)]{
        guard let source=asset.tracks(withMediaType:type).first,let t=media.addMutableTrack(withMediaType:type,preferredTrackID:kCMPersistentTrackID_Invalid) else{throw MuxError("Track unavailable")}
        try t.insertTimeRange(CMTimeRange(start:.zero,duration:duration),of:source,at:.zero)
    }
    guard let writer=AVAssetExportSession(asset:media,presetName:AVAssetExportPresetHighestQuality) else{throw MuxError("MP4 exporter unavailable")}
    writer.outputURL=final
    writer.outputFileType = .mp4
    writer.metadata = []
    writer.shouldOptimizeForNetworkUse=true
    let done=DispatchSemaphore(value:0)
    writer.exportAsynchronously{done.signal()}
    guard done.wait(timeout:.now()+600) == .success && writer.status == .completed else{throw writer.error ?? MuxError("Mux failed")}
    let out=AVURLAsset(url:final)
    guard out.tracks.count==2,abs(out.duration.seconds-duration.seconds)<0.05 else{throw MuxError("Mux duration or track mismatch")}
    guard let v=out.tracks(withMediaType:.video).first,let a=out.tracks(withMediaType:.audio).first,
          v.naturalSize.width==1280,v.naturalSize.height==720 else{throw MuxError("Output dimensions incorrect")}
    guard abs(a.timeRange.duration.seconds-v.timeRange.duration.seconds)<0.05 else{throw MuxError("A/V drift")}
    var decoded=0
    var samples=0
    var peak: Float=0
    var energy: Double=0
    for (track,settings) in [(v,[kCVPixelBufferPixelFormatTypeKey as String:kCVPixelFormatType_32BGRA] as [String:Any]),(a,[AVFormatIDKey:kAudioFormatLinearPCM,AVLinearPCMIsFloatKey:true,AVLinearPCMBitDepthKey:32,AVLinearPCMIsNonInterleaved:false] as [String:Any])]{
        let reader=try AVAssetReader(asset:out)
        let stream=AVAssetReaderTrackOutput(track:track,outputSettings:settings)
        reader.add(stream)
        guard reader.startReading() else {throw reader.error ?? MuxError("Decode start failed")}
        var more=true
        while more {
            try autoreleasepool {
                guard let frame=stream.copyNextSampleBuffer() else{more=false;return}
                if track.mediaType == .video {decoded+=1;return}
                guard let pcm=CMSampleBufferGetDataBuffer(frame)else{throw MuxError("Audio lost during mux")}
                let n=CMBlockBufferGetDataLength(pcm)
                var values=[Float](repeating:0,count:n/4)
                let code=values.withUnsafeMutableBytes{CMBlockBufferCopyDataBytes(pcm,atOffset:0,dataLength:n,destination:$0.baseAddress!)}
                guard code==noErr else{throw MuxError("No audio bytes")}
                for s in values {peak=max(peak,abs(s));energy+=Double(s*s)}
                samples+=values.count
            }
        }
        guard reader.status == .completed else{throw reader.error ?? MuxError("Decode incomplete")}
    }
    guard decoded==Int(round(duration.seconds*30)),samples>0,peak>0.01,peak<1.01,energy.isFinite else{throw MuxError("Incomplete or clipped output")}
    print("Validated mux: \(decoded) frames, \(samples) interleaved audio samples, \(out.duration.seconds)s; peak \(peak), RMS \(sqrt(energy/Double(samples))).")
}
do {
    guard CommandLine.arguments.count==4 else{throw MuxError("mux-score video.mp4 score.wav complete.mp4")}
    let args=CommandLine.arguments.map{URL(fileURLWithPath:$0)}
    try join(args[1],args[2],args[3])
}catch{
    FileHandle.standardError.write(Data("\(error)\n".utf8))
    exit(1)
}
