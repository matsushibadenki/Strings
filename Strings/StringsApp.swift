import CoreMIDI
import SwiftUI

@main
struct StringsApp: App {
    var body: some Scene {
        #if os(macOS)
        Window("", id: "instrument") {
            StringsView()
                .frame(minWidth: 820)
        }
        .defaultSize(width: 900, height: 310)
        .windowResizability(.contentSize)
        #else
        WindowGroup { StringsView() }
        #endif
    }
}

struct StringsView: View {
    private static let defaultVelocity = 60.0

    @StateObject private var audio = StringsAudio()
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Environment(\.scenePhase) private var phase
    #if os(macOS)
    @Environment(\.appearsActive) private var windowIsActive
    #endif
    @State private var midi = MIDIInput()
    @State private var demoTask: Task<Void, Never>?
    @State private var demoNotes: Set<Int> = []
    @State private var midiKeys: Set<MIDIKey> = []
    @State private var midiSustainSources: Set<MIDIEndpointRef> = []
    @State private var midiExpressionSource: MIDIEndpointRef?
    @State private var midiExpressionValue = 127
    @State private var midiPizzicatoSources: Set<MIDIEndpointRef> = []
    @State private var octave = 4
    @State private var velocity = Self.defaultVelocity
    @State private var sustain = false
    @State private var pizzicato = false
    @State private var touches: Set<Int> = []
    @State private var keyboardGeneration = 0
    @State private var accessibilityNotes: [Int: UUID] = [:]
    @State private var info = false
    @State private var performanceValues = Dictionary(uniqueKeysWithValues: PerformanceParameter.allCases.filter(\.usesStandaloneParameterBinding).map { control in
        let stored = UserDefaults.standard.object(forKey: control.preferencesKey)
        let saved = (stored as? NSNumber)?.floatValue ?? (stored as? String).flatMap { Float($0) }
        return (control, control.clamped(saved ?? control.defaultValue))
    })
    @AppStorage("waveguide") private var waveguide = true
    @AppStorage("legato") private var legato = false
    @AppStorage("spiccato") private var spiccato = false
    @AppStorage("tremolo") private var tremolo = false
    @State private var panelTab: PanelTab = .strings
    @State private var visibleNotes = 14
    var playsAudio = true

    private let accent = Color(red: 0.81, green: 0.77, blue: 1)

    private let playingHelp: LocalizedStringKey = "Play chords on the keyboard or connect a MIDI controller. Switch to pizzicato to pluck the next notes."

    var body: some View {
        Group {
            #if os(macOS)
            VStack(alignment: .leading, spacing: 12) {
                HStack(alignment: .top, spacing: 6) {
                    if panelTab == .strings { instrumentPanels } else { effectPanels }
                }
                .fixedSize(horizontal: false, vertical: true)
                panelTabs
                keyboard(.full, labels: true, miniature: true)
                    .frame(height: 108)
                    .id(keyboardGeneration)
            }
            .padding(.horizontal, 16)
            .padding(.vertical, 16)
            .fixedSize(horizontal: false, vertical: true)
            #else
            GeometryReader { proxy in
                let wide = proxy.size.width >= 580
                let compact = proxy.size.height < 450
                VStack(alignment: .leading, spacing: 8) {
                    mobileKnobs
                    audioRetry
                    controls
                    panelTabs
                    keyboard(KeyboardLayout(octave: octave, whiteCount: wide ? 14 : 7), labels: !compact)
                        .frame(height: min(270, max(compact ? 106 : 120, proxy.size.height * 0.29)))
                        .id(KeyWindow(octave: octave, wide: wide, generation: keyboardGeneration))
                }
                .frame(maxHeight: .infinity, alignment: .top)
                .padding(.horizontal, 16)
                .padding(.vertical, 8)
                .onChange(of: wide, initial: true) { _, newValue in
                    releaseKeys()
                    visibleNotes = newValue ? 14 : 7
                    octave = min(octave, maximumOctave)
                }
            }
            #endif
        }
        .background {
            LinearGradient(colors: [Color(red: 0.16, green: 0.13, blue: 0.22), Color(red: 0.075, green: 0.065, blue: 0.10)],
                           startPoint: .topLeading, endPoint: .bottomTrailing)
                .overlay(alignment: .bottom) {
                    RadialGradient(colors: [accent.opacity(0.26), .clear], center: .bottom,
                                   startRadius: 0, endRadius: 420)
                        .opacity(min(0.8, Double(pressedNotes.count) * 0.22))
                        .animation(InstrumentMotion.release.animation(reduced: reduceMotion), value: pressedNotes.count)
                }
                .ignoresSafeArea()
        }
        .preferredColorScheme(.dark)
        .tint(accent)
        .task {
            if !reduceMotion { InstrumentMotion.prepare() }
            guard playsAudio else { return }
            for (parameter, value) in performanceValues {
                audio.setPerformance(parameter, value: value)
            }
            midi.start(receive: receiveMIDI, disconnected: disconnectMIDI)
            if phase == .active { audio.start() }
        }
        .onDisappear {
            stopAllSound()
            midi.stop()
            audio.stop()
        }
        .onChange(of: waveguide, initial: true) { _, enabled in
            audio.setPerformance(.waveguide, value: enabled ? 1 : 0)
        }
        .onChange(of: bowArticulation.wrappedValue, initial: true) { _, value in
            if demoTask == nil { audio.setBowing(value) }
        }
        #if os(macOS)
        .onChange(of: windowIsActive) { _, active in
            if !active {
                stopDemo()
                releaseKeys()
            }
        }
        #endif
        .onChange(of: phase) { _, value in
            if value == .active {
                if playsAudio { audio.start() }
            } else {
                stopDemo()
                releaseKeys()
                #if os(iOS)
                if value == .background {
                    stopAllSound()
                    audio.stop()
                }
                #endif
            }
        }
        .onReceive(NotificationCenter.default.publisher(for: .AVAudioEngineConfigurationChange)
            .receive(on: RunLoop.main)) { _ in
            guard playsAudio else { return }
            #if os(iOS)
            guard phase == .active else { return }
            #endif
            stopAllSound()
            audio.start()
        }
        .alert("Playing Strings", isPresented: $info) {
            Button("OK", role: .cancel) {}
        } message: {
            Text(playingHelp)
        }
    }

