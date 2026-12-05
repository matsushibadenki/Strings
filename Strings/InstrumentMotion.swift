import JavaScriptCore
import SwiftUI

enum InstrumentMotion: String, CaseIterable {
    case touch = "outQuad"
    case release = "outCubic"
    case control = "outQuart"
    case panel = "inOutCubic"

    func animation(reduced: Bool) -> Animation? {
        guard !reduced else { return nil }
        let duration: TimeInterval
        switch self {
        case .touch: duration = 0.085
        case .release: duration = 0.19
        case .control: duration = 0.16
        case .panel: duration = 0.26
        }
        guard let samples = Self.curves[self] else { return .easeOut(duration: duration) }
        return Animation(SampledAnimation(duration: duration, samples: samples))
    }

    // Sample Anime.js once. SwiftUI then interpolates the table without running JavaScript per frame.
    private static let curves: [Self: [Double]] = {
        guard let url = Bundle.main.url(forResource: "anime.umd.min", withExtension: "js"),
              let source = try? String(contentsOf: url, encoding: .utf8),
              let context = JSContext() else { return [:] }
        // JavaScriptCore has no browser clock or timer globals. The tweens are seeked manually.
        context.evaluateScript("""
            globalThis.performance = { now: () => 0 };
            globalThis.setTimeout = () => { throw new Error("Unexpected Anime.js timer"); };
            globalThis.clearTimeout = () => {};
            """)
        context.evaluateScript(source)
        let sample = context.evaluateScript("""
            anime.engine.useDefaultMainLoop = false;
            (ease) => {
                const target = { value: 0 };
                const tween = anime.animate(target, { value: 1, duration: 1024, autoplay: false, ease });
                return Array.from({ length: 65 }, (_, index) => {
                    tween.seek(index * 16);
                    return target.value;
                });
            }
            """)
        return Dictionary(uniqueKeysWithValues: allCases.compactMap { motion in
            guard let values = sample?.call(withArguments: [motion.rawValue])?.toArray() as? [Double],
                  values.count == 65, values.first == 0, values.last == 1,
                  values.allSatisfy({ $0.isFinite && (0...1).contains($0) }) else { return nil }
            return (motion, values)
        })
    }()

    static func prepare() { _ = curves }
}

private struct SampledAnimation: CustomAnimation {
    let duration: TimeInterval
    let samples: [Double]

    func animate<V: VectorArithmetic>(value: V, time: TimeInterval, context: inout AnimationContext<V>) -> V? {
        guard time < duration else { return nil }
        let position = max(0, time) / duration * Double(samples.count - 1)
        let index = min(Int(position), samples.count - 2)
        let fraction = position - Double(index)
        var result = value
        result.scale(by: samples[index] + fraction * (samples[index + 1] - samples[index]))
        return result
    }
}

struct InstrumentButtonStyle: ButtonStyle {
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .scaleEffect(!reduceMotion && configuration.isPressed ? 0.91 : 1)
            .opacity(configuration.isPressed ? 0.69 : 1)
            .animation(InstrumentMotion.touch.animation(reduced: reduceMotion), value: configuration.isPressed)
    }
}
