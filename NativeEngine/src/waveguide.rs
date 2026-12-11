// file:///Users/Shared/Program/Xcode/Strings/NativeEngine/src/waveguide.rs
// waveguide.rs
// 2セグメント・デジタルウェーブガイド擦弦モデル（非線形ロジン接触・分散・放射特性を含む）

//! Two-segment bowed string with a nonlinear bow junction.

#[derive(Default)]
struct Reflection {
    previous: f32,
}

impl Reflection {
    fn apply(&mut self, incoming: f32, loss: f32, retention: f32) -> f32 {
        let filtered = incoming + (self.previous - incoming) * loss;
        self.previous = incoming;
        -retention * filtered
    }
}

#[derive(Clone, Copy)]
pub(super) struct StringPosition {
    stopped: bool,
    pub(super) octave_harmonic: bool,
    loss_per_second: f32,
    dispersion: f32,
    pub(super) register: usize,
    pub(super) index: usize,
    contact_scale: f32,
    stop_depth: f32,
}

impl StringPosition {
    pub(super) const DEFAULT: Self = Self {
        stopped: true,
        octave_harmonic: false,
        loss_per_second: 0.72,
        dispersion: -0.145,
        register: 0,
        index: 0,
        contact_scale: 1.0,
        stop_depth: 0.0,
    };

    #[cfg(test)]
    pub(super) fn for_note(note: u32) -> Self {
        Self::select(note, 0, 0)
    }

    pub(super) fn select(note: u32, string: u8, position: u8) -> Self {
        let register = match note {
            0..=59 => 0,
            60..=74 => 1,
            _ => 2,
        };
        let strings = super::body::OPEN_STRINGS[register];
        let automatic = strings.iter().rposition(|&open| open <= note).unwrap_or(0);
        let index = if string > 0 && strings[usize::from(string - 1)] <= note {
            usize::from(string - 1)
        } else if position > 0 {
            strings
                .iter()
                .enumerate()
                .rev()
                .filter(|&(_, &open)| open <= note)
                .min_by_key(|&(_, &open)| note.saturating_sub(open).abs_diff(u32::from(position)))
                .map_or(automatic, |(index, _)| index)
        } else {
            automatic
        };
        let offset = note.saturating_sub(strings[index]);
        let (contact_scale, stop_depth) = if string > 0 || position > 0 {
            // As the speaking length shortens, the same distance from the
            // bridge occupies a larger fraction of the sounding string.
            let scale = 2.0_f32.powf(offset.min(24) as f32 / 12.0);
            (scale.min(1.85), (1.0 - scale.recip()).max(0.0))
        } else {
            (1.0, 0.0)
        };
        Self {
            stopped: strings[index] != note,
            octave_harmonic: false,
            loss_per_second: [0.72, 0.60, 0.48, 0.38][index] + 1.6 * stop_depth,
            dispersion: [-0.145, -0.122, -0.098, -0.075][index],
            register,
            index,
            contact_scale,
            stop_depth,
        }
    }
}

fn propagation_gain(loss_per_second: f32, delay: f32, inverse_rate: f32) -> f32 {
    // A one-pole approximation to exponential loss over a short transit.
    1.0 / (1.0 + loss_per_second * delay * inverse_rate)
}

/// A rigid nut returns more energy than the compliant fingertip against the board.
#[derive(Default)]
struct StringStop {
    reflection: Reflection,
    finger_contact: Option<f32>,
    depth: Option<f32>,
}

impl StringStop {
    fn track(&mut self, stopped: bool, inverse_rate: f32) -> f32 {
        let target = if stopped { 1.0 } else { 0.0 };
        let contact = self.finger_contact.get_or_insert(target);
        // Change the impedance without clearing traveling waves during legato.
        *contact += (target - *contact) * (240.0 * inverse_rate).min(1.0);
        *contact
    }

    fn loss(base: f32, contact: f32) -> f32 {
        base * (0.60 + 0.64 * contact)
    }

    fn reflect(&mut self, incoming: f32, loss: f32, contact: f32) -> f32 {
        self.reflection
            .apply(incoming, loss, 0.9992 - 0.0032 * contact)
    }
}

/// One damped torsional mode, expressed in string-surface velocity units.
#[derive(Default)]
struct StringTwist {
    displacement: f32,
    velocity: f32,
}

