// file:///Users/Shared/Program/Xcode/Strings/NativeEngine/src/lib.rs
// lib.rs
// Strings 物理モデリング・ハイブリッド音源のボイス管理、演奏パラメータ制御、ミキシング処理

//! A sample-free string section with independent tuning and vibrato per desk.
use std::f32::consts::TAU;

mod body;
mod ffi;
mod filter;
mod room;
#[cfg(test)]
mod tests;
mod waveguide;
use body::BodyResonance;
pub use ffi::*;
use filter::{LowPass, ParametricEq};
use room::Room;
use waveguide::{StringPosition, Waveguide};

const VOICES: usize = 32;
const PARTIALS: usize = 12;
const BOW_POSITIONS: usize = 33;
const DETUNE: [f32; 3] = [0.9968, 1.0, 1.0036];
const PAN: [[f32; 2]; 3] = [[0.82, 0.29], [0.60, 0.60], [0.29, 0.82]];
const VIBRATO_HZ: [f32; 3] = [4.7, 5.3, 5.9];
const VIBRATO_DEPTH: [f32; 3] = [0.0027, 0.0038, 0.0031];
const BOW_ENTRY_SECONDS: [f32; 3] = [0.004, 0.0, 0.009];

// Normalized controls in AU address order from Expression through Bow Speed (5–15).
const MASTER_VOLUME_INDEX: u32 = 7;
// A held key or pedal can sustain only one bow stroke.
const BOW_STROKE_SECONDS: f32 = 5.5;
const MAX_RELEASE_SECONDS: f32 = 0.22;
const OUTPUT_REFERENCE_GAIN: f32 = 4.0;
const PERFORMANCE_DEFAULTS: [f32; 11] = [1.0, 1.0, 0.5, 0.5, 0.5, 1.0, 1.0, 1.0, 0.5, 0.5, 0.5];

struct BowPerformance {
    vibrato: f32,
    bite: f32,
    pressure: f32,
    spread: f32,
    travel: f32,
    tuning_ratio: f32,
    speed: f32,
}

#[derive(Clone, Copy, PartialEq)]
enum Gate {
    Held,
    Pedal,
    Released,
}

#[derive(Clone, Copy, PartialEq)]
enum Articulation {
    Bowed,
    Pizzicato,
    Spiccato,
}

#[derive(Clone, Copy)]
struct Voice {
    note: u32,
    string_position: StringPosition,
    gate: Gate,
    articulation: Articulation,
    tremolo: bool,
    tremolo_phase: f32,
    level: f32,
    peak: f32,
    frequency: f32,
    target_frequency: f32,
    glide_step: f32,
    glide_frames: u32,
    phase: [f32; 3],
    vibrato: [f32; 3],
    variation: f32,
    excitation: [f32; PARTIALS],
    weights: [f32; PARTIALS],
    partials: usize,
    last_partial_gain: f32,
    attack: f32,
    natural_decay: f32,
    contact_time: f32,
    bow_contact: f32,
    impact: f32,
    age: f32,
    release_age: f32,
    friction_low: f32,
    friction_high: f32,
}

impl Voice {
    const SILENT: Self = Self {
        note: 0,
        string_position: StringPosition::DEFAULT,
        gate: Gate::Released,
        articulation: Articulation::Bowed,
        tremolo: false,
        tremolo_phase: 0.0,
        level: 0.0,
        peak: 0.0,
        frequency: 0.0,
        target_frequency: 0.0,
        glide_step: 0.0,
        glide_frames: 0,
        phase: [0.0; 3],
        vibrato: [0.0; 3],
        variation: 0.0,
        excitation: [0.0; PARTIALS],
        weights: [0.0; PARTIALS],
        partials: 0,
        last_partial_gain: 0.0,
        attack: 0.0,
        natural_decay: 0.0,
        contact_time: 0.0,
        bow_contact: 0.0,
        impact: 0.0,
        age: 0.0,
        release_age: 0.0,
        friction_low: 0.0,
        friction_high: 0.0,
    };

    fn new(
        note: u32,
        velocity: f32,
        articulation: Articulation,
        rate: f32,
        variation: f32,
    ) -> Self {
        let frequency = note_frequency(note);
        let (peak, attack, natural_decay, contact_time) = match articulation {
            Articulation::Bowed => (
                0.145,
                (0.085 - 0.061 * velocity) * (1.0 + 0.14 * variation),
                0.0,
                0.0,
            ),
            Articulation::Pizzicato => (0.19, 0.003, 0.38 - 0.20 * note as f32 / 127.0, 0.009),
            Articulation::Spiccato => (
                0.10 + 0.095 * velocity,
                0.0055 - 0.0032 * velocity,
                0.012 + 0.014 * velocity,
                (0.015 + 0.026 * velocity) * (1.0 + 0.055 * variation),
            ),
        };
        let mut voice = Self {
            note,
            articulation,
            gate: Gate::Held,
            peak: (0.19 + 0.81 * velocity.sqrt()) * peak,
            frequency,
            target_frequency: frequency,
            phase: [0.0, 0.21, 0.47],
            vibrato: [
                0.16 + 0.13 * variation,
                0.39 - 0.17 * variation,
                0.75 + 0.18 * variation,
            ],
            variation,
            attack: smoothing(rate, attack),
            natural_decay: if natural_decay > 0.0 {
                smoothing(rate, natural_decay)
            } else {
                0.0
            },
            contact_time,
            bow_contact: if articulation == Articulation::Spiccato {
                0.0
            } else {
                1.0
            },
            impact: 0.28 + 0.82 * velocity,
            ..Self::SILENT
        };
        for (index, excitation) in voice.excitation.iter_mut().enumerate() {
            let harmonic = (index + 1) as f32;
            *excitation = if articulation == Articulation::Pizzicato {
                let position = 0.17 + 0.023 * variation;
                (harmonic * position * std::f32::consts::PI).sin() / harmonic.powf(1.15)
            } else {
                let phase = if index % 2 == 0 { 1.0 } else { -1.0 };
                phase * (0.83 + 0.17 * velocity).powf(harmonic - 1.0) / harmonic.powf(0.84)
            };
        }
        voice.update_harmonics(rate);
        voice
    }

