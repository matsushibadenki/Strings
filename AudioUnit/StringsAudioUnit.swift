import AVFoundation
import AudioToolbox
import CoreMIDI

@objc(StringsAUFactory)
final class StringsAUFactory: NSObject, AUAudioUnitFactory {
    func beginRequest(with context: NSExtensionContext) {}

    func createAudioUnit(with description: AudioComponentDescription) throws -> AUAudioUnit {
        try StringsAudioUnit(componentDescription: description, options: [])
    }
}

final class StringsAudioUnit: AUAudioUnit {
    private let output: AUAudioUnitBus
    private var outputs: AUAudioUnitBusArray!
    private var inputs: AUAudioUnitBusArray!
    private var renderer: InstrumentRender?
    private let performance = PerformanceSettings()

    override init(componentDescription: AudioComponentDescription,
                  options: AudioComponentInstantiationOptions = []) throws {
        let format = AVAudioFormat(standardFormatWithSampleRate: 44_100, channels: 2)!
        output = try AUAudioUnitBus(format: format)
        try super.init(componentDescription: componentDescription, options: options)
        output.maximumChannelCount = 2
        outputs = AUAudioUnitBusArray(audioUnit: self, busType: .output, busses: [output])
        inputs = AUAudioUnitBusArray(audioUnit: self, busType: .input, busses: [])

        let bundle = Bundle(for: StringsAUFactory.self)
        let settings = performance
        let parameters = PerformanceParameter.allCases.map { control in
            var flags: AudioUnitParameterOptions = [.flag_IsReadable, .flag_IsWritable]
            if !control.isSwitch && !control.isIndexed { flags.insert(.flag_CanRamp) }
            let unit: AudioUnitParameterUnit
            if control.usesHertz { unit = .hertz }
            else if control.usesDecibels { unit = .decibels }
            else if control.isSwitch { unit = .boolean }
            else if control.isIndexed { unit = .indexed }
            else if control.eqIndex != nil { unit = .generic }
            else { unit = .percent }
            let valueStrings = control == .instrument ? InstrumentModel.allCases.map {
                NSLocalizedString($0.label, bundle: bundle, comment: "")
            } : nil
            let parameter = AUParameterTree.createParameter(
                withIdentifier: control.identifier,
                name: NSLocalizedString(control.label, bundle: bundle, comment: ""),
                address: AUParameterAddress(control.rawValue),
                min: control.range.lowerBound, max: control.range.upperBound,
                unit: unit, unitName: nil,
                flags: flags, valueStrings: valueStrings, dependentParameters: nil
            )
            parameter.value = control.defaultValue
            return parameter
        }
        let tree = AUParameterTree.createTree(withChildren: parameters)
        tree.implementorValueObserver = { parameter, value in
            if value.isFinite, let control = PerformanceParameter(address: parameter.address) {
                settings[control] = value
            }
        }
        tree.implementorValueProvider = { parameter in
            guard let control = PerformanceParameter(address: parameter.address) else { return 0 }
            return settings[control]
        }
        parameterTree = tree
    }

    override var inputBusses: AUAudioUnitBusArray { inputs }
    override var outputBusses: AUAudioUnitBusArray { outputs }
    override var audioUnitMIDIProtocol: MIDIProtocolID { ._1_0 }
    override var channelCapabilities: [NSNumber]? { [0, 1, 0, 2] }

    override func shouldChange(to format: AVAudioFormat, for bus: AUAudioUnitBus) -> Bool {
        bus === output && Self.supports(format)
    }

    override func allocateRenderResources() throws {
        guard Self.supports(output.format), maximumFramesToRender > 0 else {
            throw NSError(domain: NSOSStatusErrorDomain, code: Int(kAudioUnitErr_FormatNotSupported))
        }
        try super.allocateRenderResources()
        renderer = InstrumentRender(sampleRate: output.format.sampleRate, capacity: maximumFramesToRender)
    }

    override func deallocateRenderResources() {
        renderer = nil
        super.deallocateRenderResources()
    }

    override func reset() {
        super.reset()
        renderer?.reset()
    }