    @ViewBuilder
    private var audioRetry: some View {
        if audio.unavailable {
            Button("Retry audio", systemImage: "speaker.slash") { audio.start() }
                .font(.callout)
        }
    }

    private func performanceSwitch(_ parameter: PerformanceParameter) -> Binding<Bool> {
        let setting = performanceBinding(parameter)
        return Binding(get: { setting.wrappedValue >= 0.5 },
                       set: { setting.wrappedValue = $0 ? 1 : 0 })
    }

    private var filterSlopeSwitch: some View {
        let slope = performanceSwitch(.filterSlope12)
        let value: LocalizedStringKey = slope.wrappedValue ? "12 dB/oct" : "24 dB/oct"
        return Toggle(isOn: slope) {
            HardwareSwitchFace(width: 92) {
                Text(value)
                    .font(.caption.monospacedDigit().weight(.bold))
            }
        }
        .toggleStyle(.button)
        .buttonStyle(InstrumentButtonStyle())
        .accessibilityLabel(Text("Filter slope"))
        .accessibilityValue(Text(value))
        .help(Text("Filter slope"))
    }

    private var filterSwitch: some View {
        pedalToggle("line.diagonal", label: "Low-pass filter", isOn: performanceSwitch(.filterEnabled))
    }

    private var waveguideSwitch: some View {
        pedalToggle("waveform", label: "Waveguide", isOn: $waveguide)
            .help(Text("Uses the waveguide for bowing and pizzicato, starting with the next note."))
    }

    // The control travels in equal ratios while the saved and AU values are in Hz.
    private func cutoffPosition(_ hz: Double) -> Double {
        let range = PerformanceParameter.filterCutoff.range
        return 100 * log(hz / Double(range.lowerBound)) /
            log(Double(range.upperBound / range.lowerBound))
    }

    private var cutoffControl: Binding<Double> {
        let setting = performanceBinding(.filterCutoff)
        let range = PerformanceParameter.filterCutoff.range
        return Binding(get: { cutoffPosition(setting.wrappedValue) },
                       set: { setting.wrappedValue = Double(range.lowerBound) *
                           pow(Double(range.upperBound / range.lowerBound), $0 / 100) })
    }

    private var cutoffReadout: String {
        let hz = performanceBinding(.filterCutoff).wrappedValue
        return hz.formatted(.number.precision(.fractionLength(0))) + " Hz"
    }

    private var pressedNotes: Set<Int> {
        touches.union(accessibilityNotes.keys).union(midiKeys.map(\.note)).union(demoNotes)
    }

    private func keyboard(_ layout: KeyboardLayout, labels: Bool, miniature: Bool = false) -> some View {
        KeyboardView(
            layout: layout,
            pressed: pressedNotes,
            showLabels: labels,
            miniature: miniature,
            onTouches: updateTouches,
            onAccessibilityPlay: playAccessibleNote
        )
    }

    private enum PanelTab {
        case strings, effects
    }

    private var panelTabs: some View {
        HStack(spacing: 8) {
            Picker("Parameter panels", selection: $panelTab) {
                Text("Strings").tag(PanelTab.strings)
                Text("Effects").tag(PanelTab.effects)
            }
            .pickerStyle(.segmented)
            .labelsHidden()
            .frame(maxWidth: 264)
            iconButton("arrow.counterclockwise", label: "Reset parameters",
                       help: "Restore the instrument and effect controls to their defaults.",
                       action: resetParameters)
            #if os(macOS)
            Spacer(minLength: 8)
            if audio.unavailable {
                iconButton("speaker.slash", label: "Retry audio") { audio.start() }
            } else {
                demoButton
            }
            iconButton("stop.circle", label: "Stop all sound", action: stopAllSound)
                .keyboardShortcut(.escape, modifiers: [])
            infoButton
            #endif
        }
    }