    fn update_harmonics(&mut self, rate: f32) {
        self.partials = partial_count(self.frequency, rate);
        for index in 0..self.partials {
            let hz = self.frequency * (index + 1) as f32;
            let bridge_gain = if self.articulation == Articulation::Bowed {
                // Leave more of the bridge-hill coloration to the radiating body.
                0.10
            } else {
                0.32
            };
            let bridge = 1.0 + bridge_gain / (1.0 + ((hz - 2550.0) / 900.0).powi(2));
            self.weights[index] = self.excitation[index] * bridge;
        }
        // Fade the final partial before it crosses the cutoff during a glide.
        let highest = self.frequency * self.partials as f32 / rate;
        let fade = ((0.46 - highest) / 0.03).clamp(0.0, 1.0);
        self.last_partial_gain = fade * fade * (3.0 - 2.0 * fade);
    }

    fn retune(&mut self, note: u32, rate: f32, transition: f32, position: StringPosition) {
        self.note = note;
        self.string_position = position;
        self.target_frequency = note_frequency(note);
        self.glide_frames = (rate * (0.004 + 0.048 * transition * transition)).round() as u32;
        self.glide_step = (self.target_frequency - self.frequency) / self.glide_frames as f32;
    }

    fn advance_glide(&mut self) -> bool {
        if self.glide_frames == 0 {
            return false;
        }
        self.glide_frames -= 1;
        self.frequency = if self.glide_frames == 0 {
            self.target_frequency
        } else {
            self.frequency + self.glide_step
        };
        true
    }

    fn tremolo_stroke(&mut self, speed: f32, inverse_rate: f32) -> f32 {
        let stroke = (TAU * self.tremolo_phase).sin();
        let rate = (4.0 + 4.0 * speed) * (1.0 + 0.04 * self.variation + 0.035 * stroke);
        self.tremolo_phase += rate * inverse_rate;
        self.tremolo_phase -= self.tremolo_phase.trunc();
        stroke
    }

