import Foundation
import Synchronization

enum BowArticulation: Int, CaseIterable {
    case sustained, legato, spiccato, tremolo
}

enum InstrumentModel: Int, CaseIterable {
    case original, stradivari, guarneri, amati, guadagnini

    var label: String {
        switch self {
        case .original: "Original"
        case .stradivari: "Stradivari"
        case .guarneri: "Guarneri del Gesù"
        case .amati: "Amati"
        case .guadagnini: "Guadagnini"
        }
    }

    var shortLabel: String {
        self == .guarneri ? "del Gesù" : label
    }
}

/// Declaration order is the host's display order. Raw values are published AU
/// addresses and must remain stable for saved sessions.
enum PerformanceParameter: UInt32, CaseIterable {
    case roomReverb = 0, brightness = 1, bowPosition = 2, legato = 3, spiccato = 4
    case waveguide = 16
    case expression = 5, vibrato = 6, bowBite = 7, legatoTransition = 8, bowPressure = 9
    case body = 10, ensemble = 11, volume = 12, bowTravel = 13, tuning = 14, bowSpeed = 15

    case filterEnabled = 17, filterCutoff = 18, filterResonance = 19, filterSlope12 = 20

    case stringSelection = 21, fingerPosition = 22, harmonics = 23, tremolo = 24, mute = 25

    case lowEqFrequency = 26, lowEqGain = 27, lowEqQ = 28
    case midEqFrequency = 29, midEqGain = 30, midEqQ = 31
    case highEqFrequency = 32, highEqGain = 33, highEqQ = 34, eqEnabled = 35, instrument = 36

    var eqIndex: UInt32? {
        let first = Self.lowEqFrequency.rawValue
        guard (first...Self.highEqQ.rawValue).contains(rawValue) else { return nil }
        return rawValue - first
    }

    var isIndexed: Bool { self == .stringSelection || self == .fingerPosition || self == .instrument }

    var isSwitch: Bool {
        self == .legato || self == .spiccato || self == .waveguide || self == .filterEnabled || self == .filterSlope12 || self == .harmonics || self == .tremolo || self == .mute || self == .eqEnabled
    }

    var usesStandaloneParameterBinding: Bool {
        switch self {
        case .legato, .spiccato, .tremolo, .waveguide: false
        default: true
        }
    }

    var usesHertz: Bool { self == .tuning || self == .filterCutoff || eqIndex.map { $0 % 3 == 0 } == true }
    var usesDecibels: Bool { eqIndex.map { $0 % 3 == 1 } == true }

    var identifier: String {
        switch self {
        case .roomReverb: "roomReverb"
        case .brightness: "brightness"
        case .bowPosition: "bowPosition"
        case .legato: "legato"
        case .spiccato: "spiccato"
        case .waveguide: "waveguide"
        case .expression: "expression"
        case .vibrato: "vibrato"
        case .bowBite: "bowBite"
        case .legatoTransition: "legatoTransition"
        case .bowPressure: "bowPressure"
        case .body: "body"
        case .ensemble: "ensemble"
        case .volume: "volume"
        case .bowTravel: "bowTravel"
        case .tuning: "tuning"
        case .bowSpeed: "bowSpeed"
        case .filterEnabled: "filterEnabled"
        case .filterCutoff: "filterCutoff"
        case .filterResonance: "filterResonance"
        case .filterSlope12: "filterSlope12"
        case .stringSelection: "stringSelection"
        case .fingerPosition: "fingerPosition"
        case .harmonics: "harmonics"
        case .tremolo: "tremolo"
        case .mute: "mute"
        case .eqEnabled: "eqEnabled"
        case .instrument: "instrument"
        case .highEqQ: "highEqQ"
        case .highEqGain: "highEqGain"
        case .highEqFrequency: "highEqFrequency"
        case .midEqQ: "midEqQ"
        case .midEqGain: "midEqGain"
        case .midEqFrequency: "midEqFrequency"
        case .lowEqQ: "lowEqQ"
        case .lowEqGain: "lowEqGain"
        case .lowEqFrequency: "lowEqFrequency"
        }
    }