impl StringTwist {
    fn advance(
        &mut self,
        friction: f32,
        period: f32,
        inverse_rate: f32,
        finger_contact: f32,
        coupling: f32,
    ) {
        // Torsion travels faster than the transverse wave. Use an effective
        // first mode for the vibrating length and keep the integration step bounded.
        let frequency = (4.5 / (period * inverse_rate)).clamp(280.0, 4_500.0);
        let step = std::f32::consts::TAU * frequency * inverse_rate;
        let retention = 1.0 - (540.0 + 390.0 * finger_contact) * inverse_rate;
        self.velocity =
            retention * self.velocity + step * (friction * coupling - self.displacement);
        self.displacement += step * self.velocity;
    }
}

/// A reduced rosin model with memory of recent sliding work and hair roughness.
#[derive(Default)]
struct BowContact {
    engagement: f32,
    strain: f32,
    stuck: bool,
    slip: f32,
    bow_motion: f32,
    bow_drift: f32,
    heat: f32,
    noise_low: f32,
    noise_grain: f32,
    last_slip: f32,
    slip_burst: f32,
    noise_high: f32,
}

impl BowContact {
    fn engage(&mut self, period: f32, pressure: f32, inverse_rate: f32) -> f32 {
        // A bow stroke takes time to load the hair and several round trips
        // to build a stable traveling wave. Low strings and light bows take longer.
        if pressure > 0.0 && self.engagement < 1.0 {
            let round_trip = period * inverse_rate;
            let grip = pressure.clamp(0.0, 1.0);
            let settling_time = (0.012 + 3.5 * round_trip) * (1.45 - 0.55 * grip);
            self.engagement = (self.engagement + inverse_rate / settling_time).min(1.0);
        }
        let x = self.engagement;
        x * x * (3.0 - 2.0 * x)
    }

    fn update_strain(&mut self, friction: f32, contact: f32, inverse_rate: f32) {
        // A transverse force tilts both spans. Their added length is
        // quadratic in force and is smaller near a fixed endpoint.
        let span_factor = 4.0 * contact * (1.0 - contact);
        let target = (0.14 * friction * friction * span_factor).min(0.0032);
        self.strain += (target - self.strain) * (180.0 * inverse_rate);
    }

    fn loaded_period(&self, period: f32) -> f32 {
        // Wave speed scales with sqrt(tension); first order is sufficient
        // for the small relative increase in tension in this model.
        period * (1.0 - 0.5 * self.strain)
    }

    fn transfer(&mut self, mismatch: f32, load: f32, inverse_rate: f32) -> f32 {
        let breakaway = load * (1.0 - 0.16 * self.heat);
        let threshold = if self.stuck {
            breakaway
        } else {
            0.72 * breakaway
        };
        let speed = mismatch.abs();
        self.stuck = load > 0.0 && speed <= threshold;

        // A narrow transition represents hair contacts releasing at slightly
        // different loads. Keep hysteresis for recapture.
        let width = 0.045 * breakaway;
        self.slip = if width > 0.0 {
            let x = ((speed - threshold + width) / (2.0 * width)).clamp(0.0, 1.0);
            x * x * (3.0 - 2.0 * x)
        } else {
            1.0
        };
        let sliding = mismatch.signum() * (0.72 * breakaway) / (1.0 + 2.2 * speed);
        let force = if load > 0.0 {
            mismatch + (sliding - mismatch) * self.slip
        } else {
            0.0
        };
        // Work at the sliding junction softens the rosin briefly, then it
        // recovers when the contact sticks or the bow is lifted.
        let work = (9.0 * force.abs() * speed * self.slip).min(1.0);
        let response = if work > self.heat { 280.0 } else { 55.0 };
        self.heat += (work - self.heat) * (response * inverse_rate);
        force
    }

    fn roughness(&mut self, noise: f32, force: f32, mismatch: f32, inverse_rate: f32) -> f32 {
        self.noise_high += (noise - self.noise_high) * (18_000.0 * inverse_rate);
        self.noise_low += (noise - self.noise_low) * (3_200.0 * inverse_rate);
        self.noise_grain += (noise - self.noise_grain) * (780.0 * inverse_rate);
        // Clusters of hairs release together. Keep a brief burst at the start
        // of each slip, rather than raising a constant noise floor.
        self.slip_burst *= 1.0 - 1700.0 * inverse_rate;
        self.slip_burst = self.slip_burst.max(self.slip - self.last_slip);
        self.last_slip = self.slip;
        let speed = mismatch.abs();
        let sliding_work = force.abs() * speed / (0.25 + speed);
        let scrape = 0.20 * self.slip * (self.noise_high - self.noise_low);
        let grain = 0.48 * self.slip_burst * (self.noise_low - self.noise_grain);
        sliding_work * (scrape + grain)
    }
}