    fn sample_waveguide(
        &mut self,
        guide: &mut Waveguide,
        rate: f32,
        fast_release: f32,
        brightness: f32,
        speed: f32,
        contact: f32,
        noise: f32,
        bridge_return: [f32; 3],
        performance: &BowPerformance,
    ) -> [f32; 2] {
        let inverse_rate = rate.recip();
        // Retune the delay taps in the existing waveguide. The reflected
        // waves and bow junction keep their state throughout the glide.
        self.advance_glide();
        self.age += inverse_rate;
        if self.gate == Gate::Released {
            // Lift the hair faster than the freely ringing string decays so the
            // string and body ring out naturally after the bow leaves.
            let loss = 1.0 - fast_release;
            self.bow_contact *= 1.0 - 3.2 * loss;
            let pitch = self.frequency / (330.0 + self.frequency);
            self.level *= 1.0 - loss * (0.42 + 0.58 * pitch);
        } else {
            self.level += (self.peak - self.level) * self.attack;
        }
        let vibrato_main = (self.vibrato[1] * TAU).sin();
        let vibrato_wander = (self.vibrato[0] * TAU).sin();
        self.vibrato[1] +=
            (VIBRATO_HZ[1] + 0.22 * self.variation + 0.35 * vibrato_wander) * inverse_rate;
        self.vibrato[1] -= self.vibrato[1].trunc();
        self.vibrato[0] += (0.83 + 0.19 * self.variation) * inverse_rate;
        self.vibrato[0] -= self.vibrato[0].trunc();
        let vibrato = vibrato_main + 0.14 * vibrato_wander;
        let vibrato_entry = ((self.age - 0.065) * 3.3).clamp(0.0, 1.0);
        let vibrato_motion = vibrato * vibrato_entry * performance.vibrato;
        let modulation = 1.0 + vibrato_motion * VIBRATO_DEPTH[1];
        let frequency = self.frequency * performance.tuning_ratio * modulation;

        // Initial bow bite at onset followed by continuous frog-to-tip stroke breathing
        // and subtle bow-turnaround dips on sustained notes.
        let onset = (-self.age * 43.0).exp();
        let bite_window = (1.0 - self.age / 0.065).max(0.0);
        let bite = 0.5 + (performance.bite - 0.5) * bite_window * bite_window;
        let bow_bite = 1.0 + (0.28 + 0.35 * bite) * onset * self.impact;
        let (stroke_velocity, stroke_pressure, stroke_color) = if self.tremolo {
            let stroke = self.tremolo_stroke(speed, inverse_rate);
            let travel = stroke.abs();
            // Keep the waves circulating through each change of direction.
            // Hair load and brightness ease off as bow speed crosses zero.
            (
                stroke * (1.5 - 0.5 * travel),
                0.70 + 0.30 * travel,
                0.07 * travel - 0.045,
            )
        } else {
            let stroke_hz = (0.38 + 0.24 * speed) * (1.0 + 0.08 * self.variation);
            let stroke_angle = self.age * stroke_hz * TAU;
            let stroke_wave = stroke_angle.cos();
            let turnaround = stroke_angle.sin().abs();
            let stroke_blend = ((self.age - 0.15) * 4.0).clamp(0.0, 1.0);
            (
                1.0 - stroke_blend * 0.26 * (1.0 - turnaround.powf(0.35)),
                1.0 + stroke_blend * 0.08 * stroke_wave,
                0.025 * stroke_blend * stroke_wave,
            )
        };

        // The hair settles against the string as the stroke gathers speed.
        let entry = (self.age * 75.0).min(1.0);
        let entry_curve = entry * entry * (3.0 - 2.0 * entry);
        let acceleration = 1.0 + entry_curve * (1.0 + bite) * 3.0;
        let bow_velocity = (0.72 * speed)
            * (1.0 - acceleration.recip())
            * (0.85 + 0.30 * self.impact)
            * (1.08 - 0.16 * performance.travel)
            * stroke_velocity
            * (1.0 + 0.025 * vibrato_motion)
            * self.bow_contact.sqrt();
        let pressure = (performance.pressure * (1.16 - 0.32 * performance.travel) * bow_bite)
            .min(1.15)
            * stroke_pressure
            * (0.82 + 0.18 * entry_curve)
            * (1.0 + 0.03 * vibrato_motion)
            * self.bow_contact;
        let dynamic_brightness =
            (brightness + 0.07 * onset * self.impact + 0.035 * vibrato_motion + stroke_color
                - 0.08 * (1.0 - self.bow_contact))
                .clamp(0.0, 1.0);
        let weights = BodyResonance::weights(self.frequency * performance.tuning_ratio);
        let reflected = weights[0] * bridge_return[0]
            + weights[1] * bridge_return[1]
            + weights[2] * bridge_return[2];
        let contact = guide.contact(self.string_position, contact, inverse_rate);
        let signal = guide.sample(
            rate / frequency,
            contact,
            bow_velocity,
            pressure,
            dynamic_brightness,
            inverse_rate,
            noise,
            reflected,
            self.string_position,
        );
        let upper_weight =
            1.0 + 0.18 * ((self.frequency - 330.0) / (self.frequency + 330.0)).max(0.0);
        // Short alternating strokes transfer less energy than a sustained
        // stroke. Match their nominal level while leaving each turn audible.
        let stroke_gain = if self.tremolo { 2.65 } else { 1.0 };
        let out = signal * self.level * (1.34 + 0.03 * vibrato_motion) * upper_weight * stroke_gain;
        // Keep each register in a stable stereo position while the note glides.
        let pitch_position = (self.frequency - 330.0) / (self.frequency + 330.0);
        let pan = pitch_position * 0.28 * performance.spread;
        [out * (1.0 - pan), out * (1.0 + pan)]
    }

    fn sample_spiccato_waveguide(
        &mut self,
        guide: &mut Waveguide,
        rate: f32,
        fast_release: f32,
        brightness: f32,
        speed: f32,
        contact: f32,
        noise: f32,
        bridge_return: [f32; 3],
        performance: &BowPerformance,
    ) -> [f32; 2] {
        let inverse_rate = rate.recip();
        self.age += inverse_rate;
        let phase = (self.age / self.contact_time).min(1.0);
        let rebound = 1.0 - phase;
        // The hair compresses briefly, then unloads as the bow rebounds.
        // Peak compression comes early in the contact, before it lifts off.
        if self.gate == Gate::Released {
            self.level *= fast_release;
        } else if phase < 1.0 {
            self.level += (self.peak - self.level) * self.attack;
        } else {
            self.level *= 1.0 - self.natural_decay;
            if self.level <= 0.000015 {
                self.gate = Gate::Released;
            }
        }
        if self.gate == Gate::Released {
            self.bow_contact *= 1.0 - 4.0 * (1.0 - fast_release);
        } else {
            self.bow_contact = 9.48 * phase * rebound.powi(3);
        }
        let pressure = self.bow_contact
            * self.impact
            * (0.55 + 0.85 * performance.pressure)
            * (0.92 + 0.24 * performance.bite)
            * (1.14 - 0.28 * performance.travel);
        let velocity = (0.26 + 0.45 * speed) * (0.65 + 0.45 * self.impact);
        let frequency = self.frequency * performance.tuning_ratio;
        let weights = BodyResonance::weights(frequency);
        let reflected = weights[0] * bridge_return[0]
            + weights[1] * bridge_return[1]
            + weights[2] * bridge_return[2];
        let contact = guide.contact(self.string_position, contact, inverse_rate);
        let signal = guide.sample(
            rate / frequency,
            contact,
            velocity,
            pressure,
            brightness,
            inverse_rate,
            noise,
            reflected,
            self.string_position,
        );
        let pan = (self.frequency - 330.0) / (self.frequency + 330.0) * 0.28 * performance.spread;
        // The brief friction pulse needs a higher radiation gain than a
        // sustained stroke to match the instrument's other articulations.
        let out = signal * self.level * 14.0;
        [out * (1.0 - pan), out * (1.0 + pan)]
    }