    override var internalRenderBlock: AUInternalRenderBlock {
        { [weak self] flags, timestamp, count, bus, output, events, _ in
            guard let self, let renderer = self.renderer else { return kAudioUnitErr_Uninitialized }
            guard bus == 0 else { return kAudioUnitErr_InvalidElement }
            guard count <= renderer.capacity else { return kAudioUnitErr_TooManyFramesToProcess }
            flags.pointee.remove(.unitRenderAction_OutputIsSilence)
            return renderer.render(frames: count, time: timestamp.pointee.mSampleTime, output: output,
                                   events: events, settings: self.performance)
        }
    }

    private static func supports(_ format: AVAudioFormat) -> Bool {
        (44_100...96_000).contains(format.sampleRate) &&
            (1...2).contains(format.channelCount) &&
            format.commonFormat == .pcmFormatFloat32 && !format.isInterleaved
    }
}

private extension PerformanceParameter {
    init?(address: AUParameterAddress) {
        guard let rawValue = UInt32(exactly: address) else { return nil }
        self.init(rawValue: rawValue)
    }
}

private struct ParameterRamp {
    let start: Float
    let target: Float
    let duration: AUAudioFrameCount
    var elapsed: AUAudioFrameCount = 0

    var value: Float {
        if elapsed == duration { return target }
        return start + (target - start) * Float(Double(elapsed) / Double(duration))
    }
}

/// Per-instance render state. The host serializes render and resource lifecycle calls.
private final class InstrumentRender {
    private let model: StringsModel
    let capacity: AUAudioFrameCount
    private let midiListOffset = MemoryLayout<AUMIDIEventList>.offset(of: \.eventList)!
    private let scratchLeft: UnsafeMutablePointer<Float>
    private let scratchRight: UnsafeMutablePointer<Float>
    private var keys = [UInt16](repeating: 0, count: 128)
    private var pizzicato = false
    private var ramps = [ParameterRamp?](repeating: nil, count: PerformanceParameter.allCases.count)
    // One bit per published address. Iterate only the parameters currently ramping.
    private var activeRamps: UInt64 = 0

    init(sampleRate: Double, capacity: AUAudioFrameCount) {
        self.capacity = capacity
        model = StringsModel(sampleRate: sampleRate)
        scratchLeft = .allocate(capacity: Int(capacity))
        scratchRight = .allocate(capacity: Int(capacity))
    }

    deinit {
        scratchLeft.deallocate()
        scratchRight.deallocate()
    }

    func reset() {
        activeRamps = 0
        clear()
    }

    private func clear() {
        model.releaseAll()
        for note in keys.indices { keys[note] = 0 }
        pizzicato = false
    }