    private func panel<Content: View>(_ title: LocalizedStringKey,
                                       @ViewBuilder content: () -> Content) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(title)
                .font(SynthControlFinish.legend)
                .foregroundStyle(SynthControlFinish.ink)
                .accessibilityAddTraits(.isHeader)
            content()
        }
        #if os(iOS)
        .frame(maxWidth: .infinity, alignment: .leading)
        #endif
        .padding(.horizontal, 6)
        .padding(.vertical, 6)
        #if os(macOS)
        .frame(maxHeight: .infinity, alignment: .topLeading)
        #endif
        .background(.white.opacity(0.045), in: RoundedRectangle(cornerRadius: 12))
        .overlay {
            RoundedRectangle(cornerRadius: 12)
                .strokeBorder(.white.opacity(0.2), lineWidth: 1)
                .allowsHitTesting(false)
        }
    }

    #if os(iOS)
    private var mobileKnobs: some View {
        ViewThatFits(in: .vertical) {
            mobilePanels.fixedSize(horizontal: false, vertical: true)
            ScrollView { mobilePanels }
        }
    }

    private var mobilePanels: some View {
        VStack(alignment: .leading, spacing: 6) {
            if panelTab == .strings {
                panel("Body and space") {
                    mobileGrid {
                        bodyKnobs
                        outputKnobs
                    }
                }
                articulationPanel
            } else {
                effectPanels
            }
        }
    }

    private func mobileGrid<Content: View>(@ViewBuilder content: () -> Content) -> some View {
        LazyVGrid(columns: [GridItem(.adaptive(minimum: RotaryKnob.cellWidth), spacing: 3, alignment: .leading)],
                  spacing: 4, content: content)
    }
    #else
    @ViewBuilder
    private var instrumentPanels: some View {
        panel("Body and space") {
            HStack(spacing: 3) { bodyKnobs }
            HStack(spacing: 3) { outputKnobs }
        }
        articulationPanel
        panel("Performance") {
            HStack(spacing: 3) {
                sustainSwitch
                waveguideSwitch
            }
        }
    }
    #endif

    private var articulationPanel: some View {
        panel("Articulation") {
            #if os(macOS)
            HStack(alignment: .top, spacing: 6) {
                VStack(alignment: .leading, spacing: 6) {
                    bowGroup
                    expressionGroup
                }
                VStack(alignment: .leading, spacing: 6) {
                    attackGroup
                    stringsGroup
                }
            }
            #else
            attackGroup
            bowGroup
            stringsGroup
            expressionGroup
            #endif
        }
    }

    private var bowGroup: some View {
        controlGroup("Bow") { bowKnobs }
    }

    private var attackGroup: some View {
        controlGroup("Playing style") {
            bowingKnob
            performanceKnob("Transition", parameter: .legatoTransition)
            pizzicatoSwitch
        }
    }

    private var stringsGroup: some View {
        controlGroup("Strings and bridge") {
            stringKnob
            fingerPositionKnob
            harmonicsSwitch
            muteSwitch
            #if os(iOS)
            waveguideSwitch
            #endif
        }
    }

    private var expressionGroup: some View {
        controlGroup("Dynamics and expression") {
            RotaryKnob(title: "Velocity", label: "Velocity", value: $velocity,
                       defaultValue: Self.defaultVelocity, range: 5...100)
            performanceKnob("Expr.", parameter: .expression)
            performanceKnob("Vibrato", parameter: .vibrato)
        }
    }

    private func controlGroup<Content: View>(_ title: LocalizedStringKey,
                                              @ViewBuilder content: () -> Content) -> some View {
        panel(title) {
            #if os(macOS)
            HStack(spacing: 3, content: content)
            #else
            mobileGrid(content: content)
            #endif
        }
    }

    @ViewBuilder
    private var effectPanels: some View {
        #if os(macOS)
        VStack(alignment: .leading, spacing: 6) {
            HStack(alignment: .top, spacing: 6) {
                filterPanel
                reverbPanel
            }
            equalizerPanels
        }
        #else
        filterPanel
        reverbPanel
        equalizerPanels
        #endif
    }

    private var reverbPanel: some View {
        panel("Space") {
            performanceKnob("Reverb", parameter: .roomReverb)
        }
    }

    private var equalizerSwitch: some View {
        pedalToggle("slider.horizontal.3", label: "Equalizer", isOn: performanceSwitch(.eqEnabled))
            .help(Text("Turn the equalizer on or off."))
    }

    private var equalizerPanels: some View {
        panel("Equalizer") {
            #if os(macOS)
            HStack(alignment: .center, spacing: 8) {
                equalizerSwitch
                equalizerBands
            }
            #else
            VStack(alignment: .leading, spacing: 6) {
                equalizerSwitch
                equalizerBands
            }
            #endif
        }
        .fixedSize(horizontal: false, vertical: true)
    }

    @ViewBuilder
    private var equalizerBands: some View {
        equalizerBand("Low EQ", frequency: .lowEqFrequency, gain: .lowEqGain, q: .lowEqQ)
        equalizerBand("Mid EQ", frequency: .midEqFrequency, gain: .midEqGain, q: .midEqQ)
        equalizerBand("High EQ", frequency: .highEqFrequency, gain: .highEqGain, q: .highEqQ)
    }

    private func equalizerBand(_ title: LocalizedStringKey, frequency: PerformanceParameter,
                               gain: PerformanceParameter, q: PerformanceParameter) -> some View {
        panel(title) {
            HStack(spacing: 3) {
                equalizerKnob("Freq.", parameter: frequency)
                equalizerKnob("Gain", parameter: gain)
                equalizerKnob("Q", parameter: q)
            }
        }
    }

    private func equalizerKnob(_ title: LocalizedStringKey, parameter: PerformanceParameter) -> some View {
        let value = performanceBinding(parameter)
        let label = LocalizedStringKey(parameter.label)
        let minimum = Double(parameter.range.lowerBound)
        let maximum = Double(parameter.range.upperBound)
        if parameter.usesHertz {
            let ratio = log(maximum / minimum)
            let knob = Binding(
                get: { 100 * log(value.wrappedValue / minimum) / ratio },
                set: { value.wrappedValue = (minimum * exp(ratio * $0 / 100)).rounded() }
            )
            return RotaryKnob(title: title, label: label, value: knob,
                              defaultValue: 100 * log(Double(parameter.defaultValue) / minimum) / ratio,
                              step: 0.1,
                              readoutOverride: value.wrappedValue.formatted(.number.precision(.fractionLength(0))) + " Hz")
        }
        let formatted = value.wrappedValue.formatted(.number.precision(.fractionLength(0...2)))
        return RotaryKnob(title: title, label: label, value: value, defaultValue: Double(parameter.defaultValue),
                          range: minimum...maximum, step: parameter.usesDecibels ? 0.1 : 0.05,
                          adjustmentStep: parameter.usesDecibels ? 0.5 : 0.1,
                          readoutOverride: parameter.usesDecibels ? formatted + " dB" : formatted)
    }

    private var filterPanel: some View {
        panel("Filter") {
            #if os(macOS)
            HStack(spacing: 3) { filterKnobs }
            HStack(spacing: 3) {
                filterSwitch
                filterSlopeSwitch
            }
            #else
            ViewThatFits(in: .horizontal) {
                HStack(spacing: 3) {
                    filterKnobs
                    filterSwitch
                    filterSlopeSwitch
                }
                VStack(alignment: .leading, spacing: 4) {
                    HStack(spacing: 3) { filterKnobs }
                    HStack(spacing: 3) {
                        filterSwitch
                        filterSlopeSwitch
                    }
                }
            }
            #endif
        }
    }

    @ViewBuilder
    private var bodyKnobs: some View {
        performanceKnob("Volume", parameter: .volume)
        performanceKnob("Body", parameter: .body)
        performanceKnob("Width", parameter: .ensemble)
    }

    @ViewBuilder
    private var outputKnobs: some View {
        performanceKnob("Brightness", parameter: .brightness)
        performanceKnob("Tuning", parameter: .tuning)
        instrumentKnob
    }

    private var instrumentKnob: some View {
        let value = performanceBinding(.instrument)
        let model = InstrumentModel(rawValue: Int(value.wrappedValue)) ?? .original
        return RotaryKnob(title: "Instrument", label: "Instrument model", value: value,
                          defaultValue: 0, range: 0...4, dragDistance: 110,
                          adjustmentStep: 1, choice: LocalizedStringKey(model.shortLabel))
            .help(Text(LocalizedStringKey(model.label)))
    }

    @ViewBuilder
    private var bowKnobs: some View {
        performanceKnob("Bite", parameter: .bowBite)
        performanceKnob("Pressure", parameter: .bowPressure)
        performanceKnob("Contact", parameter: .bowPosition, label: "Bow position (fingerboard to bridge)")
        performanceKnob("Bow stroke", parameter: .bowTravel)
        performanceKnob("Bow speed", parameter: .bowSpeed)
            .disabled(!waveguide)
    }

    @ViewBuilder
    private var filterKnobs: some View {
        RotaryKnob(title: "Cutoff", label: "Filter cutoff", value: cutoffControl,
                   defaultValue: cutoffPosition(Double(PerformanceParameter.filterCutoff.defaultValue)),
                   step: 0.1, readoutOverride: cutoffReadout)
        performanceKnob("Res.", parameter: .filterResonance)
    }

    private var sustainSwitch: some View {
        pedalToggle("waveform.path", label: "Sustain pedal", isOn: sustainToggle)
    }

    private var pizzicatoSwitch: some View {
        pedalToggle("hand.tap", label: "Pizzicato", isOn: $pizzicato)
    }

    private var infoButton: some View {
        iconButton("info.circle", label: "Playing Strings", help: playingHelp) { info = true }
    }

    private var bowingKnob: some View {
        let articulation = bowArticulation
        let choice = Binding<Double>(
            get: { Double(articulation.wrappedValue.rawValue) },
            set: { value in
                if let option = BowArticulation(rawValue: Int(value)) {
                    articulation.wrappedValue = option
                }
            }
        )
        return RotaryKnob(title: "Bowing", label: "Bowing", value: choice, defaultValue: 0,
                          range: 0...3, dragDistance: 75, adjustmentStep: 1,
                          choice: articulation.wrappedValue.label)
    }

    private var muteSwitch: some View {
        pedalToggle("speaker.wave.1", label: "Sordino", isOn: performanceSwitch(.mute))
            .disabled(!waveguide)
            .help(Text("Attach a mute to the bridge to soften the sound."))
    }

    private var harmonicsSwitch: some View {
        pedalToggle("sparkle", label: "Harmonics", isOn: performanceSwitch(.harmonics))
            .disabled(!waveguide)
            .help(Text("Use a light midpoint touch for bowed harmonics on the next note."))
    }

    private var stringKnob: some View {
        let value = performanceBinding(.stringSelection)
        let choices: [LocalizedStringKey] = ["Auto", "IV", "III", "II", "I"]
        return RotaryKnob(title: "String", label: "String selection", value: value, defaultValue: 0,
                          range: 0...4, dragDistance: 90, adjustmentStep: 1,
                          choice: choices[Int(value.wrappedValue)])
            .disabled(!waveguide)
            .help(Text("Choose a string from IV (lowest) to I (highest). Auto follows the finger position setting."))
    }

    private var fingerPositionKnob: some View {
        let value = performanceBinding(.fingerPosition)
        let position = Int(value.wrappedValue)
        return RotaryKnob(title: "Position", label: "Finger position", value: value, defaultValue: 0,
                          range: 0...12, dragDistance: 125, adjustmentStep: 1,
                          choice: position == 0 ? "Auto" : nil, readoutOverride: "+\(position)")
            .disabled(!waveguide)
            .help(Text("With String set to Auto, prefer this many semitones above an open string."))
    }

    private func performanceKnob(_ title: LocalizedStringKey, parameter: PerformanceParameter,
                                 label: LocalizedStringKey? = nil) -> some View {
        let tuning = parameter == .tuning
        return RotaryKnob(title: title, label: label ?? LocalizedStringKey(parameter.label),
                          value: performanceBinding(parameter), defaultValue: Double(parameter.defaultValue),
                          range: Double(parameter.range.lowerBound)...Double(parameter.range.upperBound),
                          step: tuning ? 0.1 : 1, adjustmentStep: tuning ? 0.1 : 2, showsHertz: tuning)
    }

    private var bowArticulation: Binding<BowArticulation> {
        Binding(
            get: {
                if spiccato { return .spiccato }
                if tremolo { return .tremolo }
                return legato ? .legato : .sustained
            },
            set: { option in
                legato = option == .legato
                spiccato = option == .spiccato
                tremolo = option == .tremolo
            }
        )
    }

    private func performanceBinding(_ parameter: PerformanceParameter) -> Binding<Double> {
        Binding(
            get: { Double(performanceValues[parameter] ?? parameter.defaultValue) },
            set: { setPerformanceValue(parameter, value: Float($0)) }
        )
    }

    private func setPerformanceValue(_ parameter: PerformanceParameter, value: Float) {
        let value = parameter.clamped(value)
        performanceValues[parameter] = value
        UserDefaults.standard.set(value, forKey: parameter.preferencesKey)
        audio.setPerformance(parameter, value: value)
    }

    private func resetParameters() {
        stopDemo()
        for parameter in PerformanceParameter.allCases where parameter.usesStandaloneParameterBinding {
            setPerformanceValue(parameter, value: parameter.defaultValue)
        }
        waveguide = PerformanceParameter.waveguide.defaultValue >= 0.5
        legato = PerformanceParameter.legato.defaultValue >= 0.5
        spiccato = PerformanceParameter.spiccato.defaultValue >= 0.5
        tremolo = PerformanceParameter.tremolo.defaultValue >= 0.5
        audio.setPerformance(.waveguide, value: PerformanceParameter.waveguide.defaultValue)
        audio.setBowing(bowArticulation.wrappedValue)
        velocity = Self.defaultVelocity
        pizzicato = false
        sustain = false
        updateSustain()
    }

    private var maximumOctave: Int { visibleNotes == 14 ? 6 : 7 }

    #if os(iOS)
    private var controls: some View {
        panel("Performance") {
            ViewThatFits(in: .horizontal) {
                HStack(spacing: 3) {
                    octaveControls
                    sustainSwitch
                    demoButton
                    iconButton("stop.circle", label: "Stop all sound", action: stopAllSound)
                    infoButton
                }
                VStack(alignment: .leading, spacing: 3) {
                    HStack(spacing: 3) {
                        octaveControls
                        sustainSwitch
                    }
                    HStack(spacing: 3) {
                        demoButton
                        iconButton("stop.circle", label: "Stop all sound", action: stopAllSound)
                        infoButton
                    }
                }
            }
        }
    }

    private var octaveControls: some View {
        HStack(spacing: 0) {
            iconButton("chevron.left", label: "Lower octave") { shift(-1) }
                .disabled(octave == 0)
            Group {
                if octave == 0 {
                    Text("Bass")
                } else if octave == maximumOctave {
                    Text("Treble")
                } else {
                    Text(verbatim: "C\(octave)")
                }
            }
                .font(.subheadline.monospacedDigit().weight(.medium))
                .lineLimit(1)
                .minimumScaleFactor(0.65)
                .frame(minWidth: 30)
                .accessibilityLabel(Text("Octave range"))
                .accessibilityValue(Text(verbatim: rangeDescription))
            iconButton("chevron.right", label: "Higher octave") { shift(1) }
                .disabled(octave == maximumOctave)
        }
        .background(.white.opacity(0.06), in: RoundedRectangle(cornerRadius: 12))
    }
    #endif

    private func pedalToggle(_ symbol: String, label: LocalizedStringKey, isOn: Binding<Bool>) -> some View {
        Toggle(isOn: isOn) {
            HardwareSwitchFace(active: isOn.wrappedValue) {
                Image(systemName: symbol)
                    .font(.system(size: 13, weight: .bold))
            }
        }
        .toggleStyle(.button)
        .buttonStyle(InstrumentButtonStyle())
        .accessibilityLabel(Text(label))
        .help(Text(label))
    }

    private var rangeDescription: String {
        let layout = KeyboardLayout(octave: octave, whiteCount: visibleNotes)
        return "\(noteName(layout.white.first ?? 21)) – \(noteName(layout.white.last ?? 108))"
    }

    private func iconButton(_ symbol: String, label: LocalizedStringKey,
                            help: LocalizedStringKey? = nil, active: Bool = false,
                            action: @escaping () -> Void) -> some View {
        Button(action: action) {
            HardwareSwitchFace(active: active) {
                Image(systemName: symbol)
                    .font(.system(size: 13, weight: .bold))
            }
        }
        .buttonStyle(InstrumentButtonStyle())
        .accessibilityLabel(Text(label))
        .help(Text(help ?? label))
    }

    private var demoButton: some View {
        iconButton(demoTask == nil ? "play.circle" : "stop.circle.fill",
                   label: demoTask == nil ? "Play Clair de lune excerpt" : "Stop Clair de lune excerpt",
                   active: demoTask != nil) {
            if demoTask == nil {
                playDemo()
            } else {
                stopDemo()
            }
        }
        .disabled(audio.unavailable || !playsAudio)
    }

    private func playDemo() {
        let plucked = pizzicato || !midiPizzicatoSources.isEmpty
        let articulation = bowArticulation.wrappedValue
        stopAllSound()
        // The score has independent inner voices. The live legato mode is monophonic.
        audio.setBowing(articulation == .legato ? .sustained : articulation)
        let clock = ContinuousClock()
        let start = clock.now
        demoTask = Task { @MainActor in
            do {
                for event in clairDeLune {
                    try await clock.sleep(until: start.advanced(by: .milliseconds(event.time)))
                    try Task.checkCancellation()
                    switch event.action {
                    case let .play(note, velocity):
                        audio.midiNoteOn(note, velocity: velocity, pizzicato: plucked)
                        demoNotes.insert(note)
                    case let .release(note):
                        audio.noteOff(note)
                        demoNotes.remove(note)
                    case let .expression(value):
                        audio.midiExpression(value)
                    }
                }
                // Let the final release decay at the written expression level.
                try await clock.sleep(until: start.advanced(by: .milliseconds((clairDeLune.last?.time ?? 0) + 180)))
                try Task.checkCancellation()
                demoTask = nil
                restoreDemoControls()
            } catch {
                // The caller already cleared the visible notes and stopped the demo.
            }
        }
    }

    private func stopDemo() {
        guard let demoTask else { return }
        demoTask.cancel()
        self.demoTask = nil
        demoNotes.removeAll()
        audio.releaseAll()
        restoreDemoControls()
    }

    private func restoreDemoControls() {
        audio.setBowing(bowArticulation.wrappedValue)
        audio.midiExpression(midiExpressionValue)
        updateSustain()
    }

    private func shift(_ direction: Int) {
        releaseKeys()
        octave = min(maximumOctave, max(0, octave + direction))
    }

    private func updateTouches(_ notes: Set<Int>) {
        // A dragged finger can leave one key and enter another in the same update.
        let releases = touches.subtracting(notes).filter { accessibilityNotes[$0] == nil && !hasMIDIKey($0) }
        let presses = notes.subtracting(touches).sorted()
        if !presses.isEmpty { stopDemo() }
        let plucked = pizzicato || !midiPizzicatoSources.isEmpty
        let connect = bowArticulation.wrappedValue == .legato && !plucked
        if !connect { releases.forEach(audio.noteOff) }
        for note in presses { audio.noteOn(note, velocity: Int(velocity), pizzicato: plucked) }
        if connect { releases.forEach(audio.noteOff) }
        touches = notes
    }

    private func releaseKeys() {
        for note in touches.union(accessibilityNotes.keys) where !hasMIDIKey(note) { audio.noteOff(note) }
        touches = []
        accessibilityNotes = [:]
        keyboardGeneration += 1
    }

    private func stopAllSound() {
        stopDemo()
        touches.removeAll()
        accessibilityNotes.removeAll()
        midiKeys.removeAll()
        midiSustainSources.removeAll()
        midiPizzicatoSources.removeAll()
        midiExpressionSource = nil
        midiExpressionValue = 127
        sustain = false
        keyboardGeneration += 1
        audio.releaseAll()
    }

    private var sustainToggle: Binding<Bool> {
        Binding(
            get: { sustain || !midiSustainSources.isEmpty },
            set: { enabled in
                sustain = enabled
                if !enabled { midiSustainSources.removeAll() }
                updateSustain()
            }
        )
    }

    private func updateSustain() {
        audio.sustain(demoTask == nil && (sustain || !midiSustainSources.isEmpty))
    }

    private func hasMIDIKey(_ note: Int) -> Bool { midiKeys.contains { $0.note == note } }

    private func receiveMIDI(_ source: MIDIEndpointRef, _ event: StringsMIDI) {
        #if os(iOS)
        guard phase != .background else { return }
        #endif
        switch event {
        case let .press(channel, note, velocity):
            stopDemo()
            midiKeys.insert(MIDIKey(source: source, channel: channel, note: note))
            audio.midiNoteOn(note, velocity: velocity, pizzicato: pizzicato || !midiPizzicatoSources.isEmpty)
        case let .release(channel, note):
            midiKeys.remove(MIDIKey(source: source, channel: channel, note: note))
            releaseMIDINote(note)
        case let .sustain(value):
            if value >= 64 { midiSustainSources.insert(source) } else { midiSustainSources.remove(source) }
            updateSustain()
        case let .expression(value):
            midiExpressionSource = source
            midiExpressionValue = value
            if demoTask == nil { audio.midiExpression(value) }
        case let .pizzicato(down):
            if down { midiPizzicatoSources.insert(source) } else { midiPizzicatoSources.remove(source) }
        case .panic:
            stopAllSound()
        }
    }

    private func disconnectMIDI(_ source: MIDIEndpointRef) {
        let released = midiKeys.filter { $0.source == source }
        midiKeys.subtract(released)
        for note in Set(released.map(\.note)) { releaseMIDINote(note) }
        midiSustainSources.remove(source)
        if midiExpressionSource == source {
            midiExpressionSource = nil
            midiExpressionValue = 127
            if demoTask == nil { audio.midiExpression(127) }
        }
        midiPizzicatoSources.remove(source)
        updateSustain()
    }

    private func releaseMIDINote(_ note: Int) {
        guard !hasMIDIKey(note), !touches.contains(note), accessibilityNotes[note] == nil else { return }
        audio.noteOff(note)
    }

    private func playAccessibleNote(_ note: Int) {
        stopDemo()
        let token = UUID()
        accessibilityNotes[note] = token
        audio.noteOn(note, velocity: Int(velocity), pizzicato: pizzicato || !midiPizzicatoSources.isEmpty)
        Task { @MainActor in
            try? await Task.sleep(for: .milliseconds(340))
            guard accessibilityNotes[note] == token else { return }
            accessibilityNotes[note] = nil
            if !touches.contains(note) && !hasMIDIKey(note) { audio.noteOff(note) }
        }
    }
}