    fn sample_plucked_waveguide(
        &mut self,
        guide: &mut Waveguide,
        rate: f32,
        fast_release: f32,
        brightness: f32,
        bridge_return: [f32; 3],
        performance: &BowPerformance,
    ) -> [f32; 2] {
        let frequency = self.frequency * performance.tuning_ratio;
        let period = rate / frequency;
        let position = guide.contact(
            self.string_position,
            0.17 + 0.023 * self.variation,
            rate.recip(),
        );
        if self.age == 0.0 {
            guide.pluck(period, position);
            self.level = self.peak;
        }
        self.age += rate.recip();
        self.level *= if self.gate == Gate::Released {
            fast_release
        } else {
            1.0 - self.natural_decay
        };
        if self.level <= 0.000015 {
            self.gate = Gate::Released;
        }

        let weights = BodyResonance::weights(frequency);
        let reflected = weights[0] * bridge_return[0]
            + weights[1] * bridge_return[1]
            + weights[2] * bridge_return[2];
        let signal = guide.sample(
            period,
            position,
            0.0,
            0.0,
            brightness,
            rate.recip(),
            0.0,
            reflected,
            self.string_position,
        );
        let pan = (self.frequency - 330.0) / (self.frequency + 330.0) * 0.28 * performance.spread;
        // Match the output level of the triangular displacement to the legacy
        // pizzicato, whose additive partials sum to a larger initial amplitude.
        let out = 3.1 * signal * self.level;
        [out * (1.0 - pan), out * (1.0 + pan)]
    }

    fn active(&self) -> bool {
        self.gate == Gate::Held || self.gate == Gate::Pedal || self.level > 0.000015
    }

    fn sample(
        &mut self,
        inverse_rate: f32,
        brightness: f32,
        fast_release: f32,
        noise: f32,
        bow: &[f32; PARTIALS],
        performance: &BowPerformance,
    ) -> [f32; 2] {
        self.age += inverse_rate;
        let pizzicato = self.articulation == Articulation::Pizzicato;
        let spiccato = self.articulation == Articulation::Spiccato;
        if self.advance_glide() {
            self.update_harmonics(inverse_rate.recip());
        }
        if self.gate == Gate::Released {
            self.level *= fast_release;
        } else if self.articulation != Articulation::Bowed {
            if self.age < self.contact_time {
                let progress = self.age / self.contact_time;
                let pressure = if spiccato {
                    1.0 - 0.73 * progress * progress
                } else {
                    1.0
                };
                self.level += (self.peak * pressure - self.level) * self.attack;
            } else {
                self.level *= 1.0 - self.natural_decay;
                if self.level <= 0.000015 {
                    self.gate = Gate::Released;
                }
            }
        } else {
            self.level += (self.peak - self.level) * self.attack;
        }

        let onset = (1.0 - self.age * 22.0).max(0.0);
        let stroke = if self.tremolo {
            self.tremolo_stroke(performance.speed, inverse_rate).abs()
        } else {
            1.0
        };
        let tilt = if pizzicato {
            0.65 + 0.30 * brightness + 0.10 * (1.0 - self.age * 6.0).max(0.0)
        } else if spiccato {
            let contact = (1.0 - self.age / self.contact_time).max(0.0);
            0.66 + 0.23 * brightness + 0.08 * self.impact * contact
        } else {
            // Bow speed and load shift the brightness as the stroke settles,
            // independently of the amplitude envelope.
            let settling = (self.age * 7.0).min(1.0);
            let stroke_rate = 0.75 + 0.34 * self.variation.abs();
            let stroke_color = (TAU * stroke_rate * self.age).sin() * 0.019 * settling;
            0.69 + 0.24 * brightness - 0.075 * (1.0 - settling) + stroke_color
        };
        let vibrato_entry = ((self.age - 0.065) * 3.3).clamp(0.0, 1.0);
        let tilt = if pizzicato {
            tilt
        } else {
            (tilt
                + 0.14 * (performance.pressure - 0.5)
                + 0.06 * (0.5 - performance.travel)
                + 0.12 * (performance.bite - 0.5) * onset
                - 0.12 * (1.0 - stroke))
                .clamp(0.35, 1.0)
        };
        let mut amplitudes = [0.0; PARTIALS];
        let mut falloff = 1.0;
        for index in 0..self.partials {
            let contact = if pizzicato { 1.0 } else { bow[index] };
            amplitudes[index] = self.weights[index] * contact * falloff;
            falloff *= tilt;
        }
        if self.partials > 0 {
            amplitudes[self.partials - 1] *= self.last_partial_gain;
        }
        let mut out = [0.0; 2];
        let desks = if pizzicato { 1..2 } else { 0..3 };
        for desk in desks {
            let vibrato = if pizzicato || spiccato {
                0.0
            } else {
                (self.vibrato[desk] * TAU).sin()
            };
            let modulation = vibrato * vibrato_entry * VIBRATO_DEPTH[desk] * performance.vibrato;
            let (sine, cosine) = (self.phase[desk] * TAU).sin_cos();
            let (mut partial_sine, mut partial_cosine) = (sine, cosine);
            let mut signal = 0.0;
            for amplitude in &amplitudes[..self.partials] {
                signal += partial_sine * amplitude;
                (partial_sine, partial_cosine) = (
                    partial_sine * cosine + partial_cosine * sine,
                    partial_cosine * cosine - partial_sine * sine,
                );
            }
            let detune = 1.0 + (DETUNE[desk] - 1.0) * performance.spread;
            self.phase[desk] += self.frequency
                * performance.tuning_ratio
                * detune
                * (1.0 + modulation)
                * inverse_rate;
            self.phase[desk] -= self.phase[desk].trunc();
            if spiccato {
                let delay = 0.35 * BOW_ENTRY_SECONDS[desk];
                signal *= ((self.age - delay) * 350.0).clamp(0.0, 1.0);
            } else if !pizzicato {
                self.vibrato[desk] += (VIBRATO_HZ[desk] + 0.32 * self.variation) * inverse_rate;
                self.vibrato[desk] -= self.vibrato[desk].trunc();
                let delay = BOW_ENTRY_SECONDS[desk] * (1.0 + 0.32 * self.variation);
                let entry = ((self.age - delay) * 70.0).clamp(0.0, 1.0);
                signal *= entry * (1.0 + 0.041 * vibrato * vibrato_entry);
            }
            let [left, right] = PAN[desk];
            let center = (left + right) * 0.5;
            out[0] += signal * (center + (left - center) * performance.spread);
            out[1] += signal * (center + (right - center) * performance.spread);
        }
        // The broadband scrape is strongest before the bow has settled.
        self.friction_low += (noise - self.friction_low) * (4400.0 * inverse_rate);
        self.friction_high += (noise - self.friction_high) * (25_000.0 * inverse_rate);
        let friction = self.friction_high - self.friction_low;
        let air = if pizzicato {
            friction * 0.34 * (1.0 - 70.0 * self.age).max(0.0)
        } else if spiccato {
            let impact = (1.0 - self.age * 85.0).max(0.0);
            friction * self.impact * impact
        } else {
            friction * 0.55 * onset * onset
        };
        let air = if pizzicato {
            air
        } else {
            air * 0.60 * (0.75 + 0.50 * performance.pressure) * (1.20 - 0.40 * performance.travel)
        };
        let scale = self.level * (0.50 + 0.50 * stroke) * if pizzicato { 1.44 } else { 0.64 };
        // Bite accents the pitched attack. It does not turn up the scrape.
        let pitched_attack = if pizzicato {
            1.0
        } else {
            1.0 + 0.36 * (performance.bite - 0.5) * onset
        };
        [
            (out[0] * pitched_attack + air) * scale,
            (out[1] * pitched_attack + air) * scale,
        ]
    }
}

