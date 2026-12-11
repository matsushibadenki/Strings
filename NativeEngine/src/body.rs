// file:///Users/Shared/Program/Xcode/Strings/NativeEngine/src/body.rs
// body.rs
// 弦楽器ボディ（表板・裏板・空気室の連成シェル＋高次モード）の共鳴・放射モデル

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
        (196.0, 0.042, 0.22),
        (372.0, 0.038, 0.28),
        (590.0, 0.030, 0.40),
        (1020.0, 0.022, 0.34),
        (1980.0, 0.014, -0.16),
        (3320.0, 0.010, 0.28),
    ],
];

// Weak, overlapping plate modes approximate the denser bending modes above
// the lowest shell resonances. Frequencies are irregular to avoid a comb.
const PLATE_DETAIL: [(f32, f32); 16] = [
    (660.0, 0.095),
    (824.0, -0.080),
    (951.0, 0.115),
    (1087.0, 0.085),
    (1296.0, -0.068),
    (1449.0, 0.120),
    (1693.0, 0.095),
    (1907.0, -0.072),
    (2131.0, 0.105),
    (2527.0, 0.100),
    (2861.0, -0.068),
    (3169.0, 0.090),
    (3529.0, 0.085),
    (4013.0, -0.054),
    (4463.0, 0.065),
    (4999.0, 0.052),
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
        air_radiation: 3.3,
        air_crossfeed: 0.17,
    },
    ShellProfile {
        back_pitch_ratio: 1.21,
        back_decay_ratio: 0.59,
        coupling: [0.09, 0.22, 0.14],
        back_radiation: 0.42,
        air_radiation: 2.7,
        air_crossfeed: 0.15,
    },
];

// Cello, viola and violin open strings in MIDI note numbers.
pub(super) const OPEN_STRINGS: [[u32; 4]; 3] =
    [[36, 43, 50, 57], [48, 55, 62, 69], [55, 62, 69, 76]];

// Voiced models, not impulse responses from individual instruments.
struct InstrumentProfile {
    modes: [(f32, f32, f32); 4],
    plate: f32,
    air: f32,
}

const INSTRUMENTS: [InstrumentProfile; 5] = [
    InstrumentProfile {
        modes: [
            (407.0, 0.18, 0.65),
            (462.0, 0.125, 0.59),
            (551.0, 0.085, 0.50),
            (2600.0, 0.014, 0.0),
        ],
        plate: 1.0,
        air: 1.0,
    },
    InstrumentProfile {
        modes: [
            (400.0, 0.16, 0.49),
            (472.0, 0.135, 0.63),
            (560.0, 0.10, 0.62),
            (2740.0, 0.018, 0.42),
        ],
        plate: 1.11,
        air: 0.87,
    },
    InstrumentProfile {
        modes: [
            (377.0, 0.21, 0.71),
            (442.0, 0.155, 0.69),
            (527.0, 0.12, 0.54),
            (2360.0, 0.020, 0.31),
        ],
        plate: 1.00,
        air: 1.18,
    },
    InstrumentProfile {
        modes: [
            (396.0, 0.14, 0.60),
            (450.0, 0.105, 0.57),
            (516.0, 0.075, 0.44),
            (2190.0, 0.013, 0.23),
        ],
        plate: 0.89,
        air: 1.07,
    },
    InstrumentProfile {
        modes: [
            (416.0, 0.17, 0.52),
            (486.0, 0.12, 0.71),
            (577.0, 0.105, 0.60),
            (2510.0, 0.017, 0.36),
        ],
        plate: 1.06,
        air: 0.98,
    },
];

/// Body modes keep their tuning across notes and crossfade between instruments.
struct SharedBody {
    modes: [[Mode; 4]; INSTRUMENTS.len()],
    target: usize,
    gains: [f32; INSTRUMENTS.len()],
    slew: f32,
    bridge_drive: f32,
    velocity: f32,
}

impl SharedBody {
    fn new(rate: f32) -> Self {
        Self {
            modes: INSTRUMENTS.map(|profile| {
                profile
                    .modes
                    .map(|(hz, decay, gain)| Mode::new(rate, hz, decay, gain))
            }),
            target: 0,
            gains: [1.0, 0.0, 0.0, 0.0, 0.0],
            slew: super::smoothing(rate, 0.025),
            bridge_drive: 0.0,
            velocity: 0.0,
        }
    }