/// A first-order all-pass delays low partials more than high partials.
#[derive(Default)]
struct StringDispersion {
    coefficient: Option<f32>,
    memory: f32,
}

impl StringDispersion {
    fn track(&mut self, target: f32, inverse_rate: f32) -> f32 {
        let coefficient = self.coefficient.get_or_insert(target);
        *coefficient += (target - *coefficient) * (240.0 * inverse_rate);
        (1.0 - *coefficient) / (1.0 + *coefficient)
    }

    fn apply(&mut self, sample: f32) -> f32 {
        let coefficient = self.coefficient.unwrap_or_default();
        let output = coefficient * sample + self.memory;
        self.memory = sample - coefficient * output;
        output
    }
}

// A small difference in the two transverse periods lets their partials beat.
const CROSSWISE_PERIOD_RATIO: f32 = 0.994;
const CROSSWISE_COUPLING: f32 = 0.075;

pub(super) struct Waveguide {
    to_bridge: Box<[f32]>,
    to_finger: Box<[f32]>,
    crosswise: Box<[f32]>,
    crosswise_reflection: Reflection,
    mask: usize,
    cursor: usize,
    history: usize,
    bridge: Reflection,
    finger: StringStop,
    internal_loss: Option<f32>,
    contact_scale: Option<f32>,
    twist: StringTwist,
    dispersion: StringDispersion,
    bridge_dc: f32,
    bridge_tilt: f32,
    radiation: f32,
    bow: BowContact,
    pub(super) active: bool,
}

impl Waveguide {
    pub(super) fn new(length: usize) -> Self {
        debug_assert!(length.is_power_of_two());
        Self {
            to_bridge: vec![0.0; length].into_boxed_slice(),
            to_finger: vec![0.0; length].into_boxed_slice(),
            crosswise: vec![0.0; length].into_boxed_slice(),
            crosswise_reflection: Reflection::default(),
            mask: length - 1,
            cursor: 0,
            history: 0,
            bridge: Reflection::default(),
            finger: StringStop::default(),
            internal_loss: None,
            contact_scale: None,
            twist: StringTwist::default(),
            dispersion: StringDispersion::default(),
            bridge_dc: 0.0,
            bridge_tilt: 0.0,
            radiation: 0.0,
            bow: BowContact::default(),
            active: false,
        }
    }

    pub(super) fn start(&mut self, active: bool) {
        // History bounds prevent stale samples on retrigger without clearing the buffers.
        self.history = 0;
        self.crosswise_reflection = Reflection::default();
        self.bridge = Reflection::default();
        self.finger = StringStop::default();
        self.internal_loss = None;
        self.contact_scale = None;
        self.twist = StringTwist::default();
        self.dispersion = StringDispersion::default();
        self.bridge_dc = 0.0;
        self.bridge_tilt = 0.0;
        self.radiation = 0.0;
        self.bow = BowContact::default();
        self.active = active;
    }

    pub(super) fn contact(
        &mut self,
        position: StringPosition,
        contact: f32,
        inverse_rate: f32,
    ) -> f32 {
        let scale = self.contact_scale.get_or_insert(position.contact_scale);
        *scale += (position.contact_scale - *scale) * (240.0 * inverse_rate);
        (contact * *scale).min(0.45)
    }

    pub(super) fn pluck(&mut self, period: f32, position: f32) {
        // Initialize two equal traveling waves from the angular shape of the
        // displaced string. Odd reflection at either end fixes displacement there.
        let shape = |point: f32| {
            let phase = point.rem_euclid(2.0);
            let x = phase.min(2.0 - phase);
            let triangle = (x / position).min((1.0 - x) / (1.0 - position));
            if phase <= 1.0 {
                triangle
            } else {
                -triangle
            }
        };
        self.history = (period.ceil() as usize + 2).min(self.mask);
        for age in 1..=self.history {
            let index = self.cursor.wrapping_sub(age) & self.mask;
            let distance = 2.0 * age as f32 / period;
            self.to_bridge[index] = 0.5 * shape(position - distance);
            self.to_finger[index] = 0.5 * shape(position + distance);
            self.crosswise[index] = 0.0;
        }
        // Interpolation can reach a few samples behind the tap, but never needs
        // the current write slot. It is overwritten by the first render frame.
    }