fn note_frequency(note: u32) -> f32 {
    440.0 * 2.0_f32.powf((note as f32 - 69.0) / 12.0)
}

fn partial_count(frequency: f32, rate: f32) -> usize {
    ((rate * 0.46 / frequency) as usize).min(PARTIALS)
}

fn bow_response(position: f32) -> [f32; PARTIALS] {
    // Distance from the bridge, as a fraction of the vibrating length.
    let contact = 0.30 - 0.265 * position;
    std::array::from_fn(|index| {
        let angle = (index + 1) as f32 * std::f32::consts::PI * contact;
        0.35 + 0.65 * angle.sin() / angle
    })
}

fn smoothing(rate: f32, seconds: f32) -> f32 {
    1.0 - (-1.0 / (rate * seconds)).exp()
}

pub struct StringsDSP {
    voices: [Voice; VOICES],
    waveguides: [Waveguide; VOICES],
    waveguide_enabled: bool,
    harmonics: bool,
    mute_enabled: bool,
    mute_mix: f32,
    selected_string: u8,
    preferred_position: u8,
    rate: f32,
    sustain: bool,
    legato: bool,
    spiccato: bool,
    tremolo: bool,
    legato_voice: Option<usize>,
    legato_keys: [u8; 128],
    legato_count: usize,
    bow_position: f32,
    bow_target: f32,
    bow_table: [[f32; PARTIALS]; BOW_POSITIONS],
    brightness: f32,
    brightness_target: f32,
    reverb: f32,
    reverb_target: f32,
    expression: f32,
    expression_target: f32,
    control_smoothing: f32,
    fast_release: f32,
    room: Room,
    body: BodyResonance,
    low_pass: LowPass,
    equalizer: ParametricEq,
    ensemble_buffer: [Vec<f32>; 2],
    ensemble_cursor: usize,
    quiet_body: [f32; 2],
    ensemble_phase: f32,
    performance: [f32; PERFORMANCE_DEFAULTS.len()],
    performance_targets: [f32; PERFORMANCE_DEFAULTS.len()],
    strike: u32,
    noise: u32,
}