    fn radiate(&mut self, total_force: f32) -> (f32, f32, f32) {
        let force = std::mem::take(&mut self.bridge_drive);
        let mut pressure = 0.0;
        let mut plate = 0.0;
        let mut air = 0.0;
        for (i, (gain, modes)) in self.gains.iter_mut().zip(&mut self.modes).enumerate() {
            let target = if i == self.target { 1.0 } else { 0.0 };
            *gain += self.slew * (target - *gain);
            if (target - *gain).abs() < 0.00005 {
                *gain = target;
            }
            // The original bed uses bridge drive only. New instruments also
            // respond to additive voices through the existing body inputs.
            let drive = if i == 0 { force } else { total_force };
            let radiation = modes.iter_mut().map(|mode| mode.sample(drive)).sum::<f32>();
            pressure += *gain * radiation;
            plate += *gain * INSTRUMENTS[i].plate;
            air += *gain * INSTRUMENTS[i].air;
        }
        self.velocity = pressure;
        (pressure, plate, air)
    }

    fn clear(&mut self) {
        for mode in self.modes.iter_mut().flatten() {
            mode.state = [0.0; 2];
        }
        self.bridge_drive = 0.0;
        self.velocity = 0.0;
    }
}

pub(super) struct BodyResonance {
    bodies: [[RadiatingBody; 2]; 3],
    bridges: [Bridge; 3],
    shared: SharedBody,
}

impl BodyResonance {
    pub(super) fn new(rate: f32) -> Self {
        Self {
            bridges: std::array::from_fn(|register| Bridge::new(rate, register)),
            shared: SharedBody::new(rate),
            bodies: std::array::from_fn(|register| {
                [BridgeSide::Bass, BridgeSide::Treble]
                    .map(|side| RadiatingBody::new(rate, register, side))
            }),
        }
    }

    pub(super) fn set_instrument(&mut self, index: usize) {
        self.shared.target = index.min(INSTRUMENTS.len() - 1);
    }

    pub(super) fn render(&mut self, inputs: [[f32; 2]; 3]) -> [f32; 2] {
        let total_force = inputs.iter().flatten().sum::<f32>() * 0.5;
        let (shared, plate_gain, air_gain) = self.shared.radiate(total_force);
        let mut output = [shared; 2];
        for ((bodies, [left, right]), profile) in self.bodies.iter_mut().zip(inputs).zip(&SHELLS) {
            let [left_body, right_body] = bodies;
            let [left_plate, left_air] = left_body.radiate(left);
            let [right_plate, right_air] = right_body.radiate(right);
            // Low-frequency air radiation reaches both channels more evenly than the plates.
            let cross = profile.air_crossfeed;
            output[0] +=
                plate_gain * left_plate + air_gain * ((1.0 - cross) * left_air + cross * right_air);
            output[1] += plate_gain * right_plate
                + air_gain * ((1.0 - cross) * right_air + cross * left_air);
        }
        output
    }

    pub(super) fn drive_bridge(
        &mut self,
        register: usize,
        force: f32,
        played_strings: u8,
        tuning: f32,
        mute: f32,
    ) -> [f32; 2] {
        let plate = self.bodies[register]
            .each_ref()
            .map(|body| body.shell.velocity[0]);
        let feet = self.bridges[register].sample(force, plate, played_strings, tuning, mute);
        // Both feet and all registers can put energy into the same body modes.
        self.shared.bridge_drive += (feet[0] + feet[1]) * 0.5;
        feet
    }

    pub(super) fn bridge_reflections(&self) -> [f32; 3] {
        std::array::from_fn(|register| {
            let [left, right] = self.bodies[register]
                .each_ref()
                .map(|body| body.shell.velocity[0]);
            // Boundary velocity contributes to the outgoing wave. Soft-bound the
            // shared return so many simultaneous strings cannot overload a junction.
            let motion = self.bridges[register].motion
                + 0.55 * (left + right)
                + 0.040 * self.shared.velocity;
            0.045 * motion / (1.0 + 3.0 * motion.abs())
        })
    }

