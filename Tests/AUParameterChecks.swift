import AVFoundation
import AudioToolbox
import CoreMIDI

@main
enum AUParameterChecks {
    static func main() throws {
        let description = AudioComponentDescription(
            componentType: kAudioUnitType_MusicDevice, componentSubType: 0x53543031,
            componentManufacturer: 0x4c537472, componentFlags: 0, componentFlagsMask: 0
        )
        let unit = try StringsAUFactory().createAudioUnit(with: description)
        let tree = unit.parameterTree!
        // A session saved by a host identifies each control by its published address.
        let contract: [(String, Float)] = [
            ("roomReverb", 0), ("brightness", 45), ("bowPosition", 75), ("legato", 0), ("spiccato", 0),
            ("expression", 100), ("vibrato", 100), ("bowBite", 50), ("legatoTransition", 50),
            ("bowPressure", 50), ("body", 100), ("ensemble", 100), ("volume", 100), ("bowTravel", 50),
            ("tuning", 440), ("bowSpeed", 50), ("waveguide", 1),
            ("filterEnabled", 0), ("filterCutoff", 8_000), ("filterResonance", 0), ("filterSlope12", 0),
            ("stringSelection", 0), ("fingerPosition", 0), ("harmonics", 0), ("tremolo", 0), ("mute", 0),
            ("lowEqFrequency", 145), ("lowEqGain", 2.5), ("lowEqQ", 0.75),
            ("midEqFrequency", 410), ("midEqGain", 3), ("midEqQ", 0.9),
            ("highEqFrequency", 4_800), ("highEqGain", 0), ("highEqQ", 1), ("eqEnabled", 1), ("instrument", 0),
        ]
        precondition(tree.allParameters.count == contract.count)
        for (address, entry) in contract.enumerated() {
            let parameter = tree.parameter(withAddress: AUParameterAddress(address))!
            precondition(parameter.identifier == entry.0 && parameter.value == entry.1, entry.0)
            let alternate = parameter.value == parameter.minValue ? parameter.maxValue : parameter.minValue
            parameter.value = alternate
            precondition(tree.implementorValueProvider(parameter) == alternate, entry.0)
            parameter.value = entry.1
        }

        precondition(tree.parameter(withAddress: 12)!.maxValue == 200)
        precondition(tree.parameter(withAddress: 21)!.maxValue == 4)
        precondition(tree.parameter(withAddress: 22)!.maxValue == 12)
        precondition(!tree.parameter(withAddress: 21)!.flags.contains(.flag_CanRamp))
        precondition(!tree.parameter(withAddress: 22)!.flags.contains(.flag_CanRamp))

        let frames: AUAudioFrameCount = 512
        unit.maximumFramesToRender = frames
        try unit.allocateRenderResources()
        defer { unit.deallocateRenderResources() }
        let format = unit.outputBusses[0].format
        let pcm = AVAudioPCMBuffer(pcmFormat: format, frameCapacity: frames)!
        pcm.frameLength = frames
        let reference = StringsModel(sampleRate: format.sampleRate)
        let render = unit.renderBlock
        var timestamp = AudioTimeStamp()
        timestamp.mFlags = .sampleTimeValid
        var flags = AudioUnitRenderActionFlags()
        var expectedLeft = [Float](repeating: 0, count: Int(frames))
        var expectedRight = expectedLeft
        func checkBlock() {
            precondition(render(&flags, &timestamp, frames, 0, pcm.mutableAudioBufferList, nil) == noErr)
            for i in 0..<Int(frames) {
                precondition(expectedLeft[i] == pcm.floatChannelData![0][i] &&
                             expectedRight[i] == pcm.floatChannelData![1][i], "Audio mismatch at frame \(i)")
            }
            timestamp.mSampleTime += Double(frames)
        }

        // Render the same events directly and via the public AU host scheduling API.
        let midi: [UInt8] = [0x90, 69, 90]
        midi.withUnsafeBufferPointer { unit.scheduleMIDIEventBlock!(12, 0, $0.count, $0.baseAddress!) }
        unit.scheduleParameterBlock(127, 0, 12, 175)
        unit.scheduleParameterBlock(127, 0, 17, 1)
        unit.scheduleParameterBlock(127, 0, 18, 950)
        unit.scheduleParameterBlock(127, 0, 19, 50)
        unit.scheduleParameterBlock(127, 0, 20, 1)
        unit.scheduleParameterBlock(127, 0, 25, 1)
        unit.scheduleParameterBlock(127, 0, 35, 0)
        unit.scheduleParameterBlock(127, 0, 36, 2)
        unit.scheduleParameterBlock(5, 0, 21, 2)
        unit.scheduleParameterBlock(6, 0, 24, 1)
        expectedLeft.withUnsafeMutableBufferPointer { left in
            expectedRight.withUnsafeMutableBufferPointer { right in
                let l = left.baseAddress!, r = right.baseAddress!
                reference.render(l, r, frames: 12)
                reference.setPerformance(.stringSelection, value: 2)
                reference.setPerformance(.tremolo, value: 1)
                reference.noteOn(69, velocity: 90.0 / 127)
                reference.render(l + 12, r + 12, frames: 115)
                reference.setPerformance(.volume, value: 175)
                reference.setPerformance(.filterEnabled, value: 1)
                reference.setPerformance(.filterCutoff, value: 950)
                reference.setPerformance(.filterResonance, value: 50)
                reference.setPerformance(.filterSlope12, value: 1)
                reference.setPerformance(.mute, value: 1)
                reference.setPerformance(.eqEnabled, value: 0)
                reference.setPerformance(.instrument, value: 2)
                reference.render(l + 127, r + 127, frames: frames - 127)
            }
        }
        checkBlock()
        reference.render(&expectedLeft, &expectedRight, frames: frames)
        precondition(expectedLeft.contains { abs($0) > 0.0001 })
        checkBlock()
        unit.reset()
        precondition(tree.parameter(withAddress: 12)!.value == 175)
        for sampleRate in [48_000.0, 96_000.0] {
            try checkMIDIPacketsInMono(description, sampleRate: sampleRate)
        }
        try checkFilterRamps(description)
        print("AU parameters, cross-block ramps, sample-timed MIDI and mono UMP rendering passed.")
    }