impl StringsDSP {
    fn new(rate: f64) -> Self {
        let rate = if rate.is_finite() {
            rate.clamp(44_100.0, 96_000.0) as f32
        } else {
            44_100.0
        };
        Self {
            voices: [Voice::SILENT; VOICES],
            waveguides: {
                let minimum_pitch = note_frequency(0) * 430.0 / 440.0 * 0.995;
                let length = ((rate / minimum_pitch).ceil() as usize + 2).next_power_of_two();
                std::array::from_fn(|_| Waveguide::new(length))
            },
            waveguide_enabled: true,
            harmonics: false,
            mute_enabled: false,
            mute_mix: 0.0,
            selected_string: 0,
            preferred_position: 0,
            rate,
            sustain: false,
            legato: false,
            spiccato: false,
            tremolo: false,
            legato_voice: None,
            legato_keys: [0; 128],
            legato_count: 0,
            bow_position: 0.75,
            bow_target: 0.75,
            bow_table: std::array::from_fn(|index| {
                bow_response(index as f32 / (BOW_POSITIONS - 1) as f32)
            }),

            brightness: 0.45,
            brightness_target: 0.45,
            reverb: 0.0,
            reverb_target: 0.0,
            expression: 1.0,
            expression_target: 1.0,
            control_smoothing: smoothing(rate, 0.018),
            fast_release: 1.0 - smoothing(rate, 0.009),
            room: Room::new(rate),
            body: BodyResonance::new(rate),
            low_pass: LowPass::new(rate),
            equalizer: ParametricEq::new(rate),
            ensemble_buffer: [
                vec![0.0; (rate * 0.032).ceil() as usize + 4],
                vec![0.0; (rate * 0.032).ceil() as usize + 4],
            ],
            ensemble_cursor: 0,
            quiet_body: [0.0; 2],
            ensemble_phase: 0.0,
            performance: PERFORMANCE_DEFAULTS,
            performance_targets: PERFORMANCE_DEFAULTS,
            strike: 0,
            noise: 0x792a_641b,
        }
    }

    fn note_on(&mut self, note: u32, velocity: f32, pizzicato: bool) {
        if note > 127 || !velocity.is_finite() || velocity <= 0.0 {
            return;
        }
        let articulation = if pizzicato {
            Articulation::Pizzicato
        } else if self.spiccato {
            Articulation::Spiccato
        } else {
            Articulation::Bowed
        };
        let tremolo = self.tremolo && articulation == Articulation::Bowed;
        let is_legato = self.legato && articulation == Articulation::Bowed && !tremolo;
        if is_legato {
            self.remove_legato_key(note);
            self.legato_keys[self.legato_count] = note as u8;
            self.legato_count += 1;
            if let Some(slot) = self.legato_voice {
                let position =
                    self.fingering(note, self.voices[slot].string_position.octave_harmonic);
                self.voices[slot].retune(note, self.rate, self.performance_targets[3], position);
                return;
            }
        }
        let available = self.voices.iter().position(|voice| !voice.active());
        for (index, voice) in self.voices.iter_mut().enumerate() {
            if self.legato_voice != Some(index)
                && voice.active()
                && voice.note == note
                && (voice.articulation == Articulation::Bowed || voice.articulation != articulation)
            {
                voice.gate = Gate::Released;
            }
        }
        let slot = available.unwrap_or_else(|| {
            self.voices
                .iter()
                .enumerate()
                .filter(|(index, _)| self.legato_voice != Some(*index))
                .min_by(|(_, a), (_, b)| {
                    let priority = |voice: &Voice| {
                        voice.level
                            + if voice.articulation == Articulation::Bowed
                                && voice.gate == Gate::Held
                            {
                                1.0
                            } else {
                                0.0
                            }
                    };
                    priority(a).total_cmp(&priority(b))
                })
                .unwrap()
                .0
        });
        if is_legato {
            self.legato_voice = Some(slot);
        }
        self.strike = self.strike.wrapping_add(1);
        let seed = self.strike.wrapping_mul(0x9e37_79b9) ^ note.wrapping_mul(0x85eb_ca6b);
        let variation = ((seed >> 16) as f32 / 32767.5) - 1.0;
        self.voices[slot] = Voice::new(note, velocity.min(1.0), articulation, self.rate, variation);
        self.voices[slot].tremolo = tremolo;
        self.voices[slot].string_position = self.fingering(
            note,
            self.waveguide_enabled && self.harmonics && articulation == Articulation::Bowed,
        );
        if self.waveguide_enabled && articulation == Articulation::Bowed {
            // The bow contact and string determine the audible rise. Keep
            // only a short fade to suppress a click when a voice is assigned.
            self.voices[slot].attack = smoothing(self.rate, 0.003);
        }
        self.waveguides[slot].start(self.waveguide_enabled);
    }

    fn fingering(&self, note: u32, harmonic: bool) -> StringPosition {
        let harmonic = harmonic && note >= 21;
        let string_note = if harmonic { note - 12 } else { note };
        let mut position =
            StringPosition::select(string_note, self.selected_string, self.preferred_position);
        position.octave_harmonic = harmonic;
        position
    }

    fn remove_legato_key(&mut self, note: u32) {
        let keys = &mut self.legato_keys[..self.legato_count];
        if let Some(index) = keys.iter().position(|key| u32::from(*key) == note) {
            keys.copy_within(index + 1.., index);
            self.legato_count -= 1;
        }
    }

    fn set_legato(&mut self, enabled: bool) {
        if self.legato != enabled {
            self.legato = enabled;
            self.legato_voice = None;
            self.legato_count = 0;
        }
    }

    fn set_spiccato(&mut self, enabled: bool) {
        if self.spiccato != enabled {
            self.spiccato = enabled;
            self.legato_voice = None;
            self.legato_count = 0;
        }
    }

    fn set_tremolo(&mut self, enabled: bool) {
        if self.tremolo != enabled {
            self.tremolo = enabled;
            self.legato_voice = None;
            self.legato_count = 0;
        }
    }

