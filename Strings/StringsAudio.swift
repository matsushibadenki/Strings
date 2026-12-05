import AVFoundation
import Synchronization

private enum NoteCommand {
    case press(note: Int, velocity: Float, pizzicato: Bool)
    case release(Int)
    case sustain(Bool)
    case expression(Float)
    case allOff
}

/// Single producer (UI), single consumer (audio callback).
private final class NoteQueue: @unchecked Sendable {
    private static let capacity = 256
    private let commands = UnsafeMutablePointer<NoteCommand>.allocate(capacity: capacity)
    private let read = Atomic<Int>(0)
    private let write = Atomic<Int>(0)
    private let reset = Atomic<Bool>(false)

    init() {
        commands.initialize(repeating: .allOff, count: Self.capacity)
    }

    deinit {
        commands.deinitialize(count: Self.capacity)
        commands.deallocate()
    }

    func push(_ command: NoteCommand) {
        let tail = write.load(ordering: .relaxed)
        let next = (tail + 1) % Self.capacity
        if next == read.load(ordering: .acquiring) {
            reset.store(true, ordering: .releasing)
            return
        }
        commands[tail] = command
        write.store(next, ordering: .releasing)
    }

    func drain(into model: StringsModel) {
        var head = read.load(ordering: .relaxed)
        if reset.exchange(false, ordering: .acquiringAndReleasing) {
            read.store(write.load(ordering: .acquiring), ordering: .releasing)
            model.releaseAll()
            return
        }
        let tail = write.load(ordering: .acquiring)
        while head != tail {
            switch commands[head] {
            case let .press(note, velocity, pizzicato): model.noteOn(note, velocity: velocity, pizzicato: pizzicato)
            case let .release(note): model.noteOff(note)
            case let .sustain(down): model.sustain(down ? 1 : 0)
            case let .expression(value): model.setExpression(value)
            case .allOff: model.releaseAll()
            }
            head = (head + 1) % Self.capacity
        }
        read.store(head, ordering: .releasing)
    }
}

@MainActor
final class StringsAudio: ObservableObject {
    @Published private(set) var unavailable = false
    private let worker = AudioEngineWorker()
    private var queue = NoteQueue()
    private var generation = 0
    private var starting = false

    func start() {
        guard !starting else { return }
        starting = true
        let request = generation
        worker.start(notes: queue) { [weak self] running in
            guard let self, self.generation == request else { return }
            self.starting = false
            self.unavailable = !running
        }
    }

    func stop() {
        generation += 1
        starting = false
        queue = NoteQueue()
        worker.stop()
    }

    func noteOn(_ note: Int, velocity: Int, pizzicato: Bool) {
        queue.push(.press(note: note, velocity: Float(velocity) / 100, pizzicato: pizzicato))
    }

    func midiNoteOn(_ note: Int, velocity: Int, pizzicato: Bool) {
        queue.push(.press(note: note, velocity: Float(velocity) / 127, pizzicato: pizzicato))
    }

    func noteOff(_ note: Int) { queue.push(.release(note)) }
    func sustain(_ down: Bool) { queue.push(.sustain(down)) }
    func midiExpression(_ value: Int) { queue.push(.expression(Float(min(127, max(0, value))) / 127)) }
    func releaseAll() { queue.push(.allOff) }

    func setBowing(_ articulation: BowArticulation) {
        worker.bowing.store(articulation.rawValue, ordering: .relaxed)
    }

    func setPerformance(_ parameter: PerformanceParameter, value: Float) {
        worker.performance[parameter] = value
    }
}

/// Serializes engine and session lifecycle work away from the UI and render threads.
private final class AudioEngineWorker: @unchecked Sendable {
    private let lifecycle = DispatchQueue(label: "com.local.BowedStrings.audio", qos: .userInitiated)
    private var engine: AVAudioEngine?
    let performance = PerformanceSettings()
    let bowing = Atomic<Int>(BowArticulation.sustained.rawValue)

    func start(notes: NoteQueue, completion: @escaping @MainActor @Sendable (Bool) -> Void) {
        lifecycle.async {
            let running = (try? self.startEngine(notes: notes)) != nil
            DispatchQueue.main.async { completion(running) }
        }
    }

    func stop() {
        lifecycle.async {
            self.engine?.stop()
            self.engine = nil
            #if os(iOS)
            try? AVAudioSession.sharedInstance().setActive(false, options: .notifyOthersOnDeactivation)
            #endif
        }
    }

    private func startEngine(notes: NoteQueue) throws {
        if engine?.isRunning == true { return }
        engine = nil
        let newEngine = AVAudioEngine()
        #if os(iOS)
        let session = AVAudioSession.sharedInstance()
        try session.setCategory(.playback, mode: .default)
        try session.setPreferredIOBufferDuration(0.005)
        try session.setActive(true)
        let deviceRate = session.sampleRate
        #else
        let deviceRate = newEngine.outputNode.outputFormat(forBus: 0).sampleRate
        #endif
        guard let format = AVAudioFormat(standardFormatWithSampleRate: min(48_000, max(44_100, deviceRate)), channels: 2) else {
            throw NSError(domain: NSOSStatusErrorDomain, code: Int(kAudioUnitErr_FormatNotSupported))
        }
        let model = StringsModel(sampleRate: format.sampleRate)
        let source = AVAudioSourceNode(format: format) { [weak self] _, _, count, data in
            let buffers = UnsafeMutableAudioBufferListPointer(data)
            guard buffers.count == 2,
                  let left = buffers[0].mData?.assumingMemoryBound(to: Float.self),
                  let right = buffers[1].mData?.assumingMemoryBound(to: Float.self) else {
                return kAudio_ParamError
            }
            if let self {
                let articulation = BowArticulation(rawValue: self.bowing.load(ordering: .relaxed))
                self.performance.apply(to: model, bowing: articulation)
            }
            notes.drain(into: model)
            model.render(left, right, frames: count)
            return noErr
        }
        newEngine.attach(source)
        newEngine.connect(source, to: newEngine.mainMixerNode, format: format)
        try newEngine.start()
        engine = newEngine
    }
}