    private static func checkFilterRamps(_ description: AudioComponentDescription) throws {
        let unit = try StringsAUFactory().createAudioUnit(with: description)
        let tree = unit.parameterTree!
        tree.parameter(withAddress: 17)!.value = 1
        precondition(tree.parameter(withAddress: 18)!.flags.contains(.flag_CanRamp))
        precondition(tree.parameter(withAddress: 19)!.flags.contains(.flag_CanRamp))
        precondition(!tree.parameter(withAddress: 17)!.flags.contains(.flag_CanRamp))
        let format = unit.outputBusses[0].format
        let frames: AUAudioFrameCount = 64
        unit.maximumFramesToRender = frames
        let render = unit.renderBlock
        let schedule = unit.scheduleParameterBlock
        let scheduleMIDI = unit.scheduleMIDIEventBlock!
        try unit.allocateRenderResources()
        defer { unit.deallocateRenderResources() }

        let pcm = AVAudioPCMBuffer(pcmFormat: format, frameCapacity: frames)!
        pcm.frameLength = frames
        let reference = StringsModel(sampleRate: format.sampleRate)
        reference.setPerformance(.filterEnabled, value: 1)
        let note: [UInt8] = [0x90, 69, 90]
        note.withUnsafeBufferPointer { scheduleMIDI(0, 0, $0.count, $0.baseAddress!) }
        reference.noteOn(69, velocity: 90.0 / 127)

        var timestamp = AudioTimeStamp()
        timestamp.mFlags = .sampleTimeValid
        var flags = AudioUnitRenderActionFlags()
        var startCutoff: Float = 0
        var startResonance: Float = 0
        var secondCutoffStart: Float = 0
        var left: Float = 0
        var right: Float = 0
        let warmup = 512
        let cutoffStart = warmup + 19
        let resonanceStart = warmup + 41
        let retarget = warmup + 201
        let cutoffDuration = 163
        let resonanceDuration = 211
        let retargetDuration = 107
        let interrupt = warmup + 266
        let interruptDuration = 77
        let finalCutoff: Float = 3_000
        let cutoffTarget: Float = 460
        let nextCutoff: Float = 6_200
        let resonanceTarget: Float = 85
        let eqStart = warmup + 47
        let eqDuration = 180
        let eqTarget: Float = -9

        func interpolate(_ start: Float, _ end: Float, _ offset: Int, _ duration: Int) -> Float {
            if offset == duration { return end }
            return start + (end - start) * Float(Double(offset) / Double(duration))
        }

        for blockStart in stride(from: 0, to: warmup + 384, by: Int(frames)) {
            if blockStart == warmup {
                startCutoff = reference.automationStart(for: .filterCutoff)
                startResonance = reference.automationStart(for: .filterResonance)
                schedule(Int64(cutoffStart), UInt32(cutoffDuration), 18, cutoffTarget)
                schedule(Int64(resonanceStart), UInt32(resonanceDuration), 19, resonanceTarget)
                schedule(Int64(retarget), UInt32(retargetDuration), 18, nextCutoff)
                schedule(Int64(interrupt), UInt32(interruptDuration), 18, finalCutoff)
                schedule(Int64(eqStart), UInt32(eqDuration), 33, eqTarget)
            }
            precondition(render(&flags, &timestamp, frames, 0, pcm.mutableAudioBufferList, nil) == noErr)
            for i in 0..<Int(frames) {
                let sample = blockStart + i
                if (cutoffStart...cutoffStart + cutoffDuration).contains(sample) {
                    reference.automate(.filterCutoff, value: interpolate(startCutoff, cutoffTarget, sample - cutoffStart, cutoffDuration))
                }
                if (resonanceStart...resonanceStart + resonanceDuration).contains(sample) {
                    reference.automate(.filterResonance, value: interpolate(startResonance, resonanceTarget, sample - resonanceStart, resonanceDuration))
                }
                if sample == retarget {
                    secondCutoffStart = reference.automationStart(for: .filterCutoff)
                }
                if (retarget..<interrupt).contains(sample) {
                    reference.automate(.filterCutoff, value: interpolate(secondCutoffStart, nextCutoff, sample - retarget, retargetDuration))
                }
                if (interrupt...interrupt + interruptDuration).contains(sample) {
                    let interruptedValue = interpolate(secondCutoffStart, nextCutoff, interrupt - retarget, retargetDuration)
                    reference.automate(.filterCutoff, value: interpolate(interruptedValue, finalCutoff, sample - interrupt, interruptDuration))
                }
                if (eqStart...eqStart + eqDuration).contains(sample) {
                    reference.automate(.highEqGain, value: interpolate(0, eqTarget, sample - eqStart, eqDuration))
                }
                reference.render(&left, &right, frames: 1)
                precondition(pcm.floatChannelData![0][i] == left && pcm.floatChannelData![1][i] == right,
                             "Filter ramp differs from reference at sample \(sample)")
            }
            timestamp.mSampleTime += Double(frames)
        }
        precondition(tree.implementorValueProvider(tree.parameter(withAddress: 18)!) == finalCutoff)
        precondition(tree.implementorValueProvider(tree.parameter(withAddress: 19)!) == resonanceTarget)
        precondition(tree.implementorValueProvider(tree.parameter(withAddress: 33)!) == eqTarget)
    }