    #[cfg(test)]
    pub(super) fn bow_engagement(&self) -> f32 {
        self.bow.engagement
    }

    #[cfg(test)]
    pub(super) fn history_frames(&self) -> usize {
        self.history
    }

    fn read(&self, line: &[f32], delay: f32) -> f32 {
        let whole = delay as usize;
        let fraction = delay - whole as f32;
        let tap = |age| {
            if age <= self.history {
                line[self.cursor.wrapping_sub(age) & self.mask]
            } else {
                0.0
            }
        };
        let recent = tap(whole);
        let older = tap(whole + 1);
        if whole < 2 || fraction == 0.0 {
            return recent + fraction * (older - recent);
        }

        // Centered four-point Lagrange interpolation. Near the write head,
        // use two taps so no unread samples from an earlier voice are reused.
        let x = fraction;
        -tap(whole - 1) * x * (x - 1.0) * (x - 2.0) / 6.0
            + recent * (x + 1.0) * (x - 1.0) * (x - 2.0) * 0.5
            - older * (x + 1.0) * x * (x - 2.0) * 0.5
            + tap(whole + 2) * (x + 1.0) * x * (x - 1.0) / 6.0
    }

    /// Center and edges of the hair ribbon see slightly different wave phases.
    fn read_contact(&self, line: &[f32], delay: f32, half_width: f32) -> f32 {
        let center = self.read(line, delay);
        if half_width == 0.0 {
            return center;
        }
        let edges = self.read(line, delay - half_width) + self.read(line, delay + half_width);
        center + 0.075 * (edges - 2.0 * center)
    }

    fn touch_node(&self, wave: f32, line: &[f32], delay: f32, half_period: f32) -> f32 {
        // At a midpoint touch, components that reverse phase after half a
        // trip move the finger and lose energy. The even modes survive.
        0.5 * (wave + self.read(line, delay + half_period))
    }

    fn crosswise_return(&mut self, period: f32, finger_contact: f32) -> f32 {
        let loss = 0.22 + 0.12 * finger_contact;
        let delay = (period * CROSSWISE_PERIOD_RATIO - loss).clamp(2.0, (self.mask - 2) as f32);
        let incoming = self.read(&self.crosswise, delay);
        let retention = 0.978 - 0.026 * finger_contact;
        // This tap represents both ends, so the two reflection signs cancel.
        -self.crosswise_reflection.apply(incoming, loss, retention)
    }