    var label: String {
        switch self {
        case .roomReverb: "Room reverb"
        case .brightness: "Brightness"
        case .bowPosition: "Bow position"
        case .legato: "Legato"
        case .spiccato: "Spiccato"
        case .waveguide: "Waveguide"
        case .expression: "Expression"
        case .vibrato: "Vibrato"
        case .bowBite: "Bow bite"
        case .legatoTransition: "Legato transition"
        case .bowPressure: "Bow pressure"
        case .body: "Body resonance"
        case .ensemble: "Ensemble width"
        case .volume: "Master volume"
        case .bowTravel: "Bow stroke position"
        case .tuning: "Master tuning"
        case .bowSpeed: "Bow speed"
        case .filterEnabled: "Low-pass filter"
        case .filterSlope12: "12 dB/oct filter slope"
        case .filterCutoff: "Filter cutoff"
        case .filterResonance: "Filter resonance"
        case .stringSelection: "String selection"
        case .fingerPosition: "Finger position"
        case .harmonics: "Harmonics"
        case .tremolo: "Tremolo"
        case .mute: "Sordino"
        case .eqEnabled: "Equalizer"
        case .instrument: "Instrument model"
        case .highEqQ: "High EQ Q"
        case .highEqGain: "High EQ gain"
        case .highEqFrequency: "High EQ frequency"
        case .midEqQ: "Mid EQ Q"
        case .midEqGain: "Mid EQ gain"
        case .midEqFrequency: "Mid EQ frequency"
        case .lowEqQ: "Low EQ Q"
        case .lowEqGain: "Low EQ gain"
        case .lowEqFrequency: "Low EQ frequency"
        }
    }

    var range: ClosedRange<Float> {
        switch self {
        case .stringSelection, .instrument: 0...4
        case .fingerPosition: 0...12
        case .volume: 0...200
        case .lowEqFrequency: 30...350
        case .midEqFrequency: 150...4_000
        case .highEqFrequency: 1_800...16_000
        case .lowEqGain, .midEqGain, .highEqGain: -12...12
        case .lowEqQ, .midEqQ, .highEqQ: 0.35...8
        case .tuning: 430...450
        case .filterCutoff: 60...18_000
        default: isSwitch ? 0...1 : 0...100
        }
    }

    var defaultValue: Float {
        switch self {
        case .expression, .vibrato, .body, .ensemble, .volume: 100
        case .brightness: 45
        case .bowPosition: 75
        case .roomReverb, .legato, .spiccato, .filterEnabled, .filterResonance, .filterSlope12: 0
        case .stringSelection, .fingerPosition, .harmonics, .tremolo, .mute, .instrument: 0
        case .filterCutoff: 8_000
        case .waveguide, .eqEnabled: 1
        case .lowEqFrequency: 145
        case .midEqFrequency: 410
        case .highEqFrequency: 4_800
        case .lowEqGain: 2.5
        case .midEqGain: 3
        case .highEqGain: 0
        case .lowEqQ: 0.75
        case .midEqQ: 0.9
        case .highEqQ: 1
        case .tuning: 440
        default: 50
        }
    }

    var preferencesKey: String {
        switch self {
        case .roomReverb, .brightness, .bowPosition: identifier + "Percent"
        case .legato, .spiccato, .tremolo, .waveguide: identifier
        default: "performance." + identifier
        }
    }

    func clamped(_ value: Float) -> Float {
        guard value.isFinite else { return defaultValue }
        if isSwitch { return value >= 0.5 ? 1 : 0 }
        return min(range.upperBound, max(range.lowerBound, isIndexed ? value.rounded() : value))
    }
}

/// Allocated once per instrument. UI and host writes do not lock the render thread.
final class PerformanceSettings: Sendable {
    private final class Slot: Sendable {
        let value: Atomic<Float>
        init(_ value: Float) { self.value = Atomic(value) }
    }
    private let soundControls = PerformanceParameter.allCases.filter { $0 != .legato && $0 != .spiccato && $0 != .tremolo }
    private let slots = PerformanceParameter.allCases
        .sorted { $0.rawValue < $1.rawValue }
        .map { Slot($0.defaultValue) }

    subscript(parameter: PerformanceParameter) -> Float {
        get { slots[Int(parameter.rawValue)].value.load(ordering: .relaxed) }
        set { slots[Int(parameter.rawValue)].value.store(parameter.clamped(newValue), ordering: .relaxed) }
    }

    // The standalone picker publishes one choice atomically. AU hosts automate the flags independently.
    func apply(to model: StringsModel, bowing: BowArticulation? = nil, excluding activeRamps: UInt64 = 0) {
        let legato = bowing.map { $0 == .legato ? Float(1) : 0 } ?? self[.legato]
        let spiccato = bowing.map { $0 == .spiccato ? Float(1) : 0 } ?? self[.spiccato]
        let tremolo = bowing.map { $0 == .tremolo ? Float(1) : 0 } ?? self[.tremolo]
        model.setPerformance(.tremolo, value: tremolo)
        model.setPerformance(.legato, value: legato)
        model.setPerformance(.spiccato, value: spiccato)
        for parameter in soundControls where activeRamps & (1 << parameter.rawValue) == 0 {
            model.setPerformance(parameter, value: self[parameter])
        }
    }
}