    private static func checkMIDIPacketsInMono(_ description: AudioComponentDescription,
                                              sampleRate: Double) throws {
        let unit = try StringsAUFactory().createAudioUnit(with: description)
        let format = AVAudioFormat(standardFormatWithSampleRate: sampleRate, channels: 1)!
        try unit.outputBusses[0].setFormat(format)
        let frames: AUAudioFrameCount = 512
        unit.maximumFramesToRender = frames
        let render = unit.renderBlock
        let schedule = unit.scheduleMIDIEventListBlock!
        try unit.allocateRenderResources()
        defer { unit.deallocateRenderResources() }

        let mono = AVAudioPCMBuffer(pcmFormat: format, frameCapacity: frames)!
        mono.frameLength = frames
        let reference = StringsModel(sampleRate: format.sampleRate)
        var timestamp = AudioTimeStamp()
        timestamp.mFlags = .sampleTimeValid
        var flags = AudioUnitRenderActionFlags()
        var left = [Float](repeating: 0, count: Int(frames))
        var right = left

        func checkBlock() {
            precondition(render(&flags, &timestamp, frames, 0, mono.mutableAudioBufferList, nil) == noErr)
            for i in 0..<Int(frames) {
                precondition(mono.floatChannelData![0][i] == (left[i] + right[i]) * 0.5,
                             "Mono UMP mismatch at sample \(timestamp.mSampleTime + Double(i))")
            }
            timestamp.mSampleTime += Double(frames)
        }

        func send(_ words: [UInt32], at time: AUEventSampleTime) {
            var list = MIDIEventList()
            let packet = MIDIEventListInit(&list, ._1_0)
            _ = words.withUnsafeBufferPointer {
                MIDIEventListAdd(&list, MemoryLayout<MIDIEventList>.size, packet, 0, $0.count, $0.baseAddress!)
            }
            precondition(schedule(time, 0, &list) == noErr)
        }

        send([MIDI1UPNoteOn(0, 0, 60, 85), MIDI1UPNoteOn(0, 1, 67, 92)], at: 55)
        left.withUnsafeMutableBufferPointer { left in
            right.withUnsafeMutableBufferPointer { right in
                let l = left.baseAddress!, r = right.baseAddress!
                reference.render(l, r, frames: 55)
                reference.noteOn(60, velocity: 85.0 / 127)
                reference.noteOn(67, velocity: 92.0 / 127)
                reference.render(l + 55, r + 55, frames: frames - 55)
            }
        }
        precondition(left.contains { abs($0) > 0.0001 })
        checkBlock()

        send([MIDI1UPNoteOff(0, 0, 60, 0), MIDI1UPNoteOn(0, 1, 67, 0)], at: Int64(frames))
        reference.noteOff(60)
        reference.noteOff(67)
        reference.render(&left, &right, frames: frames)
        checkBlock()
        unit.reset()
        left = .init(repeating: 0, count: Int(frames))
        right = left
        checkBlock()
    }
}
