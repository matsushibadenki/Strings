/// Owns one instance of the strings DSP. Events and rendering run on
/// the same Core Audio callback, after construction on the audio worker.
final class StringsModel {
    private let handle: OpaquePointer

    // Only the render thread accesses this cache. Scheduled AU events update it too.
    private var applied = [Float](repeating: .nan, count: PerformanceParameter.allCases.count)

    init(sampleRate: Double) {
        handle = strings_dsp_create(sampleRate)
    }

    deinit {
        strings_dsp_destroy(handle)
    }

    func noteOn(_ note: Int, velocity: Float, pizzicato: Bool = false) {
        strings_dsp_note_on(handle, UInt32(note), velocity, pizzicato)
    }

    func noteOff(_ note: Int) {
        strings_dsp_note_off(handle, UInt32(note))
    }

    func sustain(_ value: Float) {
        strings_dsp_sustain(handle, value)
    }

    func releaseAll() {
        strings_dsp_all_off(handle)
    }

    func setExpression(_ amount: Float) {
        strings_dsp_set_expression(handle, amount)
    }

    func setPerformance(_ parameter: PerformanceParameter, value: Float) {
        let index = Int(parameter.rawValue)
        guard applied[index] != value else { return }
        applied[index] = value
        let bounds = parameter.range
        let normalized = (value - bounds.lowerBound) / (bounds.upperBound - bounds.lowerBound)
        switch parameter {
        case .roomReverb: strings_dsp_set_reverb(handle, normalized)
        case .brightness: strings_dsp_set_brightness(handle, normalized)
        case .bowPosition: strings_dsp_set_bow_position(handle, normalized)
        case .legato: strings_dsp_set_legato(handle, value >= 0.5)
        case .tremolo: strings_dsp_set_tremolo(handle, value >= 0.5)
        case .spiccato: strings_dsp_set_spiccato(handle, value >= 0.5)
        case .waveguide: strings_dsp_set_waveguide(handle, value >= 0.5)
        case .instrument: strings_dsp_set_instrument(handle, UInt32(parameter.clamped(value)))
        case .mute: strings_dsp_set_mute(handle, value >= 0.5)
        case .harmonics: strings_dsp_set_harmonics(handle, value >= 0.5)
        case .stringSelection: strings_dsp_set_string(handle, UInt32(parameter.clamped(value)))
        case .fingerPosition: strings_dsp_set_position(handle, UInt32(parameter.clamped(value)))
        case .eqEnabled: strings_dsp_set_eq_enabled(handle, value >= 0.5)
        case .filterEnabled: strings_dsp_set_filter_enabled(handle, value >= 0.5)
        case .filterSlope12: strings_dsp_set_filter_slope_12(handle, value >= 0.5)
        case .filterCutoff: strings_dsp_set_filter_cutoff(handle, value)
        case .filterResonance: strings_dsp_set_filter_resonance(handle, normalized)
        case .lowEqFrequency, .lowEqGain, .lowEqQ, .midEqFrequency, .midEqGain, .midEqQ,
             .highEqFrequency, .highEqGain, .highEqQ:
            if let eqIndex = parameter.eqIndex { strings_dsp_set_eq(handle, eqIndex, value) }
        case .volume:
            // 100% remains unity gain. The range above it adds up to 6 dB.
            strings_dsp_set_performance(handle, parameter.rawValue - PerformanceParameter.expression.rawValue, value / 100)
        case .expression, .vibrato, .bowBite, .legatoTransition, .bowPressure,
             .body, .ensemble, .bowTravel, .tuning, .bowSpeed:
            // The Rust performance array begins at Expression.
            strings_dsp_set_performance(handle, parameter.rawValue - PerformanceParameter.expression.rawValue, normalized)
        }
    }

    func automationStart(for parameter: PerformanceParameter) -> Float {
        switch parameter {
        case .filterCutoff: strings_dsp_filter_cutoff(handle)
        case .filterResonance: strings_dsp_filter_resonance(handle) * 100
        default: applied[Int(parameter.rawValue)]
        }
    }

    func automate(_ parameter: PerformanceParameter, value: Float) {
        if let eqIndex = parameter.eqIndex {
            strings_dsp_automate_eq(handle, eqIndex, value)
            applied[Int(parameter.rawValue)] = value
            return
        }
        switch parameter {
        case .filterCutoff: strings_dsp_automate_filter_cutoff(handle, value)
        case .filterResonance: strings_dsp_automate_filter_resonance(handle, value / 100)
        default:
            setPerformance(parameter, value: value)
            return
        }
        applied[Int(parameter.rawValue)] = value
    }

    func render(_ left: UnsafeMutablePointer<Float>, _ right: UnsafeMutablePointer<Float>, frames: UInt32) {
        strings_dsp_render(handle, left, right, frames)
    }
}
