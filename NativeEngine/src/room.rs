//! Stereo early reflections and an eight-line feedback delay network.
use super::smoothing;

const TIMES: [f32; 8] = [
    0.0271, 0.0337, 0.0397, 0.0439, 0.0499, 0.0533, 0.0593, 0.0677,
];
const STEREO: [f32; 8] = [1.0, -1.0, -1.0, 1.0, -1.0, 1.0, 1.0, -1.0];

pub(super) struct Room {
    lines: [RoomLine; 8],
    diffusers: [[Delay; 3]; 2],
    damping: f32,
    wet_damping: f32,
    wet_color: [[f32; 2]; 2],
}

impl Room {
    pub(super) fn new(rate: f32) -> Self {
        Self {
            lines: std::array::from_fn(|i| RoomLine::new(rate, TIMES[i], i)),
            diffusers: [[0.0031, 0.0067, 0.0109], [0.0043, 0.0079, 0.0117]]
                .map(|times| times.map(|seconds| Delay::new((rate * seconds).round() as usize))),
            damping: smoothing(rate, 0.00013),
            wet_damping: smoothing(rate, 1.0 / (std::f32::consts::TAU * 3_200.0)),
            wet_color: [[0.0; 2]; 2],
        }
    }

    pub(super) fn clear(&mut self) {
        self.wet_color = [[0.0; 2]; 2];
        for line in &mut self.lines {
            line.delay.clear();
            line.filtered = 0.0;
            line.phase = line.initial_phase;
        }
        for delay in self.diffusers.iter_mut().flatten() {
            delay.clear();
        }
    }

    pub(super) fn render(&mut self, dry: [f32; 2], reverb: f32) -> [f32; 2] {
        let mut early = [0.0; 2];
        let diffuse = std::array::from_fn::<_, 2, _>(|side| {
            let mut sample = dry[side];
            for (i, (delay, gain)) in self.diffusers[side]
                .iter_mut()
                .zip([0.58, -0.53, 0.49])
                .enumerate()
            {
                let delayed = delay.samples[delay.index];
                let output = delayed - gain * sample;
                delay.push(sample + gain * output);
                early[side] += [0.28, 0.17, 0.12][i] * delayed;
                sample = output;
            }
            sample
        });
        let taps = self.lines.each_mut().map(|line| line.tap(self.damping));
        let mut feedback = taps;
        hadamard(&mut feedback);

        let mid = (diffuse[0] + diffuse[1]) * 0.20;
        let side = (diffuse[0] - diffuse[1]) * 0.20;
        let mut wet = early;
        for (i, line) in self.lines.iter_mut().enumerate() {
            let sign = STEREO[i];
            let center_sign = if i & 2 == 0 { 1.0 } else { -1.0 };
            line.delay
                .push(mid * center_sign + side * sign + feedback[i] * line.feedback_gain);
            wet[0] += taps[i] * (center_sign + sign) * 0.20;
            wet[1] += taps[i] * (center_sign - sign) * 0.20;
        }
        // Air and room surfaces absorb high frequencies in the reflections.
        // Damping the wet output also colors the early taps, which bypass the FDN damping.
        std::array::from_fn(|channel| {
            let [first, second] = &mut self.wet_color[channel];
            *first += self.wet_damping * (wet[channel] - *first);
            *second += self.wet_damping * (*first - *second);
            dry[channel] + (0.20 * wet[channel] + 0.80 * *second) * reverb * 0.46
        })
    }
}

fn hadamard(values: &mut [f32; 8]) {
    for span in [1, 2, 4] {
        for pair in values.chunks_exact_mut(span * 2) {
            let (a, b) = pair.split_at_mut(span);
            for (a, b) in a.iter_mut().zip(b) {
                let (x, y) = (*a, *b);
                *a = x + y;
                *b = x - y;
            }
        }
    }
    for value in values {
        *value *= 0.35355338;
    }
}

struct RoomLine {
    delay: Delay,
    samples: f32,
    depth: f32,
    phase: f32,
    initial_phase: f32,
    phase_step: f32,
    filtered: f32,
    feedback_gain: f32,
}

impl RoomLine {
    fn new(rate: f32, time: f32, index: usize) -> Self {
        let samples = (rate * time).round();
        let depth = rate * 0.00012;
        let initial_phase = index as f32 / 8.0;
        Self {
            delay: Delay::new((samples + depth).ceil() as usize + 2),
            samples,
            depth,
            phase: initial_phase,
            initial_phase,
            phase_step: (0.21 + 0.043 * index as f32) / rate,
            filtered: 0.0,
            feedback_gain: (0.001_f32).powf(time / 0.95),
        }
    }

    fn tap(&mut self, damping: f32) -> f32 {
        let triangle = 1.0 - 4.0 * (self.phase - 0.5).abs();
        self.phase += self.phase_step;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
        }
        let offset = self.samples + self.depth * triangle;
        let whole = offset as usize;
        let fraction = offset - whole as f32;
        let len = self.delay.samples.len();
        let index = (self.delay.index + len - whole) % len;
        let older = (index + len - 1) % len;
        let recent = self.delay.samples[index];
        let tap = recent + fraction * (self.delay.samples[older] - recent);
        self.filtered += (tap - self.filtered) * damping;
        self.filtered
    }
}

struct Delay {
    samples: Vec<f32>,
    index: usize,
}

impl Delay {
    fn new(samples: usize) -> Self {
        Self {
            samples: vec![0.0; samples],
            index: 0,
        }
    }

    fn push(&mut self, sample: f32) {
        self.samples[self.index] = sample;
        self.index += 1;
        if self.index == self.samples.len() {
            self.index = 0;
        }
    }

    fn clear(&mut self) {
        self.samples.fill(0.0);
        self.index = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reflections_absorb_more_high_frequency_energy() {
        for rate in [44_100_f32, 48_000.0, 96_000.0] {
            let wet_energy = |frequency: f32| {
                let mut room = Room::new(rate);
                let mut energy = 0.0;
                for frame in 0..(0.25 * rate) as usize {
                    let phase = std::f32::consts::TAU * frequency * frame as f32 / rate;
                    let dry = phase.sin();
                    let output = room.render([dry, dry], 0.8);
                    if frame >= (0.1 * rate) as usize {
                        energy += output
                            .iter()
                            .map(|sample| (sample - dry).powi(2))
                            .sum::<f32>();
                    }
                }
                energy
            };
            assert!(wet_energy(800.0) > 6.0 * wet_energy(8_000.0));
        }
    }

    #[test]
    fn room_has_early_reflections_a_decaying_tail_and_exact_bypass() {
        for rate in [44_100., 48_000., 96_000.] {
            let mut room = Room::new(rate);
            assert_eq!(room.render([0.125, -0.25], 0.0), [0.125, -0.25]);
            room.clear();
            let mut early = 0.0_f32;
            let mut tail = 0.0_f32;
            let mut late = 0.0_f32;
            for i in 0..(rate * 1.2) as usize {
                let [left, right] = room.render([if i == 0 { 1.0 } else { 0.0 }, 0.0], 1.0);
                let time = i as f32 / rate;
                let energy = left * left + right * right;
                assert!(energy.is_finite());
                if (0.002..0.025).contains(&time) {
                    early += energy;
                }
                if (0.15..0.25).contains(&time) {
                    tail += energy;
                }
                if (0.95..1.1).contains(&time) {
                    late += energy;
                }
            }
            assert!(early > 0.001 && tail > 1e-7 && late < tail * 0.01);
            room.clear();
            assert_eq!(room.render([0.0; 2], 1.0), [0.0; 2]);
        }
    }
}