    fn note_off(&mut self, note: u32) {
        self.remove_legato_key(note);
        if let Some(slot) = self.legato_voice {
            if self.voices[slot].note == note {
                if let Some(previous) = self.legato_keys[..self.legato_count].last() {
                    let note = u32::from(*previous);
                    let position =
                        self.fingering(note, self.voices[slot].string_position.octave_harmonic);
                    self.voices[slot].retune(
                        note,
                        self.rate,
                        self.performance_targets[3],
                        position,
                    );
                } else {
                    self.legato_voice = None;
                }
            }
        }
        for voice in &mut self.voices {
            if voice.note == note && voice.gate == Gate::Held {
                voice.gate = if self.sustain {
                    Gate::Pedal
                } else {
                    Gate::Released
                };
            }
        }
    }

    fn sustain(&mut self, amount: f32) {
        self.sustain = amount >= 0.5;
        if !self.sustain {
            for voice in &mut self.voices {
                if voice.gate == Gate::Pedal {
                    voice.gate = Gate::Released;
                }
            }
        }
    }

    fn all_off(&mut self) {
        self.sustain = false;
        self.legato_voice = None;
        self.legato_count = 0;
        self.expression_target = 1.0;
        self.voices.fill(Voice::SILENT);
        self.room.clear();
        self.body.clear();
        self.low_pass.clear();
        self.equalizer.clear();
        for buf in &mut self.ensemble_buffer {
            buf.fill(0.0);
        }
        self.ensemble_cursor = 0;
        self.quiet_body = [0.0; 2];
    }