    pub(super) fn sample(
        &mut self,
        period: f32,
        contact: f32,
        bow_velocity: f32,
        pressure: f32,
        brightness: f32,
        inverse_rate: f32,
        noise: f32,
        bridge_return: f32,
        position: StringPosition,
    ) -> f32 {
        // Two-stage low-frequency wander in bow velocity, pressure, and contact point
        // (~1.5 Hz drift + micro texture) so sustained notes evolve organically.
        self.bow.bow_motion += (noise - self.bow.bow_motion) * (85.0 * inverse_rate);
        self.bow.bow_drift += (self.bow.bow_motion - self.bow.bow_drift) * (10.0 * inverse_rate);
        let motion = (1.8 * self.bow.bow_drift + 0.15 * self.bow.bow_motion).clamp(-0.045, 0.045);
        let contact = (contact + 0.18 * self.bow.bow_drift).clamp(0.02, 0.45);
        let played_period = self.bow.loaded_period(period);
        let harmonic = position.octave_harmonic && 3.0 * played_period + 4.0 < self.mask as f32;
        let period = if harmonic {
            2.0 * played_period
        } else {
            played_period
        };
        // Scale per-round-trip loss gently for shorter strings (high notes) so they
        // retain sustain, body weight, and warmth instead of thinning out too fast.
        let length_factor = (period / 110.0).clamp(0.45, 1.0);
        let loss = (0.37 - 0.25 * brightness) * length_factor;
        // The bridge loses more short-wavelength energy than the stopped end.
        let bridge_loss = loss * 1.18;
        let finger_contact = self.finger.track(position.stopped, inverse_rate);
        let internal_loss = self.internal_loss.get_or_insert(position.loss_per_second);
        *internal_loss += (position.loss_per_second - *internal_loss) * (240.0 * inverse_rate);
        let internal_loss = *internal_loss;
        let depth = self.finger.depth.get_or_insert(position.stop_depth);
        *depth += (position.stop_depth - *depth) * (240.0 * inverse_rate);
        let finger_loss = StringStop::loss(loss, finger_contact) * (1.0 + 0.45 * *depth);
        // Extremely short strings still need at least one sample per segment.
        let dispersion_mix = ((period - 20.0) / 24.0).clamp(0.0, 1.0);
        // Shorten the delay by the all-pass low-frequency delay so the
        // fundamental stays close to its target while upper partials shift.
        let dispersion_delay = self.dispersion.track(position.dispersion, inverse_rate);
        let length = period - (bridge_loss + finger_loss + dispersion_delay * dispersion_mix);
        let minimum = (length * 0.35).clamp(1.0, 2.0);
        let bridge_delay = (length * contact).clamp(minimum, length - minimum);
        let finger_delay = length - bridge_delay;
        // The ribbon narrows near an endpoint. Keep both edges within the
        // available delay history and avoid reading the unwritten sample.
        let half_width = (period * (0.004 + 0.010 * pressure.clamp(0.0, 1.0)))
            .min(bridge_delay.min(finger_delay) - 1.0)
            .max(0.0);
        let from_bridge = self.bridge.apply(
            self.read_contact(&self.to_bridge, bridge_delay, half_width)
                * propagation_gain(internal_loss, bridge_delay, inverse_rate),
            bridge_loss,
            0.9982,
        ) + bridge_return;
        let finger_input = self.read_contact(&self.to_finger, finger_delay, half_width);
        let finger_input = if harmonic {
            self.touch_node(finger_input, &self.to_finger, finger_delay, played_period)
        } else {
            finger_input
        };
        let reflected = self.finger.reflect(
            finger_input * propagation_gain(internal_loss, finger_delay, inverse_rate),
            finger_loss,
            finger_contact,
        );
        let dispersed = self.dispersion.apply(reflected);
        let from_finger = reflected + (dispersed - reflected) * dispersion_mix;
        let crosswise = self.crosswise_return(played_period, finger_contact);
        let grip = self.bow.engage(played_period, pressure, inverse_rate);
        let transient = 1.0 - grip;
        // During capture, small changes in hair traction change the timing of
        // stick-slip at the junction. The resulting motion travels in the string.
        let traction = (self.bow.bow_motion * 3.0).clamp(-0.14, 0.14);
        let velocity = bow_velocity * (0.60 + 0.40 * grip) * (1.0 + motion + traction * transient);
        // The bow sees the surface moving both across and around the string.
        let torsion_coupling = 0.28 + 0.48 * contact;
        let mismatch = velocity
            - (from_bridge
                + from_finger
                + torsion_coupling * self.twist.velocity
                + CROSSWISE_COUPLING * crosswise);
        let load = (0.55 * pressure)
            * (0.5 + 3.5 * contact)
            * (0.70 + 0.30 * grip)
            * (1.0 - 0.65 * motion + traction * transient);
        let transfer = self.bow.transfer(mismatch, load, inverse_rate);
        self.bow.update_strain(transfer, contact, inverse_rate);
        self.twist.advance(
            transfer,
            period,
            inverse_rate,
            finger_contact,
            torsion_coupling,
        );
        // Preserve the initial friction sound of short strokes. Reduce the
        // broadband excitation only after a sustained stroke has settled.
        let settled = ((self.history as f32 * inverse_rate - 0.045) * 17.0).clamp(0.0, 1.0);
        let scrape = if settled < 1.0 {
            self.bow.roughness(noise, transfer, mismatch, inverse_rate)
                * (1.0 + 0.8 * transient)
                * (1.0 - settled)
        } else {
            0.0
        };

        let toward_bridge = from_finger + transfer + scrape;
        self.to_finger[self.cursor] = from_bridge + transfer;
        self.to_bridge[self.cursor] = toward_bridge;
        // Force at the bow and motion at the bridge both excite the weak axis.
        self.crosswise[self.cursor] = crosswise + CROSSWISE_COUPLING * (transfer + bridge_return);
        let radiation_delay = bridge_delay * 0.5;
        let at_bridge = if radiation_delay < 1.0 {
            toward_bridge + radiation_delay * (self.read(&self.to_bridge, 1.0) - toward_bridge)
        } else {
            self.read(&self.to_bridge, radiation_delay)
        };
        let at_bridge = if harmonic {
            self.touch_node(at_bridge, &self.to_bridge, radiation_delay, played_period)
        } else {
            at_bridge
        };
        let at_bridge = at_bridge + CROSSWISE_COUPLING * crosswise;
        self.cursor = (self.cursor + 1) & self.mask;
        self.history = (self.history + 1).min(self.mask);

        // Convert sharp velocity pulses into a warmer bridge force tilt across low, mid,
        // and high notes while keeping extreme top-octave fundamentals audible.
        self.bridge_dc += (at_bridge - self.bridge_dc) * (95.0 * inverse_rate);
        let ac = at_bridge - self.bridge_dc;
        self.bridge_tilt +=
            (ac - self.bridge_tilt) * ((3_200.0 + 3_900.0 * brightness) * inverse_rate);
        let tilt_blend = 0.68 * ((played_period - 10.0) / 14.0).clamp(0.0, 1.0);
        let warmed = tilt_blend * self.bridge_tilt + (1.0 - tilt_blend) * ac;
        self.radiation +=
            (warmed - self.radiation) * ((15_000.0 + 14_000.0 * brightness) * inverse_rate);
        self.radiation
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bow_grain_follows_slip_and_needs_friction() {
        let mut bow = BowContact::default();
        let inverse_rate = 1.0 / 48_000.0;
        assert_eq!(bow.roughness(1.0, 0.0, 0.7, inverse_rate), 0.0);
        bow.slip = 1.0;
        let first = bow.roughness(-1.0, 0.2, 0.7, inverse_rate).abs();
        assert!(first > 0.003 && bow.slip_burst == 1.0);
        for _ in 0..192 {
            bow.roughness(0.0, 0.2, 0.7, inverse_rate);
        }
        assert!(bow.slip_burst < 0.01);
        assert_eq!(bow.roughness(1.0, 0.0, 0.7, inverse_rate), 0.0);
    }

    #[test]
    fn bow_force_raises_pitch_briefly_and_releases_smoothly() {
        for rate in [44_100_f32, 48_000.0, 96_000.0] {
            let mut bow = BowContact::default();
            let mut near_bridge = BowContact::default();
            bow.update_strain(0.14, 0.30, rate.recip());
            assert!(bow.loaded_period(100.0) > 99.999);
            for _ in 0..(rate * 0.025) as usize {
                bow.update_strain(0.14, 0.30, rate.recip());
                near_bridge.update_strain(-0.14, 0.04, rate.recip());
            }
            let loaded = bow.loaded_period(100.0);
            assert!(loaded < 99.90 && loaded > 99.83);
            assert!(loaded < near_bridge.loaded_period(100.0));
            for _ in 0..(rate * 0.05) as usize {
                bow.update_strain(0.0, 0.30, rate.recip());
            }
            assert!(bow.loaded_period(100.0) > 99.999);
        }
    }

    #[test]
    fn stiffer_string_has_more_dispersion_and_tracks_legato_without_reset() {
        let bass = StringPosition::for_note(36).dispersion;
        let treble = StringPosition::for_note(76).dispersion;
        let rate = 48_000_f32;
        let mut filter = StringDispersion::default();
        let bass_delay = filter.track(bass, rate.recip());
        let mut treble_filter = StringDispersion::default();
        let treble_delay = treble_filter.track(treble, rate.recip());
        // The delay difference between zero frequency and Nyquist increases
        // with stiffness. The all-pass still has unit gain at both ends.
        let measure = |mut filter: StringDispersion| {
            let mut dc = 0.0;
            let mut nyquist = 0.0;
            let mut dc_delay = 0.0;
            for frame in 0..32 {
                let sample = filter.apply(if frame == 0 { 1.0 } else { 0.0 });
                dc += sample;
                nyquist += if frame % 2 == 0 { sample } else { -sample };
                dc_delay += frame as f32 * sample;
            }
            assert!((dc - 1.0).abs() < 1e-6 && (nyquist + 1.0).abs() < 1e-6);
            dc_delay
        };
        assert!(bass_delay > treble_delay);
        assert!((measure(treble_filter) - treble_delay).abs() < 1e-6);
        filter.apply(1.0);
        let transitioning = filter.track(treble, rate.recip());
        assert!(transitioning < bass_delay && transitioning > treble_delay);
        assert!(filter.apply(0.0) > 0.9);
    }

    #[test]
    fn fingering_prefers_the_requested_string_or_position() {
        let open = StringPosition::select(62, 3, 0);
        let stopped = StringPosition::select(62, 2, 0);
        assert_eq!((open.index, stopped.index), (2, 1));
        assert!(!open.stopped && stopped.stopped);
        assert!(stopped.loss_per_second > open.loss_per_second);
        assert_eq!(StringPosition::select(62, 0, 7).index, stopped.index);
        assert_eq!(StringPosition::select(62, 4, 0).index, open.index);
        let mut guide = Waveguide::new(512);
        assert_eq!(guide.contact(open, 0.1, 1.0 / 48_000.0), 0.1);
        let moving = guide.contact(stopped, 0.1, 1.0 / 48_000.0);
        assert!(moving > 0.1 && moving < 0.101);
    }

    #[test]
    fn propagation_loss_follows_travel_time_and_string_gauge() {
        let thick = StringPosition::for_note(36);
        let thin = StringPosition::for_note(76);
        assert!(!thick.stopped && !thin.stopped && StringPosition::for_note(77).stopped);
        let short = propagation_gain(thick.loss_per_second, 240.0, 1.0 / 48_000.0);
        let long = propagation_gain(thick.loss_per_second, 480.0, 1.0 / 48_000.0);
        let lighter = propagation_gain(thin.loss_per_second, 480.0, 1.0 / 48_000.0);
        assert!(long < short && long < lighter && lighter < 1.0);
        assert_eq!(
            long,
            propagation_gain(thick.loss_per_second, 960.0, 1.0 / 96_000.0)
        );
    }

    #[test]
    fn bow_ribbon_averages_short_wavelengths_without_changing_constant_motion() {
        let mut guide = Waveguide::new(64);
        guide.history = 50;
        let mut line = [1.0; 64];
        assert_eq!(guide.read_contact(&line, 8.0, 1.0), 1.0);
        line[guide.cursor.wrapping_sub(7) & guide.mask] = -1.0;
        line[guide.cursor.wrapping_sub(9) & guide.mask] = -1.0;
        assert_eq!(guide.read_contact(&line, 8.0, 0.0), 1.0);
        assert!((guide.read_contact(&line, 8.0, 1.0) - 0.7).abs() < 1e-6);
    }

    #[test]
    fn crosswise_wave_returns_late_and_does_not_leak_into_a_new_note() {
        let mut guide = Waveguide::new(512);
        let period = 120.0;
        for frame in 0..116 {
            let bridge_return = if frame == 0 { 1.0 } else { 0.0 };
            guide.sample(
                period,
                0.1,
                0.0,
                0.0,
                0.5,
                1.0 / 48_000.0,
                0.0,
                bridge_return,
                StringPosition::for_note(62),
            );
        }
        assert_eq!(guide.crosswise_return(period, 0.0), 0.0);
        let mut peak = 0.0_f32;
        for _ in 0..16 {
            guide.sample(
                period,
                0.1,
                0.0,
                0.0,
                0.5,
                1.0 / 48_000.0,
                0.0,
                0.0,
                StringPosition::for_note(62),
            );
            let last = guide.cursor.wrapping_sub(1) & guide.mask;
            peak = peak.max(guide.crosswise[last].abs());
        }
        assert!(peak > 0.04);
        guide.start(true);
        for _ in 0..145 {
            assert_eq!(
                guide.sample(
                    period,
                    0.1,
                    0.0,
                    0.0,
                    0.5,
                    1.0 / 48_000.0,
                    0.0,
                    0.0,
                    StringPosition::for_note(62)
                ),
                0.0,
            );
        }
    }

    #[test]
    fn torsion_oscillates_and_the_fingertip_damps_it_faster() {
        for rate in [44_100_f32, 48_000.0, 96_000.0] {
            let measure = |pitch: f32, contact| {
                let mut twist = StringTwist::default();
                let mut crossings = 0;
                let mut tail_energy = 0.0;
                for frame in 0..(rate * 0.014) as usize {
                    let previous = twist.velocity;
                    let impulse = if frame == 0 { 1.0 } else { 0.0 };
                    twist.advance(impulse, rate / pitch, rate.recip(), contact, 0.4);
                    if previous > 0.0 && twist.velocity <= 0.0 {
                        crossings += 1;
                    }
                    if frame >= (rate * 0.008) as usize {
                        tail_energy += twist.velocity.powi(2);
                    }
                }
                (crossings, tail_energy)
            };
            let (low, open_tail) = measure(220.0, 0.0);
            let (high, _) = measure(440.0, 0.0);
            let (_, stopped_tail) = measure(220.0, 1.0);
            assert!(low > 5 && high > low * 3 / 2);
            assert!(open_tail > stopped_tail * 4.0);
        }
    }

    #[test]
    fn bow_capture_takes_longer_with_low_pitch_or_light_pressure() {
        for rate in [44_100_f32, 48_000.0, 96_000.0] {
            let capture_time = |pitch, pressure| {
                let mut bow = BowContact::default();
                let mut frames = 0;
                while bow.engagement < 1.0 && frames < rate as usize {
                    bow.engage(rate / pitch, pressure, rate.recip());
                    frames += 1;
                }
                frames as f32 / rate
            };
            let high = capture_time(440.0, 0.8);
            let low = capture_time(110.0, 0.8);
            let light = capture_time(110.0, 0.2);
            assert!(high > 0.015 && low > high * 1.8);
            assert!(light > low * 1.2 && light < 0.070);
        }
    }

    #[test]
    fn fingerboard_absorbs_more_energy_and_transitions_without_resetting_reflection() {
        for rate in [44_100_f32, 48_000.0, 96_000.0] {
            let mut stop = StringStop::default();
            let nut = stop.track(false, rate.recip());
            let reflected = stop.reflect(1.0, StringStop::loss(0.2, nut), nut);
            let contact = stop.track(true, rate.recip());
            assert!(contact > 0.0 && contact < 0.01);
            assert!(stop.reflect(0.0, StringStop::loss(0.2, contact), contact) < -0.1);
            let stopped =
                (0..(rate * 0.05) as usize).fold(contact, |_, _| stop.track(true, rate.recip()));
            assert!(stopped > 0.999);
            let finger = stop.reflect(1.0, StringStop::loss(0.2, stopped), stopped);
            assert!(finger.abs() < reflected.abs());
        }
    }

    #[test]
    fn moving_bridge_launches_a_reflected_wave_with_the_bow_lifted() {
        let mut guide = Waveguide::new(512);
        let mut stationary = Waveguide::new(512);
        let mut peak = 0.0_f32;
        for frame in 0..300 {
            let returned = if frame == 0 { 0.01 } else { 0.0 };
            peak = peak.max(
                guide
                    .sample(
                        100.0,
                        0.1,
                        0.0,
                        0.0,
                        0.5,
                        1.0 / 48_000.0,
                        0.0,
                        returned,
                        StringPosition::for_note(63),
                    )
                    .abs(),
            );
            assert_eq!(
                stationary.sample(
                    100.0,
                    0.1,
                    0.0,
                    0.0,
                    0.5,
                    1.0 / 48_000.0,
                    0.0,
                    0.0,
                    StringPosition::for_note(63)
                ),
                0.0
            );
        }
        assert!(peak > 0.0001);
    }

    #[test]
    fn cubic_read_reproduces_a_polynomial_without_using_stale_taps() {
        let mut guide = Waveguide::new(16);
        guide.history = 8;
        for age in 1..=8_usize {
            guide.to_bridge[16 - age] = (age as f32 / 8.0).powi(3);
        }
        for delay in [2.25_f32, 3.5, 5.75, 6.0] {
            assert!((guide.read(&guide.to_bridge, delay) - (delay / 8.0).powi(3)).abs() < 1e-6);
        }
        guide.start(true);
        assert_eq!(guide.read(&guide.to_bridge, 3.5), 0.0);
    }

    #[test]
    fn repeated_sliding_softens_contact_and_lifting_bow_restores_it() {
        let mut bow = BowContact::default();
        let inverse_rate = 1.0 / 48_000.0;
        let cold = bow.transfer(0.8, 0.25, inverse_rate);
        for _ in 0..2400 {
            bow.transfer(0.8, 0.25, inverse_rate);
        }
        assert!(bow.transfer(0.8, 0.25, inverse_rate) < cold * 0.95);
        for _ in 0..4800 {
            assert_eq!(bow.transfer(0.8, 0.0, inverse_rate), 0.0);
            assert_eq!(bow.roughness(1.0, 0.0, 0.8, inverse_rate), 0.0);
        }
        assert!((bow.transfer(0.8, 0.25, inverse_rate) - cold).abs() < 0.001);
    }
}
