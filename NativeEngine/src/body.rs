//! Bridge-driven body radiation for the low, middle and high registers.

// Center frequency in Hz, time to decay by 60 dB in seconds, and signed gain.
// These profiles are voiced by hand for the section's low, middle and high notes.
const PROFILES: [[(f32, f32, f32); 6]; 3] = [
    [
        (98.0, 0.096, 0.40),
        (164.0, 0.080, 0.47),
        (302.0, 0.056, 0.44),
        (557.0, 0.041, 0.29),
        (1210.0, 0.023, -0.13),
        (2320.0, 0.012, 0.23),
    ],
    [
        (119.0, 0.055, 0.25),
        (238.0, 0.050, 0.35),
        (460.0, 0.036, 0.47),
        (710.0, 0.024, 0.30),
        (1530.0, 0.014, -0.14),
        (2800.0, 0.008, 0.38),
    ],
    [
        (196.0, 0.034, 0.14),
        (372.0, 0.030, 0.19),
        (590.0, 0.026, 0.36),
        (1020.0, 0.020, 0.32),
        (1980.0, 0.013, -0.14),
        (3320.0, 0.010, 0.54),
    ],
];

// Relative shell geometry, coupling strength, and radiation for each register.
struct ShellProfile {
    back_pitch_ratio: f32,
    back_decay_ratio: f32,
    coupling: [f32; 3],
    back_radiation: f32,
    air_radiation: f32,
    air_crossfeed: f32,
}

const SHELLS: [ShellProfile; 3] = [
    ShellProfile {
        back_pitch_ratio: 1.07,
        back_decay_ratio: 0.91,
        coupling: [0.09, 0.40, 0.31],
        back_radiation: 0.54,
        air_radiation: 4.4,
        air_crossfeed: 0.24,
    },
    ShellProfile {
        back_pitch_ratio: 1.14,
        back_decay_ratio: 0.77,
        coupling: [0.13, 0.31, 0.21],
        back_radiation: 0.59,
        air_radiation: 3.1,
        air_crossfeed: 0.17,
    },
    ShellProfile {
        back_pitch_ratio: 1.21,
        back_decay_ratio: 0.59,
        coupling: [0.06, 0.19, 0.11],
        back_radiation: 0.27,
        air_radiation: 2.3,
        air_crossfeed: 0.10,
    },
];

pub(super) struct BodyResonance {
    bodies: [[RadiatingBody; 2]; 3],
}

impl BodyResonance {
    pub(super) fn new(rate: f32) -> Self {
        Self {
            bodies: std::array::from_fn(|register| {
                [0.96, 1.04].map(|spread| RadiatingBody::new(rate, register, spread))
            }),
        }
    }

    pub(super) fn render(&mut self, inputs: [[f32; 2]; 3]) -> [f32; 2] {
        let mut output = [0.0; 2];
        for ((bodies, [left, right]), profile) in self.bodies.iter_mut().zip(inputs).zip(&SHELLS) {
            let [left_body, right_body] = bodies;
            let [left_plate, left_air] = left_body.radiate(left);
            let [right_plate, right_air] = right_body.radiate(right);
            // Low-frequency air radiation reaches both channels more evenly than the plates.
            let cross = profile.air_crossfeed;
            output[0] += left_plate + (1.0 - cross) * left_air + cross * right_air;
            output[1] += right_plate + (1.0 - cross) * right_air + cross * left_air;
        }
        output
    }

    pub(super) fn clear(&mut self) {
        for body in self.bodies.iter_mut().flatten() {
            body.clear();
        }
    }

    pub(super) fn weights(frequency: f32) -> [f32; 3] {
        fn smooth(low: f32, high: f32, hz: f32) -> f32 {
            let x = ((hz - low) / (high - low)).clamp(0.0, 1.0);
            x * x * (3.0 - 2.0 * x)
        }
        let low = 1.0 - smooth(165.0, 330.0, frequency);
        let high = smooth(440.0, 880.0, frequency);
        [low, 1.0 - low - high, high]
    }
}

struct RadiatingBody {
    shell: CoupledShell,
    upper_modes: [Mode; 4],
}