// Shared materials for the panel hardware.
private enum SynthControlFinish {
    static let ink = Color(red: 0.83, green: 0.84, blue: 0.77)
    static let muted = Color(red: 0.62, green: 0.66, blue: 0.64)
    static let amber = Color(red: 1.0, green: 0.61, blue: 0.25)

    static let rim = LinearGradient(colors: [.black, Color(white: 0.21), .black],
                                    startPoint: .topLeading, endPoint: .bottomTrailing)
    static let turnedMetal = AngularGradient(
        colors: [Color(white: 0.75), Color(white: 0.25), .white, Color(white: 0.35), Color(white: 0.75)],
        center: .center
    )
    static let brushedMetal = LinearGradient(colors: [Color(white: 0.78), Color(white: 0.51), Color(white: 0.70)],
                                             startPoint: .top, endPoint: .bottom)

    static let legend = Font.system(size: 9, weight: .semibold, design: .monospaced)
}

private struct HardwareSwitchFace<Content: View>: View {
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Environment(\.isEnabled) private var enabled
    var width: CGFloat = 44
    var active = false
    @ViewBuilder let content: () -> Content

    var body: some View {
        Capsule()
            .fill(SynthControlFinish.rim)
            .overlay { Capsule().strokeBorder(.black, lineWidth: 1.5) }
            .overlay {
                Capsule().strokeBorder(SynthControlFinish.amber, lineWidth: 1.5)
                    .opacity(active ? 1 : 0)
            }
            .overlay {
                Capsule()
                    .fill(SynthControlFinish.brushedMetal)
                    .padding(5)
            }
            .overlay { content().foregroundStyle(Color(white: 0.08)) }
            .frame(width: width - 8, height: 36)
            .shadow(color: .black.opacity(0.65), radius: 2, x: 1, y: 3)
            .opacity(enabled ? 1 : 0.45)
            .frame(width: width, height: 44)
            .contentShape(Rectangle())
            .animation(InstrumentMotion.control.animation(reduced: reduceMotion), value: active)
    }
}

