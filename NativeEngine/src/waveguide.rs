//! Two-segment bowed string with a nonlinear bow junction.

#[derive(Default)]
struct Reflection {
    previous: f32,
}

impl Reflection {
    fn apply(&mut self, incoming: f32, loss: f32) -> f32 {
        let filtered = incoming + (self.previous - incoming) * loss;
        self.previous = incoming;
        -0.996 * filtered
    }
}

/// A reduced rosin model with memory of recent sliding work and hair roughness.
#[derive(Default)]
struct BowContact {
    stuck: bool,
    heat: f32,
    noise_low: f32,
    noise_high: f32,
}

impl BowContact {
    fn transfer(&mut self, mismatch: f32, load: f32, inverse_rate: f32) -> f32 {
        let breakaway = load * (1.0 - 0.16 * self.heat);
        let threshold = if self.stuck {
            breakaway
        } else {
            0.72 * breakaway
        };
        let speed = mismatch.abs();
        self.stuck = load > 0.0 && speed <= threshold;

        let force = if self.stuck {
            mismatch
        } else {
            mismatch.signum() * (0.72 * breakaway) / (1.0 + 2.2 * speed)
        };
        // Work at the sliding junction softens the rosin briefly, then it
        // recovers when the contact sticks or the bow is lifted.
        let work = if self.stuck {
            0.0
        } else {
            (9.0 * force.abs() * speed).min(1.0)
        };
        let response = if work > self.heat { 280.0 } else { 55.0 };
        self.heat += (work - self.heat) * (response * inverse_rate);
        force
    }

    fn roughness(&mut self, noise: f32, force: f32, mismatch: f32, inverse_rate: f32) -> f32 {
        self.noise_high += (noise - self.noise_high) * (24_000.0 * inverse_rate);
        self.noise_low += (noise - self.noise_low) * (5_500.0 * inverse_rate);
        if self.stuck {
            0.0
        } else {
            let slip = mismatch.abs();
            0.32 * force.abs() * slip / (0.25 + slip) * (self.noise_high - self.noise_low)
        }
    }
}

pub(super) struct Waveguide {
    to_bridge: Box<[f32]>,
    to_finger: Box<[f32]>,
    mask: usize,
    cursor: usize,
    history: usize,
    bridge: Reflection,
    finger: Reflection,
    bridge_dc: f32,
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
            mask: length - 1,
            cursor: 0,
            history: 0,
            bridge: Reflection::default(),
            finger: Reflection::default(),
            bridge_dc: 0.0,
            radiation: 0.0,
            bow: BowContact::default(),
            active: false,
        }
    }

    pub(super) fn start(&mut self, active: bool) {
        // History bounds prevent stale samples on retrigger without clearing the buffers.
        self.history = 0;
        self.bridge = Reflection::default();
        self.finger = Reflection::default();
        self.bridge_dc = 0.0;
        self.radiation = 0.0;
        self.bow = BowContact::default();
        self.active = active;
    }

    #[cfg(test)]
    pub(super) fn history_frames(&self) -> usize {
        self.history
    }

    fn read(&self, line: &[f32], delay: f32) -> f32 {
        let whole = delay as usize;
        let fraction = delay - whole as f32;
        let index = self.cursor.wrapping_sub(whole);
        let recent = if whole <= self.history {
            line[index & self.mask]
        } else {
            0.0
        };
        let older = if whole < self.history {
            line[index.wrapping_sub(1) & self.mask]
        } else {
            0.0
        };
        recent + fraction * (older - recent)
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
    ) -> f32 {
        // The two round-trip delays add up to one period. Compensate the
        // low-frequency delay of the two reflection filters.
        let loss = 0.39 - 0.27 * brightness;
        // The bridge loses more short-wavelength energy than the stopped end.
        let bridge_loss = loss * 1.18;
        let finger_loss = loss * 0.82;
        let length = period - (bridge_loss + finger_loss);
        let minimum = (length * 0.35).clamp(1.0, 2.0);
        let bridge_delay = (length * contact).clamp(minimum, length - minimum);
        let finger_delay = length - bridge_delay;
        let from_bridge = self
            .bridge
            .apply(self.read(&self.to_bridge, bridge_delay), bridge_loss);
        let from_finger = self
            .finger
            .apply(self.read(&self.to_finger, finger_delay), finger_loss);
        let mismatch = bow_velocity - (from_bridge + from_finger);

        let load = (0.55 * pressure) * (0.5 + 3.5 * contact);
        let transfer = self.bow.transfer(mismatch, load, inverse_rate);
        let scrape = self.bow.roughness(noise, transfer, mismatch, inverse_rate);

        let toward_bridge = from_finger + transfer;
        self.to_finger[self.cursor] = from_bridge + transfer;
        self.to_bridge[self.cursor] = toward_bridge;
        let radiation_delay = bridge_delay * 0.5;
        let at_bridge = if radiation_delay < 1.0 {
            toward_bridge + radiation_delay * (self.read(&self.to_bridge, 1.0) - toward_bridge)
        } else {
            self.read(&self.to_bridge, radiation_delay)
        };
        self.cursor = (self.cursor + 1) & self.mask;
        self.history = (self.history + 1).min(self.mask);

        self.bridge_dc += (at_bridge - self.bridge_dc) * (170.0 * inverse_rate);
        self.radiation += (at_bridge - self.bridge_dc - self.radiation)
            * ((16_000.0 + 14_000.0 * brightness) * inverse_rate);
        self.radiation + scrape
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