    pub(super) fn clear(&mut self) {
        self.shared.clear();
        for bridge in &mut self.bridges {
            bridge.clear();
        }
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

/// Two reduced mechanical modes of a bridge: translation and rocking.
struct Bridge {
    translation: Mode,
    rocking: Mode,
    muted_translation: Mode,
    muted_rocking: Mode,
    mute_force: f32,
    mute_response: f32,
    tail: TailAssembly,
    open_strings: SympatheticStrings,
    motion: f32,
}

impl Bridge {
    fn new(rate: f32, register: usize) -> Self {
        let scale = [0.78, 1.0, 1.19][register];
        Self {
            translation: Mode::new(rate, 720.0 * scale, 0.012, 0.44),
            rocking: Mode::new(rate, 2450.0 * scale, 0.007, 0.42),
            // Added effective mass lowers modal frequencies by sqrt(m_old/m_new).
            // The attachment also dissipates energy, particularly in rocking.
            muted_translation: Mode::new(rate, 720.0 * scale / 1.42_f32.sqrt(), 0.008, 0.33),
            muted_rocking: Mode::new(rate, 2450.0 * scale / 1.75_f32.sqrt(), 0.004, 0.21),
            mute_force: 0.0,
            mute_response: -(-std::f32::consts::TAU * 1600.0 / rate).exp_m1(),
            tail: TailAssembly::new(rate, register),
            open_strings: SympatheticStrings::new(rate, register),
            motion: 0.0,
        }
    }

    fn sample(
        &mut self,
        force: f32,
        [left, right]: [f32; 2],
        played_strings: u8,
        tuning: f32,
        mute: f32,
    ) -> [f32; 2] {
        let junction_velocity = 0.48 * force + self.motion;
        let load = self.tail.load(junction_velocity);
        let sympathetic_load = self
            .open_strings
            .load(junction_velocity, played_strings, tuning);
        let force = force - load - sympathetic_load;
        // The plate velocities oppose the corresponding motion of the bridge feet.
        let translation_force = force - 0.36 * (left + right);
        let rocking_force = 0.65 * force - 0.42 * (left - right);
        let free_translation = self.translation.sample(translation_force);
        let free_rocking = self.rocking.sample(rocking_force);
        // Keep both states live so an insertion or removal has no reset click.
        let loaded_translation = self.muted_translation.sample(translation_force);
        let loaded_rocking = self.muted_rocking.sample(rocking_force);
        let translation = free_translation + mute * (loaded_translation - free_translation);
        let rocking = free_rocking + mute * (loaded_rocking - free_rocking);
        self.motion = translation + 0.65 * rocking;
        self.mute_force += self.mute_response * (force - self.mute_force);
        let transmitted = force + mute * (0.72 * self.mute_force - force);
        let common = 0.48 * transmitted + translation;
        [common + rocking, common - rocking]
    }

    fn clear(&mut self) {
        self.translation.state = [0.0; 2];
        self.rocking.state = [0.0; 2];
        self.muted_translation.state = [0.0; 2];
        self.muted_rocking.state = [0.0; 2];
        self.mute_force = 0.0;
        self.tail.clear();
        self.open_strings.clear();
        self.motion = 0.0;
    }
}

/// The sounding lengths of the unplayed strings receive energy through the bridge.
struct SympatheticStrings {
    modes: [Mode; 4],
    frequencies: [f32; 4],
    inverse_rate: f32,
    tuning: f32,
}

impl SympatheticStrings {
    fn new(rate: f32, register: usize) -> Self {
        let frequencies = OPEN_STRINGS[register].map(super::note_frequency);
        Self {
            modes: std::array::from_fn(|i| {
                Mode::new(rate, frequencies[i], [0.52, 0.44, 0.37, 0.30][i], 0.16)
            }),
            frequencies,
            inverse_rate: rate.recip(),
            tuning: 1.0,
        }
    }

    fn load(&mut self, bridge_velocity: f32, played_strings: u8, tuning: f32) -> f32 {
        if self.tuning != tuning {
            self.tuning = tuning;
            for (mode, frequency) in self.modes.iter_mut().zip(self.frequencies) {
                let angle = std::f64::consts::TAU
                    * f64::from(frequency * tuning)
                    * f64::from(self.inverse_rate);
                mode.a1 = (-(1.0 + f64::from(mode.a2)) * angle.cos()) as f32;
            }
        }
        self.modes
            .iter_mut()
            .enumerate()
            .map(|(index, mode)| {
                // Prevent counting a played string a second time. Existing
                // oscillation can decay without a discontinuity.
                let drive = if played_strings & (1 << index) == 0 {
                    bridge_velocity
                } else {
                    0.0
                };
                mode.sample(drive)
            })
            .sum()
    }

    fn clear(&mut self) {
        for mode in &mut self.modes {
            mode.state = [0.0; 2];
        }
    }
}

/// Transverse afterlength modes share a mobile tailpiece termination.
struct TailAssembly {
    strings: [Mode; 4],
    tailpiece: Mode,
    tailgut: Mode,
    tail_motion: f32,
    tailgut_motion: f32,
}

impl TailAssembly {
    fn new(rate: f32, register: usize) -> Self {
        // A nominal one-sixth afterlength shares the string's tension and density.
        let strings = std::array::from_fn(|index| {
            let ratio = [5.82_f32, 5.98, 6.08, 5.91][index];
            let decay = [0.175, 0.148, 0.120, 0.095][index];
            Mode::new(
                rate,
                (super::note_frequency(OPEN_STRINGS[register][index]) * ratio).min(0.42 * rate),
                decay,
                1.0,
            )
        });
        Self {
            strings,
            tailpiece: Mode::new(rate, [92.0, 131.0, 168.0][register], 0.22, 1.0),
            // Approximate the compliant cord and its end-block attachment
            // with a damped support mode.
            tailgut: Mode::new(rate, [128.0, 176.0, 231.0][register], 0.105, 0.34),
            tail_motion: 0.0,
            tailgut_motion: 0.0,
        }
    }

    fn load(&mut self, bridge_velocity: f32) -> f32 {
        // A moving termination reduces relative string motion. The four
        // strings drive the tailpiece together and return their load to the bridge.
        let relative_velocity = bridge_velocity - self.tail_motion;
        let string_return = self
            .strings
            .iter_mut()
            .map(|string| string.sample(relative_velocity))
            .sum::<f32>()
            * 0.25;
        // The relative motion loads the cord, whose reaction opposes the
        // tailpiece at the next step. Afterlengths see the resulting motion.
        let support_load = self.tail_motion - self.tailgut_motion;
        self.tailgut_motion = self.tailgut.sample(support_load);
        self.tail_motion = self
            .tailpiece
            .sample(0.20 * (bridge_velocity + string_return) - self.tailgut_motion);
        0.36 * string_return + 0.12 * self.tail_motion
    }

    fn clear(&mut self) {
        for string in &mut self.strings {
            string.state = [0.0; 2];
        }
        self.tailpiece.state = [0.0; 2];
        self.tailgut.state = [0.0; 2];
        self.tail_motion = 0.0;
        self.tailgut_motion = 0.0;
    }
}

#[derive(Clone, Copy)]
enum BridgeSide {
    Bass,
    Treble,
}

impl BridgeSide {
    fn spread(self) -> f32 {
        match self {
            Self::Bass => 0.96,
            Self::Treble => 1.04,
        }
    }
}

/// Local reinforcement beneath each bridge foot.
enum PlateSupport {
    BassBar {
        displacement: f32,
        velocity: f32,
        coupling: f32,
        stiffness: f32,
        retention: f32,
    },
    Soundpost {
        stiffness: f32,
        damping: f32,
    },
}

impl PlateSupport {
    fn new(side: BridgeSide, rate: f32, front_hz: f32) -> Self {
        let scale = std::f32::consts::TAU * front_hz / rate;
        match side {
            BridgeSide::Bass => Self::BassBar {
                displacement: 0.0,
                velocity: 0.0,
                coupling: 0.40 * scale * scale,
                stiffness: (1.65 * scale).powi(2),
                retention: (-190.0 / rate).exp(),
            },
            BridgeSide::Treble => Self::Soundpost {
                stiffness: 0.50 * scale * scale,
                damping: 0.075 * scale,
            },
        }
    }

    fn forces(
        &mut self,
        front: f32,
        back: f32,
        front_velocity: f32,
        back_velocity: f32,
    ) -> [f32; 2] {
        match self {
            Self::BassBar {
                displacement,
                velocity,
                coupling,
                stiffness,
                retention,
            } => {
                // The bar is bonded to the top. Its bending coordinate exchanges
                // force with the top plate without directly pushing the back.
                let spring = *coupling * (front - *displacement);
                *velocity = *retention * *velocity + spring - *stiffness * *displacement;
                *displacement += *velocity;
                [-spring, 0.0]
            }
            Self::Soundpost { stiffness, damping } => {
                // The compressed post transfers equal and opposite forces
                // between the plates, with a damped local contact.
                let force =
                    *stiffness * (front - back) + *damping * (front_velocity - back_velocity);
                [-force, force]
            }
        }
    }

    fn clear(&mut self) {
        if let Self::BassBar {
            displacement,
            velocity,
            ..
        } = self
        {
            *displacement = 0.0;
            *velocity = 0.0;
        }
    }
}

/// Air in the aperture has inertia. A first-order acoustic resistance and
/// inertance approximate how much of the cavity flow radiates through the hole.
struct SoundHole {
    flow: f32,
    response: f32,
}

impl SoundHole {
    fn new(rate: f32, corner: f32) -> Self {
        let response = -(-std::f32::consts::TAU * corner / rate).exp_m1();
        Self {
            flow: 0.0,
            response,
        }
    }

    fn radiate(&mut self, cavity_flow: f32) -> f32 {
        self.flow += self.response * (cavity_flow - self.flow);
        self.flow
    }
}

struct RadiatingBody {
    shell: CoupledShell,
    sound_hole: SoundHole,
    upper_modes: [Mode; 20],
}

impl RadiatingBody {
    fn new(rate: f32, register: usize, side: BridgeSide) -> Self {
        let spread = side.spread();
        let profile = &SHELLS[register];
        let [(air_hz, air_decay, air_gain), (plate_hz, plate_decay, plate_gain), a, b, c, d] =
            PROFILES[register];
        let principal = [a, b, c, d];
        let pitch_scale = [0.89, 1.0, 1.04][register];
        let decay_scale = [1.18, 1.0, 0.84][register];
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
                side,
                register == 0,
            ),
            // Use a different effective aperture per side and register. The
            // cavity mode itself remains set by the coupled shell.
            sound_hole: SoundHole::new(rate, air_hz * 4.0 * spread),
            upper_modes: std::array::from_fn(|index| {
                let (hz, decay, gain) = if let Some(&mode) = principal.get(index) {
                    mode
                } else {
                    let (hz, gain) = PLATE_DETAIL[index - principal.len()];
                    let decay = decay_scale * (0.005 + 0.017 / (1.0 + hz / 1600.0));
                    (hz * pitch_scale, decay, gain)
                };
                Mode::new(rate, hz * spread, decay, gain)
            }),
        }
    }