private struct RotaryKnob: View {
    #if os(macOS)
    static let cellWidth: CGFloat = 58
    #else
    static let cellWidth: CGFloat = 54
    #endif

    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Environment(\.isEnabled) private var enabled
    let title: LocalizedStringKey
    let label: LocalizedStringKey
    @Binding var value: Double
    let defaultValue: Double
    var range: ClosedRange<Double> = 0...100
    var dragDistance: Double = 180
    var step: Double = 1
    var adjustmentStep: Double = 2
    var showsHertz = false
    var choice: LocalizedStringKey?
    var readoutOverride: String?
    @State private var dragStart: Double?

    private var span: Double { range.upperBound - range.lowerBound }

    private var readout: Text {
        if let choice { return Text(choice) }
        if let readoutOverride { return Text(verbatim: readoutOverride) }
        if showsHertz {
            let frequency = value.formatted(.number.precision(.fractionLength(1)))
            return Text(verbatim: frequency + " Hz")
        }
        return Text(verbatim: value.formatted(.percent.scale(1).precision(.fractionLength(0))))
    }

    var body: some View {
        VStack(spacing: 1) {
            Text(title)
                .font(SynthControlFinish.legend)
                .foregroundStyle(SynthControlFinish.ink.opacity(enabled ? 1 : 0.62))
                .lineLimit(1)
                .minimumScaleFactor(0.72)
            knob
                .opacity(enabled ? 1 : 0.40)
            readout
                .lineLimit(1)
                .font(SynthControlFinish.legend.monospacedDigit())
                .foregroundStyle(SynthControlFinish.muted.opacity(enabled ? 1 : 0.68))
                .minimumScaleFactor(0.8)
        }
        .frame(width: Self.cellWidth)
        .onChange(of: enabled) { _, newValue in
            if !newValue { dragStart = nil }
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(Text(label))
        .accessibilityValue(readout)
        .accessibilityAdjustableAction { direction in
            switch direction {
            case .increment: adjust(to: value + adjustmentStep)
            case .decrement: adjust(to: value - adjustmentStep)
            @unknown default: break
            }
        }
        .help(Text("Drag vertically to adjust. Double-click to reset."))
    }

    private var knob: some View {
        ZStack {
            Canvas { context, size in
                let center = CGPoint(x: size.width / 2, y: size.height / 2)
                var ticks = Path()
                for tick in 0...10 {
                    let angle = Double(tick) * 27 - 225
                    let radians = angle * .pi / 180
                    let x = cos(radians), y = sin(radians)
                    ticks.move(to: CGPoint(x: center.x + x * 21, y: center.y + y * 21))
                    ticks.addLine(to: CGPoint(x: center.x + x * 24, y: center.y + y * 24))
                }
                context.stroke(ticks, with: .color(SynthControlFinish.ink.opacity(0.55)), lineWidth: 1)
            }
            Circle()
                .fill(SynthControlFinish.rim)
                .overlay { Circle().strokeBorder(.black, lineWidth: 1.5) }
                .overlay {
                    Circle()
                        .strokeBorder(SynthControlFinish.amber, lineWidth: 1)
                        .opacity(dragStart == nil ? 0 : 0.88)
                        .animation(InstrumentMotion.control.animation(reduced: reduceMotion), value: dragStart != nil)
                }
                .frame(width: 36, height: 36)
                .shadow(color: .black.opacity(0.65), radius: 2, x: 1, y: 3)
            Circle()
                .fill(SynthControlFinish.turnedMetal)
                .frame(width: 23, height: 23)
            Capsule()
                .fill(SynthControlFinish.ink)
                .frame(width: 2, height: 8)
                .offset(y: -12)
                .shadow(color: .black.opacity(0.8), radius: 0.5)
                .rotationEffect(.degrees(-135 + (value - range.lowerBound) / span * 270))
                .animation(InstrumentMotion.control.animation(reduced: reduceMotion || dragStart != nil), value: value)
        }
        .frame(width: 50, height: 50)
        .contentShape(Rectangle())
        .highPriorityGesture(DragGesture(minimumDistance: 3)
            .onChanged { event in
                guard enabled else { return }
                if dragStart == nil { dragStart = value }
                adjust(to: (dragStart ?? value) - event.translation.height * (span / dragDistance))
            }
            .onEnded { _ in dragStart = nil })
        .simultaneousGesture(TapGesture(count: 2).onEnded {
            guard enabled else { return }
            dragStart = nil
            value = defaultValue
        })
    }

    private func adjust(to value: Double) {
        guard enabled else { return }
        let rounded = range.lowerBound + ((value - range.lowerBound) / step).rounded() * step
        self.value = min(range.upperBound, max(range.lowerBound, rounded))
    }
}

private extension BowArticulation {
    var label: LocalizedStringKey {
        switch self {
        case .sustained: "Sustained"
        case .legato: "Legato"
        case .spiccato: "Spiccato"
        case .tremolo: "Tremolo"
        }
    }
}

// First four measures of Debussy's Clair de lune, arranged for a short string demo.
// Source: Mutopia 1778, transcribed by Keith OHara from the 1905 Fromont edition (public domain).
private struct DemoEvent {
    enum Action {
        case play(note: Int, velocity: Int)
        case release(Int)
        case expression(Int)
    }

