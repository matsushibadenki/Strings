import Foundation
import Synchronization

enum BowArticulation: Int, CaseIterable {
    case sustained, legato, spiccato
}

/// Declaration order is the host's display order. Raw values are published AU
/// addresses and must remain stable for saved sessions.
enum PerformanceParameter: UInt32, CaseIterable {
    case roomReverb = 0, brightness = 1, bowPosition = 2, legato = 3, spiccato = 4
    case waveguide = 16
    case expression = 5, vibrato = 6, bowBite = 7, legatoTransition = 8, bowPressure = 9
    case body = 10, ensemble = 11, volume = 12, bowTravel = 13, tuning = 14, bowSpeed = 15

    case filterEnabled = 17, filterCutoff = 18, filterResonance = 19, filterSlope12 = 20

    var isSwitch: Bool {
        self == .legato || self == .spiccato || self == .waveguide || self == .filterEnabled || self == .filterSlope12
    }

    var usesHertz: Bool { self == .tuning || self == .filterCutoff }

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
        }
    }

    var range: ClosedRange<Float> {
        switch self {
        case .tuning: 430...450
        case .filterCutoff: 60...18_000
        default: isSwitch ? 0...1 : 0...100
        }
    }

    var defaultValue: Float {
        switch self {
        case .expression, .vibrato, .body, .ensemble, .volume: 100
        case .roomReverb: 30
        case .brightness: 45
        case .bowPosition: 75
        case .legato, .spiccato, .filterEnabled, .filterResonance, .filterSlope12: 0
        case .filterCutoff: 8_000
        case .waveguide: 1
        case .tuning: 440
        default: 50
        }
    }

    var preferencesKey: String {
        switch self {
        case .roomReverb, .brightness, .bowPosition: identifier + "Percent"
        case .legato, .spiccato, .waveguide: identifier
        default: "performance." + identifier
        }
    }

    func clamped(_ value: Float) -> Float {
        guard value.isFinite else { return defaultValue }
        if isSwitch { return value >= 0.5 ? 1 : 0 }
        return min(range.upperBound, max(range.lowerBound, value))
    }
}

/// Allocated once per instrument. UI and host writes do not lock the render thread.
final class PerformanceSettings: Sendable {
    private final class Slot: Sendable {
        let value: Atomic<Float>
        init(_ value: Float) { self.value = Atomic(value) }
    }
    private let soundControls = PerformanceParameter.allCases.filter { $0 != .legato && $0 != .spiccato }
    private let slots = PerformanceParameter.allCases
        .sorted { $0.rawValue < $1.rawValue }
        .map { Slot($0.defaultValue) }

    subscript(parameter: PerformanceParameter) -> Float {
        get { slots[Int(parameter.rawValue)].value.load(ordering: .relaxed) }
        set { slots[Int(parameter.rawValue)].value.store(parameter.clamped(newValue), ordering: .relaxed) }
    }

    // The standalone picker publishes one choice atomically. AU hosts automate both flags independently.
    func apply(to model: StringsModel, bowing: BowArticulation? = nil, excluding activeRamps: UInt32 = 0) {
        let legato = bowing.map { $0 == .legato ? Float(1) : 0 } ?? self[.legato]
        let spiccato = bowing.map { $0 == .spiccato ? Float(1) : 0 } ?? self[.spiccato]
        model.setPerformance(.legato, value: legato)
        model.setPerformance(.spiccato, value: spiccato)
        for parameter in soundControls where activeRamps & (1 << parameter.rawValue) == 0 {
            model.setPerformance(parameter, value: self[parameter])
        }
    }
}