    fn render_frame(&mut self) -> [f32; 2] {
        self.brightness += (self.brightness_target - self.brightness) * self.control_smoothing;
        self.reverb += (self.reverb_target - self.reverb) * self.control_smoothing;
        self.expression += (self.expression_target - self.expression) * self.control_smoothing;

        self.bow_position += (self.bow_target - self.bow_position) * self.control_smoothing;
        let lookup = self.bow_position * (BOW_POSITIONS - 1) as f32;
        let index = (lookup as usize).min(BOW_POSITIONS - 2);
        let fraction = lookup - index as f32;
        let bow = std::array::from_fn(|partial| {
            let a = self.bow_table[index][partial];
            a + (self.bow_table[index + 1][partial] - a) * fraction
        });

        for (value, target) in self.performance.iter_mut().zip(self.performance_targets) {
            *value += (target - *value) * self.control_smoothing;
        }
        let [expression, vibrato, bite, _, pressure, body_mix, spread, volume, travel, tuning, speed] =
            self.performance;
        let performance = BowPerformance {
            vibrato,
            bite,
            pressure,
            spread,
            travel,
            tuning_ratio: (430.0 + 20.0 * tuning) / 440.0,
            speed,
        };

        let mut additive_mix = [0.0; 2];
        let mut waveguide_mix = [0.0; 2];
        let mut body_inputs = [[0.0; 2]; 3];
        let mut bridge_forces = [0.0; 3];
        let mut played_strings = [0; 3];
        let bridge_return = self.body.bridge_reflections();
        let inverse_rate = self.rate.recip();
        let expression = expression * self.expression;
        let bow_gain = expression * expression;
        let bow_brightness = self.brightness * (0.68 + 0.32 * expression);
        let contact = 0.30 - 0.265 * self.bow_position;
        for (slot, (voice, guide)) in self.voices.iter_mut().zip(&mut self.waveguides).enumerate() {
            if voice.active() {
                if voice.articulation == Articulation::Bowed
                    && voice.gate != Gate::Released
                    && voice.age >= BOW_STROKE_SECONDS
                {
                    voice.gate = Gate::Released;
                    if self.legato_voice == Some(slot) {
                        self.legato_voice = None;
                        self.legato_count = 0;
                    }
                }
                if voice.gate == Gate::Released {
                    voice.release_age += inverse_rate;
                    if voice.release_age >= MAX_RELEASE_SECONDS {
                        // The string has faded below the voice gate by this
                        // point. The body and room continue to ring on their own.
                        voice.level = 0.0;
                        continue;
                    }
                }
                self.noise ^= self.noise << 13;
                self.noise ^= self.noise >> 17;
                self.noise ^= self.noise << 5;
                let noise = self.noise as i32 as f32 * (1.0 / 2_147_483_648.0);
                let is_waveguide = guide.active;
                let (brightness, gain) = match voice.articulation {
                    Articulation::Pizzicato => (self.brightness, expression),
                    Articulation::Bowed if is_waveguide => (bow_brightness, expression),
                    _ => (bow_brightness, bow_gain),
                };
                let [left, right] = if is_waveguide && voice.articulation == Articulation::Pizzicato
                {
                    voice.sample_plucked_waveguide(
                        guide,
                        self.rate,
                        self.fast_release,
                        brightness,
                        bridge_return,
                        &performance,
                    )
                } else if is_waveguide && voice.articulation == Articulation::Spiccato {
                    voice.sample_spiccato_waveguide(
                        guide,
                        self.rate,
                        self.fast_release,
                        brightness,
                        speed,
                        contact,
                        noise,
                        bridge_return,
                        &performance,
                    )
                } else if is_waveguide {
                    voice.sample_waveguide(
                        guide,
                        self.rate,
                        self.fast_release,
                        brightness,
                        speed,
                        contact,
                        noise,
                        bridge_return,
                        &performance,
                    )
                } else {
                    voice.sample(
                        inverse_rate,
                        brightness,
                        self.fast_release,
                        noise,
                        &bow,
                        &performance,
                    )
                };
                let [left, right] = [left * gain, right * gain];
                if is_waveguide {
                    waveguide_mix[0] += left;
                    waveguide_mix[1] += right;
                } else {
                    // Blend the dry partials with the existing body radiation.
                    // Keep contact attacks on the other articulations unchanged.
                    let direct = if voice.articulation == Articulation::Bowed {
                        1.0 - 0.24 * body_mix
                    } else {
                        1.0
                    };
                    additive_mix[0] += direct * left;
                    additive_mix[1] += direct * right;
                }
                // Use the live frequency after stepping any legato pitch glide.
                let weights = BodyResonance::weights(voice.frequency * performance.tuning_ratio);
                for (register, weight) in weights.into_iter().enumerate() {
                    if is_waveguide {
                        bridge_forces[register] += (left + right) * 0.75 * weight;
                        if weight > 0.0 && voice.gate != Gate::Released {
                            // Approximate fingering by choosing the highest open
                            // string that can play the MIDI note in each register.
                            let string = voice.string_position;
                            if register == string.register
                                && voice.note >= body::OPEN_STRINGS[register][0]
                            {
                                played_strings[register] |= 1 << string.index;
                            } else if let Some(index) = body::OPEN_STRINGS[register]
                                .iter()
                                .rposition(|&note| note <= voice.note)
                            {
                                played_strings[register] |= 1 << index;
                            }
                        }
                    } else {
                        let radiation = if voice.articulation == Articulation::Bowed {
                            weight * 1.18
                        } else {
                            weight
                        };
                        body_inputs[register][0] += left * radiation;
                        body_inputs[register][1] += right * radiation;
                    }
                }
            }
        }

        // Add subtle stereo desk ensemble width to the physical waveguide path when spread > 0.
        let ens_len = self.ensemble_buffer[0].len();
        self.ensemble_buffer[0][self.ensemble_cursor] = waveguide_mix[0];
        self.ensemble_buffer[1][self.ensemble_cursor] = waveguide_mix[1];
        self.ensemble_phase += 1.37 * inverse_rate;
        if self.ensemble_phase >= 1.0 {
            self.ensemble_phase -= 1.0;
        }
        let lfo_l = (self.ensemble_phase * TAU).sin();
        let lfo_r = ((self.ensemble_phase + 0.37) * TAU).sin();
        let tap_delay = |buf: &[f32], cursor: usize, delay: f32| -> f32 {
            let whole = delay as usize;
            let frac = delay - whole as f32;
            let idx0 = (cursor + ens_len - whole) % ens_len;
            let idx1 = (idx0 + ens_len - 1) % ens_len;
            buf[idx0] + frac * (buf[idx1] - buf[idx0])
        };
        let d_l = self.rate * (0.011 + 0.0014 * lfo_l);
        let d_r = self.rate * (0.016 + 0.0016 * lfo_r);
        let ens_l = tap_delay(&self.ensemble_buffer[1], self.ensemble_cursor, d_l);
        let ens_r = tap_delay(&self.ensemble_buffer[0], self.ensemble_cursor, d_r);
        self.ensemble_cursor = (self.ensemble_cursor + 1) % ens_len;

        let ensemble_amount = 0.28 * spread;
        let wg_l = waveguide_mix[0] + ens_l * ensemble_amount;
        let wg_r = waveguide_mix[1] + ens_r * ensemble_amount;

        // Attenuate raw waveguide piezo-like direct signal as body resonance increases,
        // so acoustic body coloration dominates instead of sitting behind a raw buzz.
        let mute_target = if self.mute_enabled { 1.0 } else { 0.0 };
        self.mute_mix += (mute_target - self.mute_mix) * self.control_smoothing;
        let waveguide_direct = (1.0 - 0.55 * body_mix) * (1.0 - 0.38 * self.mute_mix);
        for (register, input) in body_inputs.iter_mut().enumerate() {
            let feet = self.body.drive_bridge(
                register,
                bridge_forces[register],
                played_strings[register],
                performance.tuning_ratio,
                self.mute_mix,
            );
            input[0] += feet[0];
            input[1] += feet[1];
        }
        let body_out = self.body.render(body_inputs);
        let mix = [
            additive_mix[0] + wg_l * waveguide_direct + body_out[0] * body_mix,
            additive_mix[1] + wg_r * waveguide_direct + body_out[1] * body_mix,
        ];
        let filtered = self.equalizer.render(self.low_pass.render(mix));
        let [left, right] = self.room.render(filtered, self.reverb);
        let boost = OUTPUT_REFERENCE_GAIN * volume.max(1.0);
        let attenuation = volume.min(1.0);
        // Gently preserve the body's low-mid presence at reduced listening levels.
        let compensation = 0.38 * (1.0 - attenuation);
        let output = |sample: f32, body: &mut f32| {
            *body += (sample - *body) * (3_800.0 * inverse_rate);
            let sample = sample + compensation * *body;
            let shaped = sample / (1.0 + 0.65 * sample.abs());
            // Calibrate the reference level before peak limiting. Keep volume attenuation after it.
            let boosted = shaped * boost;
            let excess = (boosted.abs() - 0.90).max(0.0);
            boosted.signum()
                * (boosted.abs().min(0.90) + excess / (1.0 + 10.0 * excess))
                * attenuation
        };
        [
            output(left, &mut self.quiet_body[0]),
            output(right, &mut self.quiet_body[1]),
        ]
    }
}