    fn radiate(&mut self, bridge_force: f32) -> [f32; 2] {
        let [plate, air] = self.shell.sample(bridge_force);
        let upper = self
            .upper_modes
            .iter_mut()
            .map(|mode| mode.sample(bridge_force))
            .sum::<f32>();
        [plate + upper, self.sound_hole.radiate(air)]
    }

    fn clear(&mut self) {
        self.shell.displacement = [0.0; 3];
        self.shell.velocity = [0.0; 3];
        self.shell.support.clear();
        self.shell.ribs.clear();
        self.sound_hole.flow = 0.0;
        for mode in &mut self.upper_modes {
            mode.state = [0.0; 2];
        }
    }
}

/// The low-register endpin and floor contact form a lossy mechanical load.
struct Endpin {
    displacement: f32,
    velocity: f32,
    coupling: f32,
    floor_stiffness: f32,
    retention: f32,
}

impl Endpin {
    fn new(rate: f32, plate_stiffness: f32) -> Self {
        Self {
            displacement: 0.0,
            velocity: 0.0,
            coupling: 0.42 * plate_stiffness,
            floor_stiffness: 0.68 * plate_stiffness,
            retention: (-510.0 / rate).exp(),
        }
    }

    fn react(&mut self, block: f32) -> f32 {
        let load = self.coupling * (block - self.displacement);
        self.velocity =
            self.retention * self.velocity + load - self.floor_stiffness * self.displacement;
        self.displacement += self.velocity;
        -load
    }