    let time: Int
    let action: Action
}

private let clairDeLune: [DemoEvent] = {
    // Rubato is written into the attacks. The top voice follows its own bow
    // shape while common chord tones can continue over the harmonic change.
    let score: [(time: Int, notes: [Int], velocity: Int, breath: Bool)] = [
        (295, [65, 68], 62, false), (555, [65, 68, 77, 80], 74, false),
        (1650, [65, 68, 73, 77], 68, false), (2460, [66, 69, 73, 77], 61, false),
        (2715, [66, 69, 72, 75], 65, false), (2970, [66, 69, 73, 77], 69, false),
        (3240, [66, 69, 72, 75], 62, false), (5020, [65, 68, 72, 75], 60, true),
        (5270, [65, 68, 70, 73], 64, false), (5525, [65, 68, 72, 75], 68, false),
        (5790, [65, 68, 70, 73], 70, false), (6335, [65, 68, 70, 77], 75, false),
        (7155, [65, 68, 70, 73], 65, false), (7480, [63, 66, 70, 73], 62, true),
        (7730, [63, 66, 68, 72], 64, false), (8000, [63, 66, 70, 73], 66, false),
        (8305, [63, 66, 68, 72], 57, false),
    ]
    let expression: [(time: Int, value: Int)] = [
        (0, 72), (560, 93), (1300, 105), (2360, 82), (2970, 99),
        (3590, 90), (4910, 60), (5380, 83), (6390, 108), (7080, 86),
        (7420, 69), (7990, 90), (8550, 75), (9640, 39), (10030, 26),
    ]
    var events: [DemoEvent] = []
    var held: Set<Int> = []
    for chord in score {
        let next = Set(chord.notes)
        let released = chord.breath ? held : held.subtracting(next)
        for note in released.sorted() {
            events.append(DemoEvent(time: chord.time + (chord.breath ? -85 : 28), action: .release(note)))
        }
        held.subtract(released)
        for (index, note) in chord.notes.enumerated() where !held.contains(note) {
            let melody = index == chord.notes.count - 1
            events.append(DemoEvent(
                time: chord.time + index * 9,
                action: .play(note: note, velocity: chord.velocity + (melody ? 7 : -7))
            ))
        }
        held = next
    }
    for (index, note) in held.sorted(by: >).enumerated() {
        events.append(DemoEvent(time: 10060 + index * 13, action: .release(note)))
    }
    for (start, end) in zip(expression, expression.dropFirst()) {
        for time in stride(from: start.time, to: end.time, by: 24) {
            let progress = Double(time - start.time) / Double(end.time - start.time)
            let value = start.value + Int((Double(end.value - start.value) * progress).rounded())
            events.append(DemoEvent(time: time, action: .expression(value)))
        }
    }
    events.append(DemoEvent(time: 10030, action: .expression(26)))
    return events.sorted { $0.time < $1.time }
}()

private struct MIDIKey: Hashable {
    let source: MIDIEndpointRef
    let channel: Int
    let note: Int
}

private struct KeyWindow: Hashable {
    let octave: Int
    let wide: Bool
    let generation: Int
}

struct StringsView_Previews: PreviewProvider {
    static var previews: some View {
        #if os(macOS)
        StringsView(playsAudio: false).frame(width: 820)
        #else
        Group {
            StringsView(playsAudio: false)
                .previewDevice("iPhone SE (3rd generation)")
            StringsView(playsAudio: false)
                .previewDevice("iPhone 16 Pro Max")
        }
        #endif
    }
}