    func render(frames: AUAudioFrameCount, time: Float64, output: UnsafeMutablePointer<AudioBufferList>,
                events: UnsafePointer<AURenderEvent>?, settings: PerformanceSettings) -> AUAudioUnitStatus {
        let buffers = UnsafeMutableAudioBufferListPointer(output)
        guard (1...2).contains(buffers.count) else { return kAudioUnitErr_FormatNotSupported }
        let size = frames * UInt32(MemoryLayout<Float>.stride)
        for index in buffers.indices {
            if buffers[index].mData == nil {
                buffers[index].mData = UnsafeMutableRawPointer(index == 0 ? scratchLeft : scratchRight)
            } else if buffers[index].mDataByteSize < size {
                return kAudio_ParamError
            }
            buffers[index].mDataByteSize = size
        }
        let left = buffers[0].mData!.assumingMemoryBound(to: Float.self)
        let right = buffers.count == 2 ? buffers[1].mData!.assumingMemoryBound(to: Float.self) : scratchRight

        forEachActiveRamp { control, index in
            if settings[control] != ramps[index]?.target { cancelRamp(control) }
        }
        settings.apply(to: model, excluding: activeRamps)

        var rendered = 0
        var event = events
        while let current = event {
            let head = current.pointee.head
            let timeOffset = Double(head.eventSampleTime) - time
            if timeOffset.isFinite && timeOffset >= Double(frames) { break }
            let offset = max(rendered, timeOffset > 0 && timeOffset.isFinite ? Int(timeOffset) : 0)
            if offset > rendered {
                renderSegment(left + rendered, right + rendered, frames: UInt32(offset - rendered))
                rendered = offset
            }
            switch head.eventType {
            case .MIDI:
                let midi = current.pointee.MIDI
                if midi.length == 3, let message = StringsMIDI(status: midi.data.0, first: midi.data.1, second: midi.data.2) {
                    handle(message)
                }
            case .midiEventList:
                // The list uses variable-sized trailing storage. Visit it in the host's
                // buffer so packets beyond the first never pass through a copied struct.
                let list = UnsafeRawPointer(current).advanced(by: midiListOffset)
                    .assumingMemoryBound(to: MIDIEventList.self)
                MIDIEventListForEachEvent(list, { context, _, message in
                    guard let context, let midi = StringsMIDI(ump: message) else { return }
                    Unmanaged<InstrumentRender>.fromOpaque(context).takeUnretainedValue().handle(midi)
                }, Unmanaged.passUnretained(self).toOpaque())
            case .parameter, .parameterRamp:
                let parameter = current.pointee.parameter
                if parameter.value.isFinite, let control = PerformanceParameter(address: parameter.parameterAddress) {
                    let value = control.clamped(parameter.value)
                    settings[control] = value
                    let duration = head.eventType == .parameterRamp ? parameter.rampDurationSampleFrames : 0
                    if duration > 0, !control.isSwitch, !control.isIndexed {
                        beginRamp(control, target: value, duration: duration)
                    } else {
                        cancelRamp(control)
                        model.setPerformance(control, value: value)
                    }
                }
            default:
                break
            }
            event = head.next.map { UnsafePointer($0) }
        }
        renderSegment(left + rendered, right + rendered, frames: frames - UInt32(rendered))
        if buffers.count == 1 {
            for index in 0..<Int(frames) { left[index] = (left[index] + right[index]) * 0.5 }
        }
        return noErr
    }

    private func beginRamp(_ control: PerformanceParameter, target: Float, duration: AUAudioFrameCount) {
        let index = Int(control.rawValue)
        let previousRamp = activeRamps & (1 << control.rawValue) != 0 ? ramps[index] : nil
        let start = previousRamp?.value ?? model.automationStart(for: control)
        ramps[index] = ParameterRamp(start: start, target: target, duration: duration)
        activeRamps |= 1 << control.rawValue
    }

    private func cancelRamp(_ control: PerformanceParameter) {
        activeRamps &= ~(1 << control.rawValue)
        ramps[Int(control.rawValue)] = nil
    }

    private func forEachActiveRamp(_ visit: (PerformanceParameter, Int) -> Void) {
        var remaining = activeRamps
        while remaining != 0 {
            let index = remaining.trailingZeroBitCount
            remaining &= remaining - 1
            if let control = PerformanceParameter(rawValue: UInt32(index)) {
                visit(control, index)
            }
        }
    }

    private func renderSegment(_ left: UnsafeMutablePointer<Float>, _ right: UnsafeMutablePointer<Float>,
                               frames: AUAudioFrameCount) {
        var frame = 0
        while frame < frames && activeRamps != 0 {
            forEachActiveRamp { control, index in
                guard var ramp = ramps[index] else { return }
                model.automate(control, value: ramp.value)
                if ramp.elapsed == ramp.duration {
                    cancelRamp(control)
                } else {
                    ramp.elapsed += 1
                    ramps[index] = ramp
                }
            }
            model.render(left + frame, right + frame, frames: 1)
            frame += 1
        }
        model.render(left + frame, right + frame, frames: frames - UInt32(frame))
    }

    private func handle(_ event: StringsMIDI) {
        switch event {
        case let .press(channel, note, velocity):
            keys[note] |= UInt16(1) << channel
            model.noteOn(note, velocity: Float(velocity) / 127, pizzicato: pizzicato)
        case let .release(channel, note):
            keys[note] &= ~(UInt16(1) << channel)
            if keys[note] == 0 { model.noteOff(note) }
        case let .expression(value):
            model.setExpression(Float(value) / 127)
        case let .sustain(value):
            model.sustain(Float(value) / 127)
        case let .pizzicato(down):
            pizzicato = down
        case .panic:
            clear()
        }
    }
}