    fn clear(&mut self) {
        self.displacement = 0.0;
        self.velocity = 0.0;
    }
}

/// The ribs move at the plate edges and exchange spring forces with both plates.
struct Ribs {
    displacement: f32,
    velocity: f32,
    stiffness: f32,
    coupling: [f32; 2],
    retention: f32,
    endpin: Option<Endpin>,
}

impl Ribs {
    fn new(rate: f32, front_stiffness: f32, has_endpin: bool) -> Self {
        Self {
            displacement: 0.0,
            velocity: 0.0,
            stiffness: 2.4 * front_stiffness,
            coupling: [0.05 * front_stiffness, 0.15 * front_stiffness],
            retention: (-430.0 / rate).exp(),
            endpin: has_endpin.then(|| Endpin::new(rate, front_stiffness)),
        }
    }

    fn forces(&mut self, front: f32, back: f32) -> [f32; 2] {
        let front_load = self.coupling[0] * (front - self.displacement);
        let back_load = self.coupling[1] * (back - self.displacement);
        let floor_load = self
            .endpin
            .as_mut()
            .map_or(0.0, |endpin| endpin.react(self.displacement));
        self.velocity = self.retention * self.velocity + front_load + back_load + floor_load
            - self.stiffness * self.displacement;
        self.displacement += self.velocity;
        [-front_load, -back_load]
    }