impl RadiatingBody {
    fn new(rate: f32, register: usize, spread: f32) -> Self {
        let profile = &SHELLS[register];
        let [(air_hz, air_decay, air_gain), (plate_hz, plate_decay, plate_gain), a, b, c, d] =
            PROFILES[register];
        Self {
            shell: CoupledShell::new(
                rate,
                [
                    plate_hz * spread,
                    plate_hz * profile.back_pitch_ratio * spread,
                    air_hz * spread,
                ],
                [
                    plate_decay,
                    plate_decay * profile.back_decay_ratio,
                    air_decay,
                ],
                [plate_gain, air_gain],
                profile,
            ),
            upper_modes: [a, b, c, d]
                .map(|(hz, decay, gain)| Mode::new(rate, hz * spread, decay, gain)),
        }
    }

    fn radiate(&mut self, bridge_force: f32) -> [f32; 2] {
        let [plate, air] = self.shell.sample(bridge_force);
        let upper = self
            .upper_modes
            .iter_mut()
            .map(|mode| mode.sample(bridge_force))
            .sum::<f32>();
        [plate + upper, air]
    }

    fn clear(&mut self) {
        self.shell.displacement = [0.0; 3];
        self.shell.velocity = [0.0; 3];
        for mode in &mut self.upper_modes {
            mode.state = [0.0; 2];
        }
    }
}

/// Mass-normalized front plate, back plate, and cavity air coordinates.
/// Positive coupling springs store energy proportional to the squared
/// displacement difference. The bridge applies force to the front plate only.
struct CoupledShell {
    displacement: [f32; 3],
    velocity: [f32; 3],
    stiffness: [f32; 3],
    damping: [f32; 3],
    coupling: [f32; 3],
    drive: f32,
    radiation: [f32; 3],
}

impl CoupledShell {
    fn new(
        rate: f32,
        frequencies: [f32; 3],
        decays: [f32; 3],
        [plate, air]: [f32; 2],
        profile: &ShellProfile,
    ) -> Self {
        // Fold the time step into stiffness and velocity to integrate without
        // large physical-unit constants in the audio loop.
        let stiffness = frequencies.map(|hz| (std::f32::consts::TAU * hz / rate).powi(2));
        let damping = decays.map(|rt60| (-2.0 * 1000.0_f32.ln() / (rate * rt60)).exp());
        Self {
            displacement: [0.0; 3],
            velocity: [0.0; 3],
            stiffness,
            damping,
            coupling: [
                profile.coupling[0] * stiffness[0],
                profile.coupling[1] * stiffness[2],
                profile.coupling[2] * stiffness[2],
            ],
            drive: 1.7 * (1.0 - damping[0]),
            radiation: [
                plate,
                plate * profile.back_radiation,
                air * profile.air_radiation,
            ],
        }
    }

    fn sample(&mut self, force: f32) -> [f32; 2] {
        let [front, back, air] = self.displacement;
        let [front_back, front_air, back_air] = self.coupling;
        let plate_spring = front_back * (front - back);
        let front_spring = front_air * (front - air);
        let back_spring = back_air * (back - air);
        let acceleration = [
            force * self.drive - self.stiffness[0] * front - plate_spring - front_spring,
            -self.stiffness[1] * back + plate_spring - back_spring,
            -self.stiffness[2] * air + front_spring + back_spring,
        ];
        // Semi-implicit integration stays well within its stability limit for
        // these low modes at all supported sample rates.
        for (i, acceleration) in acceleration.into_iter().enumerate() {
            self.velocity[i] = self.damping[i] * self.velocity[i] + acceleration;
            self.displacement[i] += self.velocity[i];
        }
        let [front_velocity, back_velocity, air_velocity] = self.velocity;
        [
            self.radiation[0] * front_velocity + self.radiation[1] * back_velocity,
            self.radiation[2] * air_velocity,
        ]
    }
}

/// Unity-peak bandpass with a pole radius set by the decay time.
struct Mode {
    gain: f32,
    b0: f32,
    a1: f32,
    a2: f32,
    state: [f32; 2],
}

impl Mode {
    fn new(rate: f32, frequency: f32, decay: f32, gain: f32) -> Self {
        let rate = f64::from(rate);
        let radius = (-1000.0_f64.ln() / (rate * f64::from(decay))).exp();
        let radius_squared = radius * radius;
        let cosine = (std::f64::consts::TAU * f64::from(frequency) / rate).cos();
        Self {
            gain,
            b0: (0.5 * (1.0 - radius_squared)) as f32,
            a1: (-(1.0 + radius_squared) * cosine) as f32,
            a2: radius_squared as f32,
            state: [0.0; 2],
        }
    }

