//! Stereo 12 and 24 dB/oct low-pass with topology-preserving state-variable sections.

use super::smoothing;
use std::f32::consts::PI;

pub(super) const DEFAULT_CUTOFF: f32 = 8_000.0;

#[derive(Default)]
struct Section {
    integrators: [f32; 2],
}

impl Section {
    fn low_pass(&mut self, input: f32, g: f32, normalization: f32) -> f32 {
        let [band, low] = self.integrators;
        let band_out = (band + g * (input - low)) * normalization;
        let low_out = low + g * band_out;
        self.integrators = [2.0 * band_out - band, 2.0 * low_out - low];
        low_out
    }
}

pub(super) struct LowPass {
    sample_rate: f32,
    slew: f32,
    cutoff_target: f32,
    cutoff: f32,
    resonance_target: f32,
    resonance: f32,
    enabled: bool,
    mix: f32,
    slope_12: bool,
    slope_mix: f32,
    channels: [[Section; 3]; 2],
}

impl LowPass {
    pub(super) fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate,
            slew: smoothing(sample_rate, 0.008),
            cutoff_target: DEFAULT_CUTOFF.ln(),
            cutoff: DEFAULT_CUTOFF.ln(),
            resonance_target: 0.0,
            resonance: 0.0,
            enabled: false,
            mix: 0.0,
            slope_12: false,
            slope_mix: 0.0,
            channels: Default::default(),
        }
    }

    pub(super) fn set_cutoff(&mut self, hz: f32) {
        if hz.is_finite() {
            self.cutoff_target = hz.clamp(60.0, 18_000.0).ln();
        }
    }

    pub(super) fn set_resonance(&mut self, amount: f32) {
        if amount.is_finite() {
            self.resonance_target = amount.clamp(0.0, 1.0);
        }
    }

    pub(super) fn cutoff_hz(&self) -> f32 {
        self.cutoff.exp()
    }

    pub(super) fn resonance(&self) -> f32 {
        self.resonance
    }

    // The AU supplies a value for each sample of a host ramp.
    pub(super) fn automate_cutoff(&mut self, hz: f32) {
        self.set_cutoff(hz);
        self.cutoff = self.cutoff_target;
    }

    pub(super) fn automate_resonance(&mut self, amount: f32) {
        self.set_resonance(amount);
        self.resonance = self.resonance_target;
    }

    pub(super) fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    pub(super) fn set_slope_12(&mut self, enabled: bool) {
        self.slope_12 = enabled;
    }

    pub(super) fn clear(&mut self) {
        self.channels = Default::default();
    }

    pub(super) fn render(&mut self, input: [f32; 2]) -> [f32; 2] {
        let target_slope = if self.slope_12 { 1.0 } else { 0.0 };
        if !self.enabled && self.mix == 0.0 {
            self.slope_mix = target_slope;
            self.cutoff = self.cutoff_target;
            self.resonance = self.resonance_target;
            return input;
        }
        let target_mix = if self.enabled { 1.0 } else { 0.0 };
        self.mix += (target_mix - self.mix) * self.slew;
        // Snap inside the f32 smoothing floor so dry leakage cannot limit stopband depth.
        if (target_mix - self.mix).abs() < 0.00005 {
            self.mix = target_mix;
            if !self.enabled {
                self.clear();
                return input;
            }
        }

        self.cutoff += (self.cutoff_target - self.cutoff) * self.slew;
        self.resonance += (self.resonance_target - self.resonance) * self.slew;
        let g = (PI * self.cutoff.exp() / self.sample_rate).tan();
        self.slope_mix += (target_slope - self.slope_mix) * self.slew;
        if (target_slope - self.slope_mix).abs() < 0.00005 {
            self.slope_mix = target_slope;
        }
        // Both slopes have a Butterworth corner at zero resonance. The resonant
        // pole pair in each mode uses the same relative Q boost.
        let q_boost = 1.0 + 3.0 * self.resonance.powi(2);
        let [first, second, shallow] = [
            1.847759,
            0.7653669 / q_boost,
            std::f32::consts::SQRT_2 / q_boost,
        ]
        .map(|k| (1.0 + g * (g + k)).recip());
        let mut output = input;
        // Keep both signal paths warm so changing slope preserves the filter history.
        for (sample, [first_stage, second_stage, shallow_stage]) in
            output.iter_mut().zip(&mut self.channels)
        {
            let first_out = first_stage.low_pass(*sample, g, first);
            let deep = second_stage.low_pass(first_out, g, second);
            let shallow = shallow_stage.low_pass(*sample, g, shallow);
            let low = if self.slope_mix == 1.0 {
                shallow
            } else {
                deep + (shallow - deep) * self.slope_mix
            };
            *sample += (low - *sample) * self.mix;
        }
        output
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::TAU;

    fn response(rate: f32, cutoff: f32, resonance: f32, frequency: f32, slope_12: bool) -> f32 {
        let mut filter = LowPass::new(rate);
        filter.set_cutoff(cutoff);
        filter.set_slope_12(slope_12);
        filter.set_resonance(resonance);
        filter.render([0.0; 2]);
        filter.set_enabled(true);
        let mut energy = 0.0;
        let frames = rate as usize;
        for i in 0..frames {
            let input = (TAU * frequency * i as f32 / rate).sin();
            let output = filter.render([input, 0.0]);
            assert_eq!(output[1], 0.0);
            if i >= frames / 2 {
                energy += output[0].powi(2);
            }
        }
        20.0 * (energy * 4.0 / frames as f32).sqrt().log10()
    }

    #[test]
    fn butterworth_cutoff_and_octave_slopes() {
        for rate in [44_100.0, 48_000.0, 96_000.0] {
            for (slope_12, expected) in [(false, 24.08), (true, 12.04)] {
                let corner = response(rate, 400.0, 0.0, 400.0, slope_12);
                let slope = response(rate, 400.0, 0.0, 3200.0, slope_12)
                    - response(rate, 400.0, 0.0, 1600.0, slope_12);
                assert!((corner + 3.01).abs() < 0.03, "{rate}: {corner}");
                assert!((slope + expected).abs() < 0.6, "{rate}: {slope}");
                assert!(response(rate, 400.0, 1.0, 400.0, slope_12) - corner > 11.5);
            }
        }
    }

    #[test]
    fn switching_slope_crossfades_to_an_already_running_filter() {
        let mut switched = LowPass::new(48_000.0);
        let mut shallow = LowPass::new(48_000.0);
        shallow.set_slope_12(true);
        for filter in [&mut switched, &mut shallow] {
            filter.set_cutoff(630.0);
            filter.render([0.0; 2]);
            filter.set_enabled(true);
        }
        for frame in 0..16_000 {
            if frame == 4_000 {
                switched.set_slope_12(true);
            }
            let wave = (frame as f32 * 0.167).sin();
            let input = [wave, -wave];
            let actual = switched.render(input);
            let expected = shallow.render(input);
            if frame == 4_000 {
                assert!(switched.slope_mix > 0.0 && switched.slope_mix < 0.01);
            }
            if frame > 12_000 {
                assert_eq!(actual, expected);
            }
        }
    }

    #[test]
    fn rapid_sweeps_stay_finite_and_bypass_returns_exact_input() {
        for rate in [44_100.0, 48_000.0, 96_000.0] {
            let mut filter = LowPass::new(rate);
            assert_eq!(filter.render([0.3, -0.1]), [0.3, -0.1]);
            filter.set_enabled(true);
            filter.set_resonance(1.0);
            for i in 0..24_000 {
                if i % 997 == 0 {
                    filter.set_cutoff(if i % 2 == 0 { 60.0 } else { 18_000.0 });
                }
                let sample = (i as f32 * 0.327).sin();
                assert!(filter
                    .render([sample, -sample])
                    .iter()
                    .all(|x| x.abs() < 5.0));
            }
            filter.clear();
            assert_eq!(filter.render([0.0; 2]), [0.0; 2]);
            filter.set_enabled(false);
            for _ in 0..12_000 {
                filter.render([0.0; 2]);
            }
            assert_eq!(filter.render([0.3, -0.1]), [0.3, -0.1]);
        }
    }
}