    fn clear(&mut self) {
        self.displacement = 0.0;
        self.velocity = 0.0;
        if let Some(endpin) = &mut self.endpin {
            endpin.clear();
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
    support: PlateSupport,
    ribs: Ribs,
}

impl CoupledShell {
    fn new(
        rate: f32,
        frequencies: [f32; 3],
        decays: [f32; 3],
        [plate, air]: [f32; 2],
        profile: &ShellProfile,
        side: BridgeSide,
        has_endpin: bool,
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
            support: PlateSupport::new(side, rate, frequencies[0]),
            ribs: Ribs::new(rate, stiffness[0], has_endpin),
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
        let [support_front, support_back] =
            self.support
                .forces(front, back, self.velocity[0], self.velocity[1]);
        let [rib_front, rib_back] = self.ribs.forces(front, back);
        let acceleration = [
            force * self.drive - self.stiffness[0] * front - plate_spring - front_spring
                + support_front
                + rib_front,
            -self.stiffness[1] * back + plate_spring - back_spring + support_back + rib_back,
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
    fn endpin_changes_the_low_body_response_and_resets() {
        for rate in [44_100_f32, 48_000.0, 96_000.0] {
            let mut body = RadiatingBody::new(rate, 0, BridgeSide::Bass);
            let mut unloaded = RadiatingBody::new(rate, 0, BridgeSide::Bass);
            unloaded.shell.ribs.endpin = None;
            let mut difference = 0.0_f32;
            for frame in 0..(rate * 0.08) as usize {
                let force = if frame == 0 { 1.0 } else { 0.0 };
                let wet = body.radiate(force)[0];
                let dry = unloaded.radiate(force)[0];
                assert!(wet.is_finite());
                difference = difference.max((wet - dry).abs());
            }
            assert!(difference > 1e-6);
            body.clear();
            assert_eq!(body.radiate(0.0), [0.0; 2]);
            assert!(RadiatingBody::new(rate, 1, BridgeSide::Bass)
                .shell
                .ribs
                .endpin
                .is_none());
        }
    }

    #[test]
    fn mute_adds_mass_and_reduces_bridge_rocking() {
        for rate in [44_100_f32, 48_000.0, 96_000.0] {
            let rocking_energy = |pitch: f32, mute| {
                let mut bridge = Bridge::new(rate, 1);
                let mut energy = 0.0;
                for frame in 0..(rate * 0.10) as usize {
                    let force = (std::f32::consts::TAU * pitch * frame as f32 / rate).sin();
                    let [left, right] = bridge.sample(force, [0.0; 2], 0, 1.0, mute);
                    if frame >= (rate * 0.04) as usize {
                        energy += (left - right).powi(2);
                    }
                }
                bridge.clear();
                assert_eq!(bridge.sample(0.0, [0.0; 2], 0, 1.0, mute), [0.0; 2]);
                energy
            };
            let open_peak = rocking_energy(2450.0, 0.0);
            let muted_at_open_peak = rocking_energy(2450.0, 1.0);
            let muted_peak = rocking_energy(2450.0 / 1.75_f32.sqrt(), 1.0);
            assert!(open_peak > 6.0 * muted_at_open_peak);
            assert!(muted_peak > 2.0 * muted_at_open_peak && muted_peak < open_peak);
        }
    }

    #[test]
    fn shared_body_rings_across_registers_and_returns_to_other_strings() {
        for rate in [44_100_f32, 48_000.0, 96_000.0] {
            let mut body = BodyResonance::new(rate);
            let mut late_peak = 0.0_f32;
            for frame in 0..(rate * 0.075) as usize {
                let force = if frame == 0 { 1.0 } else { 0.0 };
                let feet = body.drive_bridge(0, force, 0, 1.0, 0.0);
                body.render([feet, [0.0; 2], [0.0; 2]]);
                let reflection = body.bridge_reflections()[2];
                assert!(reflection.is_finite());
                if frame >= (rate * 0.03) as usize {
                    late_peak = late_peak.max(reflection.abs());
                }
            }
            assert!(late_peak > 1e-7);
            body.clear();
            assert_eq!(body.bridge_reflections(), [0.0; 3]);
            assert_eq!(body.render([[0.0; 2]; 3]), [0.0; 2]);
        }
    }

    #[test]
    fn unplayed_string_rings_near_its_tuned_open_pitch() {
        for rate in [44_100_f32, 48_000.0, 96_000.0] {
            let tuning = 450.0 / 440.0;
            let pitch = super::super::note_frequency(62) * tuning;
            let tail_energy = |frequency: f32, played_strings| {
                let mut strings = SympatheticStrings::new(rate, 1);
                for frame in 0..(rate * 0.25) as usize {
                    let angle = std::f32::consts::TAU * frequency * frame as f32 / rate;
                    strings.load(angle.sin(), played_strings, tuning);
                }
                let energy: f32 = (0..(rate * 0.05) as usize)
                    .map(|_| strings.load(0.0, played_strings, tuning).powi(2))
                    .sum();
                strings.clear();
                assert_eq!(strings.load(0.0, 0, tuning), 0.0);
                energy
            };
            let ringing = tail_energy(pitch, 0);
            assert!(ringing > 4.0 * tail_energy(pitch - 10.0, 0));
            assert!(ringing > 4.0 * tail_energy(pitch, 1 << 2));
        }
    }

    #[test]
    fn tailgut_changes_the_load_returned_to_the_bridge() {
        for rate in [44_100_f32, 48_000.0, 96_000.0] {
            for (register, pitch) in [92.0, 131.0, 168.0].into_iter().enumerate() {
                let mut supported = TailAssembly::new(rate, register);
                let mut reference = TailAssembly::new(rate, register);
                reference.tailgut.gain = 0.0;
                let mut difference = 0.0_f32;
                for frame in 0..(rate * 0.12) as usize {
                    let phase = std::f32::consts::TAU * pitch * frame as f32 / rate;
                    let drive = if frame < (rate * 0.08) as usize {
                        phase.sin()
                    } else {
                        0.0
                    };
                    let returned = supported.load(drive);
                    assert!(returned.is_finite() && returned.abs() < 0.5);
                    let baseline = reference.load(drive);
                    if frame >= (rate * 0.08) as usize {
                        difference = difference.max((returned - baseline).abs());
                    }
                }
                assert!(
                    difference > 0.0001,
                    "{rate} Hz, register {register}: {difference}"
                );
                supported.clear();
                assert_eq!(supported.load(0.0), 0.0);
            }
        }
    }

    #[test]
    fn tail_assembly_returns_distinct_resonances_through_the_bridge() {
        for rate in [44_100.0, 48_000.0, 96_000.0] {
            let measure = |frequency: f32| {
                let mut loaded = Bridge::new(rate, 1);
                let mut unloaded = Bridge::new(rate, 1);
                let mut energy = 0.0;
                for frame in 0..(rate * 0.25) as usize {
                    let phase = std::f32::consts::TAU * frequency * frame as f32 / rate;
                    let force = phase.sin();
                    let feet = loaded.sample(force, [0.0; 2], 0, 1.0, 0.0);
                    unloaded.tail.clear();
                    let reference = unloaded.sample(force, [0.0; 2], 0, 1.0, 0.0);
                    if frame >= (rate * 0.125) as usize {
                        energy += (feet[0] - reference[0]).powi(2);
                    }
                }
                loaded.clear();
                assert_eq!(loaded.sample(0.0, [0.0; 2], 0, 1.0, 0.0), [0.0; 2]);
                energy
            };
            let off_resonance = measure(205.0);
            assert!(measure(131.0) > 3.0 * off_resonance);
            assert!(measure(130.813 * 5.82) > 3.0 * off_resonance);
        }
    }

    #[test]
    fn soundpost_couples_early_motion_to_back_more_strongly_than_bass_bar() {
        for rate in [44_100.0, 48_000.0, 96_000.0] {
            for register in 0..3 {
                let measure = |side| {
                    let mut body = RadiatingBody::new(rate, register, side);
                    let mut front_energy = 0.0;
                    let mut back_energy = 0.0;
                    for frame in 0..(rate * 0.002) as usize {
                        body.radiate(if frame == 0 { 1.0 } else { 0.0 });
                        front_energy += body.shell.velocity[0].powi(2);
                        back_energy += body.shell.velocity[1].powi(2);
                    }
                    assert!(front_energy.is_finite() && front_energy > 0.0);
                    back_energy / front_energy
                };
                let bass = measure(BridgeSide::Bass);
                let treble = measure(BridgeSide::Treble);
                assert!(
                    treble > bass * 2.0,
                    "{rate} Hz, register {register}: {bass} {treble}"
                );
            }
        }
    }

    #[test]
    fn bridge_feet_move_differently_and_the_plate_returns_motion() {
        for rate in [44_100.0, 48_000.0, 96_000.0] {
            let mut coupled = BodyResonance::new(rate);
            let mut unloaded = BodyResonance::new(rate);
            let mut difference = 0.0_f32;
            for sample in 0..512 {
                let force = if sample == 0 { 1.0 } else { 0.0 };
                let feet = coupled.drive_bridge(1, force, 0, 1.0, 0.0);
                unloaded.drive_bridge(1, force, 0, 1.0, 0.0);
                if sample == 0 {
                    assert_ne!(feet[0], feet[1]);
                }
                coupled.render([[0.0; 2], feet, [0.0; 2]]);
                let feedback = coupled.bridge_reflections()[1];
                assert!(feedback.is_finite() && feedback.abs() < 0.015);
                difference = difference.max((feedback - unloaded.bridge_reflections()[1]).abs());
            }
            assert!(difference > 0.00001);
            coupled.clear();
            assert_eq!(coupled.bridge_reflections(), [0.0; 3]);
        }
    }

    #[test]
    fn bridge_excites_cavity_through_plate_coupling_and_resets_cleanly() {
        for rate in [44_100.0, 48_000.0, 96_000.0] {
            let mut coupled = RadiatingBody::new(rate, 0, BridgeSide::Bass);
            let mut isolated = RadiatingBody::new(rate, 0, BridgeSide::Bass);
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
    fn ribs_carry_motion_from_the_front_plate_to_the_back_plate() {
        for rate in [44_100_f32, 48_000.0, 96_000.0] {
            for register in 0..3 {
                let mut body = RadiatingBody::new(rate, register, BridgeSide::Bass);
                // Remove the parallel routes so the back moves only via the ribs.
                body.shell.coupling = [0.0; 3];
                let mut peak = 0.0_f32;
                let mut late_peak = 0.0_f32;
                for frame in 0..(rate * 0.22) as usize {
                    body.radiate(if frame == 0 { 1.0 } else { 0.0 });
                    let back = body.shell.velocity[1].abs();
                    assert!(back.is_finite());
                    peak = peak.max(back);
                    if frame >= (rate * 0.18) as usize {
                        late_peak = late_peak.max(back);
                    }
                }
                assert!(peak > 1e-6);
                assert!(late_peak < peak * 0.02);
                body.radiate(1.0);
                body.clear();
                assert_eq!(body.radiate(0.0), [0.0; 2]);
            }
        }
    }

    #[test]
    fn sound_hole_radiates_low_cavity_motion_more_readily() {
        for rate in [44_100_f32, 48_000.0, 96_000.0] {
            let measure = |frequency: f32| {
                let mut hole = SoundHole::new(rate, 800.0);
                ((rate * 0.02) as usize..(rate * 0.06) as usize)
                    .map(|frame| {
                        let phase = std::f32::consts::TAU * frequency * frame as f32 / rate;
                        hole.radiate(phase.sin()).powi(2)
                    })
                    .sum::<f32>()
            };
            assert!(measure(200.0) > 12.0 * measure(3_800.0));
            let mut body = RadiatingBody::new(rate, 1, BridgeSide::Bass);
            body.sound_hole.radiate(1.0);
            body.clear();
            assert_eq!(body.radiate(0.0), [0.0; 2]);
        }
    }

    #[test]
    fn cavity_radiation_and_decay_differ_in_all_three_registers() {
        for rate in [44_100.0, 48_000.0, 96_000.0] {
            let [low, mid, high] = [0, 1, 2].map(|register| {
                let mut body = RadiatingBody::new(rate, register, BridgeSide::Bass);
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