    fn sample(&mut self, input: f32) -> f32 {
        let feed = self.b0 * input;
        let output = feed + self.state[0];
        self.state[0] = self.state[1] - self.a1 * output;
        self.state[1] = -feed - self.a2 * output;
        self.gain * output
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bridge_excites_cavity_through_plate_coupling_and_resets_cleanly() {
        for rate in [44_100.0, 48_000.0, 96_000.0] {
            let mut coupled = RadiatingBody::new(rate, 0, 1.0);
            let mut isolated = RadiatingBody::new(rate, 0, 1.0);
            isolated.shell.coupling = [0.0; 3];
            let mut cavity_peak: f32 = 0.0;
            let mut late_peak: f32 = 0.0;
            for frame in 0..(rate * 0.3) as usize {
                let force = if frame == 0 { 1.0 } else { 0.0 };
                let [plate, air] = coupled.radiate(force);
                assert!(plate.is_finite() && air.is_finite());
                assert_eq!(isolated.radiate(force)[1], 0.0);
                cavity_peak = cavity_peak.max(air.abs());
                if frame > (rate * 0.25) as usize {
                    late_peak = late_peak.max(air.abs());
                }
            }
            assert!(cavity_peak > 1e-5);
            assert!(late_peak < cavity_peak * 0.01);
            coupled.radiate(1.0);
            coupled.clear();
            assert_eq!(coupled.radiate(0.0), [0.0; 2]);
        }
    }

    #[test]
    fn cavity_radiation_and_decay_differ_in_all_three_registers() {
        for rate in [44_100.0, 48_000.0, 96_000.0] {
            let [low, mid, high] = [0, 1, 2].map(|register| {
                let mut body = RadiatingBody::new(rate, register, 1.0);
                let mut air_energy = 0.0;
                let mut late_energy = 0.0;
                for frame in 0..(rate * 0.15) as usize {
                    let [_, air] = body.radiate(if frame == 0 { 1.0 } else { 0.0 });
                    air_energy += air * air;
                    if frame >= (rate * 0.025) as usize {
                        late_energy += air * air;
                    }
                }
                assert!(air_energy > 0.0);
                [air_energy, late_energy / air_energy]
            });
            assert!(
                low[0] > mid[0] && mid[0] > high[0],
                "{low:?} {mid:?} {high:?}"
            );
            assert!(
                low[1] > mid[1] && mid[1] > high[1],
                "{low:?} {mid:?} {high:?}"
            );
        }
    }

    #[test]
    fn register_weights_are_continuous_and_sum_to_one() {
        assert_eq!(BodyResonance::weights(110.0), [1.0, 0.0, 0.0]);
        assert_eq!(BodyResonance::weights(392.0), [0.0, 1.0, 0.0]);
        assert_eq!(BodyResonance::weights(1046.0), [0.0, 0.0, 1.0]);
        for hz in 100..1000 {
            let a = BodyResonance::weights(hz as f32);
            let b = BodyResonance::weights((hz + 1) as f32);
            assert!((a.iter().sum::<f32>() - 1.0).abs() < 1e-6);
            assert!(a
                .into_iter()
                .zip(b)
                .all(|(a, b)| a >= 0.0 && (a - b).abs() < 0.01));
        }
    }

    #[test]
    fn low_register_ring_lasts_longer_and_responds_at_lower_frequencies() {
        let measure = |register: usize, hz: f32| {
            let rate = 48_000.0_f32;
            let mut body = BodyResonance::new(rate);
            let mut response = [0.0; 4800];
            for (frame, sample) in response.iter_mut().enumerate() {
                let mut input = [[0.0; 2]; 3];
                if frame == 0 {
                    input[register][0] = 1.0;
                }
                *sample = body.render(input)[0];
            }
            let (real, imaginary) = response.iter().enumerate().fold(
                (0.0_f32, 0.0_f32),
                |(real, imaginary), (frame, y)| {
                    let phase = std::f32::consts::TAU * hz * frame as f32 / rate;
                    let (sine, cosine) = phase.sin_cos();
                    (real + y * cosine, imaginary + y * sine)
                },
            );
            let late = response[1200..].iter().map(|x| x * x).sum::<f32>();
            (real.hypot(imaginary), late)
        };
        let (low_gain, low_tail) = measure(0, 94.0);
        let (high_gain, high_tail) = measure(2, 94.0);
        assert!(low_gain > high_gain * 2.0);
        assert!(low_tail > high_tail * 2.0);
        assert!(measure(2, 3187.0).0 > measure(0, 3187.0).0 * 1.5);
    }
}
