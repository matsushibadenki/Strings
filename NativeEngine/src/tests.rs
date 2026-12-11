use super::*;

#[test]
fn legato_retunes_the_live_voice_and_returns_to_the_previous_key() {
    let mut dsp = StringsDSP::new(48_000.0);
    dsp.waveguide_enabled = false;
    dsp.set_legato(true);
    dsp.note_on(60, 0.75, false);
    for _ in 0..4800 {
        dsp.render_frame();
    }
    let slot = dsp.legato_voice.unwrap();
    let original = dsp.voices[slot];
    dsp.note_on(64, 0.75, false);
    let voice = dsp.voices[slot];
    assert_eq!(dsp.voices.iter().filter(|v| v.active()).count(), 1);
    assert_eq!(voice.age, original.age);
    assert_eq!(voice.phase, original.phase);
    assert_eq!(voice.level, original.level);
    assert_eq!(voice.frequency, original.frequency);
    for _ in 0..768 {
        dsp.render_frame();
    }
    assert_eq!(dsp.voices[slot].frequency, note_frequency(64));

    dsp.note_off(64);
    assert_eq!(dsp.voices[slot].note, 60);
    assert!(dsp.voices[slot].gate == Gate::Held);
    dsp.note_off(60);
    assert!(dsp.legato_voice.is_none());
    dsp.note_on(67, 0.7, false);
    let fresh = dsp.voices[dsp.legato_voice.unwrap()];
    assert_eq!(fresh.age, 0.0);
}

#[test]
fn legato_harmonics_follow_instantaneous_pitch_even_when_redirected() {
    let rate = 48_000.0;
    let mut dsp = StringsDSP::new(f64::from(rate));
    dsp.waveguide_enabled = false;
    dsp.set_legato(true);
    dsp.note_on(48, 0.8, false);
    for _ in 0..4800 {
        dsp.render_frame();
    }
    let slot = dsp.legato_voice.unwrap();
    let start = dsp.voices[slot];
    dsp.note_on(79, 0.65, false);
    assert_eq!(dsp.voices[slot].weights, start.weights);
    for _ in 0..384 {
        dsp.render_frame();
    }
    let midpoint = dsp.voices[slot];
    assert_ne!(midpoint.weights[4], start.weights[4]);
    assert!(midpoint.age > start.age && midpoint.level >= start.level);
    let expected = Voice::new(79, 0.8, Articulation::Bowed, rate, 0.0);
    assert_ne!(midpoint.weights[4], expected.weights[4]);

    dsp.note_on(60, 0.7, false);
    assert_eq!(dsp.voices[slot].weights, midpoint.weights);
    assert_eq!(dsp.voices[slot].phase, midpoint.phase);
    assert_eq!(dsp.voices[slot].level, midpoint.level);
    for _ in 0..768 {
        dsp.render_frame();
    }
    let expected = Voice::new(60, 0.8, Articulation::Bowed, rate, 0.0);
    assert_eq!(dsp.voices[slot].weights, expected.weights);
    assert_eq!(dsp.voices.iter().filter(|voice| voice.active()).count(), 1);
}

#[test]
fn a_partial_fades_before_crossing_the_band_limit() {
    let rate = 44_100.0;
    let mut voice = Voice::new(96, 0.8, Articulation::Bowed, rate, 0.0);
    voice.frequency = 0.4599 * rate / 4.0;
    voice.update_harmonics(rate);
    assert_eq!(voice.partials, 4);
    assert!(voice.last_partial_gain < 0.0001);

    voice.frequency = 0.4601 * rate / 4.0;
    voice.update_harmonics(rate);
    assert_eq!(voice.partials, 3);
    assert_eq!(voice.last_partial_gain, 1.0);
}

#[test]
fn legato_requires_overlap_and_pizzicato_keeps_independent_voices() {
    let mut dsp = StringsDSP::new(48_000.0);
    dsp.set_legato(true);
    dsp.sustain(1.0);
    dsp.note_on(60, 0.7, false);
    dsp.note_off(60);
    dsp.note_on(64, 0.7, false);
    assert_eq!(dsp.voices.iter().filter(|v| v.active()).count(), 2);
    dsp.note_on(67, 0.7, true);
    dsp.note_on(69, 0.7, true);
    assert_eq!(dsp.voices.iter().filter(|v| v.active()).count(), 4);
    dsp.all_off();
    assert!(dsp.legato_voice.is_none());
    assert_eq!(dsp.legato_count, 0);
}

#[test]
fn spiccato_velocity_changes_attack_and_duration_while_the_key_is_held() {
    for rate in [44_100, 48_000, 96_000] {
        let measure = |velocity| {
            let mut dsp = StringsDSP::new(f64::from(rate));
            dsp.set_legato(true);
            dsp.set_spiccato(true);
            dsp.reverb = 0.0;
            dsp.reverb_target = 0.0;
            dsp.note_on(62, velocity, false);
            assert!(dsp.legato_voice.is_none());
            let peaks: [f32; 60] = std::array::from_fn(|_| {
                (0..rate / 200)
                    .map(|_| dsp.render_frame()[0].abs())
                    .fold(0.0, f32::max)
            });
            assert!(dsp.voices.iter().all(|voice| !voice.active()));
            let attack = peaks[..6].iter().copied().fold(0.0, f32::max);
            let duration = peaks
                .iter()
                .rposition(|peak| *peak > attack * 0.05)
                .unwrap();
            (attack, duration)
        };
        let (soft_attack, soft_duration) = measure(0.25);
        let (strong_attack, strong_duration) = measure(0.9);
        assert!(
            soft_attack > 0.01 && strong_attack > 1.8 * soft_attack,
            "{rate}: {soft_attack} {strong_attack}"
        );
        assert!(
            strong_duration > soft_duration + 4,
            "{rate}: {soft_duration} {strong_duration}"
        );
    }
}

#[test]
fn releasing_a_spiccato_note_without_sustain_cuts_it_short() {
    let mut dsp = StringsDSP::new(48_000.0);
    dsp.set_spiccato(true);
    dsp.note_on(62, 0.95, false);
    for _ in 0..480 {
        dsp.render_frame();
    }
    dsp.note_off(62);
    assert!(dsp.voices[0].gate == Gate::Released);
    for _ in 0..4800 {
        dsp.render_frame();
    }
    assert!(!dsp.voices[0].active());
}

#[test]
fn waveguide_responds_to_pressure_speed_and_contact() {
    let render = |pressure, speed, contact| {
        let mut dsp = StringsDSP::new(48_000.0);
        dsp.waveguide_enabled = true;
        dsp.performance[4] = pressure;
        dsp.performance_targets[4] = pressure;
        dsp.performance[10] = speed;
        dsp.performance_targets[10] = speed;
        dsp.bow_position = contact;
        dsp.bow_target = contact;
        dsp.note_on(62, 0.8, false);
        (0..12_000)
            .map(|_| dsp.render_frame()[0])
            .collect::<Vec<_>>()
    };
    let reference = render(0.5, 0.5, 0.75);
    assert!(reference.iter().any(|x| x.abs() > 0.04));
    for (pressure, speed, contact) in [(0.25, 0.5, 0.75), (0.5, 0.8, 0.75), (0.5, 0.5, 0.2)] {
        let comparison = render(pressure, speed, contact);
        let difference = reference
            .iter()
            .zip(comparison)
            .map(|(a, b)| (a - b).abs())
            .sum::<f32>();
        assert!(difference > 1.0);
    }
    for silent in [render(0.0, 0.5, 0.75), render(0.5, 0.0, 0.75)] {
        assert!(silent.into_iter().all(|sample| sample == 0.0));
    }
}

#[test]
fn a_held_bow_stroke_ends_and_the_next_press_starts_a_new_stroke() {
    let rate = 48_000.0;
    for waveguide in [false, true] {
        for pedal in [false, true] {
            let mut dsp = StringsDSP::new(rate);
            dsp.waveguide_enabled = waveguide;
            dsp.set_legato(true);
            dsp.sustain(if pedal { 1.0 } else { 0.0 });
            dsp.note_on(48, 0.8, false);
            let slot = dsp.legato_voice.unwrap();
            for _ in 0..4800 {
                dsp.render_frame();
            }
            if pedal {
                dsp.note_off(48);
                assert!(dsp.voices[slot].gate == Gate::Pedal);
            }
            dsp.voices[slot].age = BOW_STROKE_SECONDS;
            dsp.render_frame();
            assert!(dsp.voices[slot].gate == Gate::Released);
            assert!(dsp.legato_voice.is_none() && dsp.legato_count == 0);
            for _ in 0..12_000 {
                dsp.render_frame();
            }
            assert!(!dsp.voices[slot].active());
            dsp.note_on(48, 0.8, false);
            assert_eq!(dsp.voices[dsp.legato_voice.unwrap()].age, 0.0);
        }
    }
}

#[test]
fn waveguide_attack_level_settles_before_the_bow_captures_the_low_string() {
    for rate in [44_100_f32, 48_000.0, 96_000.0] {
        let mut physical = StringsDSP::new(f64::from(rate));
        let mut additive = StringsDSP::new(f64::from(rate));
        additive.waveguide_enabled = false;
        for instrument in [&mut physical, &mut additive] {
            instrument.note_on(45, 0.65, false);
            for _ in 0..(rate * 0.012) as usize {
                instrument.render_frame();
            }
        }
        assert!(physical.voices[0].level > 0.98 * physical.voices[0].peak);
        assert!(physical.waveguides[0].bow_engagement() < 0.5);
        assert!(additive.voices[0].level < 0.4 * additive.voices[0].peak);
    }
}

#[test]
fn waveguide_legato_keeps_existing_waves_and_bow_state() {
    let rate = 48_000.0;
    let mut dsp = StringsDSP::new(rate);
    dsp.waveguide_enabled = true;
    dsp.set_legato(true);
    dsp.note_on(55, 0.8, false);
    for _ in 0..4800 {
        dsp.render_frame();
    }
    let slot = dsp.legato_voice.unwrap();
    let original = dsp.voices[slot];
    let history = dsp.waveguides[slot].history_frames();
    assert!(history > 0);
    assert_eq!(dsp.waveguides[slot].bow_engagement(), 1.0);

    dsp.note_on(64, 0.5, false);
    assert_eq!(dsp.legato_voice, Some(slot));
    assert_eq!(dsp.waveguides[slot].history_frames(), history);
    assert_eq!(dsp.voices[slot].age, original.age);
    assert_eq!(dsp.voices[slot].level, original.level);
    assert_eq!(dsp.voices[slot].impact, original.impact);
    let mut transition_peak = 0.0_f32;
    for _ in 0..384 {
        transition_peak = transition_peak.max(dsp.render_frame()[0].abs());
    }
    assert!(transition_peak > 0.01);
    assert_eq!(dsp.waveguides[slot].bow_engagement(), 1.0);
    assert!(dsp.voices[slot].frequency > original.frequency);
    assert!(dsp.voices[slot].frequency < note_frequency(64));
    assert!(dsp.waveguides[slot].history_frames() > history);
    for _ in 0..384 {
        dsp.render_frame();
    }
    assert_eq!(dsp.voices[slot].frequency, note_frequency(64));

    let history = dsp.waveguides[slot].history_frames();
    dsp.note_off(64);
    assert_eq!(dsp.waveguides[slot].history_frames(), history);
    assert_eq!(dsp.voices[slot].note, 55);
    for _ in 0..768 {
        dsp.render_frame();
    }
    assert_eq!(dsp.voices[slot].frequency, original.frequency);

    dsp.note_off(55);
    dsp.note_on(67, 0.8, false);
    let next = dsp.legato_voice.unwrap();
    assert_eq!(dsp.waveguides[next].history_frames(), 0);
    assert_eq!(dsp.voices[next].age, 0.0);
    assert_eq!(dsp.waveguides[next].bow_engagement(), 0.0);
}

#[test]
fn tremolo_reverses_the_bow_without_retriggering_the_string() {
    for rate in [44_100_f32, 48_000.0, 96_000.0] {
        let mut motion = Voice::new(62, 0.8, Articulation::Bowed, rate, 0.0);
        let (mut positive, mut negative) = (false, false);
        for _ in 0..(rate * 0.18) as usize {
            let stroke = motion.tremolo_stroke(0.5, rate.recip());
            positive |= stroke > 0.95;
            negative |= stroke < -0.95;
        }
        assert!(positive && negative);

        let mut dsp = StringsDSP::new(f64::from(rate));
        dsp.set_legato(true);
        dsp.set_tremolo(true);
        dsp.note_on(62, 0.8, false);
        assert!(dsp.voices[0].tremolo && dsp.legato_voice.is_none());
        let mut difference = 0.0_f32;
        let mut regular = StringsDSP::new(f64::from(rate));
        regular.note_on(62, 0.8, false);
        for _ in 0..(rate * 0.28) as usize {
            let sample = dsp.render_frame()[0];
            assert!(sample.is_finite());
            difference += (sample - regular.render_frame()[0]).abs();
        }
        assert!(difference > 1.0 && dsp.waveguides[0].bow_engagement() == 1.0);
        dsp.note_off(62);
        for _ in 0..(rate * 0.2) as usize {
            dsp.render_frame();
        }
        assert!(!dsp.voices[0].active());
    }
}

#[test]
fn bowed_octave_harmonic_keeps_the_requested_pitch() {
    for rate in [44_100_f32, 48_000.0, 96_000.0] {
        let mut dsp = StringsDSP::new(f64::from(rate));
        dsp.reverb = 0.0;
        dsp.reverb_target = 0.0;
        unsafe { strings_dsp_set_harmonics(&mut dsp, true) };
        dsp.note_on(69, 0.8, false);
        assert!(dsp.voices[0].string_position.octave_harmonic);
        let mut fundamental = [0.0; 2];
        let mut lower = [0.0; 2];
        for frame in 0..(rate * 0.25) as usize {
            let sample = dsp.render_frame()[0];
            assert!(sample.is_finite());
            if frame > (rate * 0.10) as usize {
                let phase = TAU * 220.0 * frame as f32 / rate;
                let (lower_sine, lower_cosine) = phase.sin_cos();
                let (sine, cosine) = (2.0 * phase).sin_cos();
                fundamental[0] += sample * sine;
                fundamental[1] += sample * cosine;
                lower[0] += sample * lower_sine;
                lower[1] += sample * lower_cosine;
            }
        }
        let power = |values: [f32; 2]| values[0].powi(2) + values[1].powi(2);
        assert!(power(fundamental) > 1.0 && power(fundamental) > 64.0 * power(lower));
        dsp.note_on(76, 0.8, true);
        assert!(!dsp.voices[1].string_position.octave_harmonic);
    }
}

#[test]
fn instrument_models_color_both_synthesis_paths() {
    for waveguide in [false, true] {
        let mut takes: Vec<Vec<f32>> = Vec::new();
        for model in 0..5 {
            let mut dsp = StringsDSP::new(48_000.0);
            dsp.waveguide_enabled = waveguide;
            unsafe { strings_dsp_set_instrument(&mut dsp, model) };
            dsp.note_on(67, 0.8, false);
            let signal: Vec<_> = (0..12_000).map(|_| dsp.render_frame()[0]).collect();
            assert!(signal
                .iter()
                .all(|sample| sample.is_finite() && sample.abs() <= 1.0));
            for previous in &takes {
                let difference = signal[4800..]
                    .iter()
                    .zip(&previous[4800..])
                    .map(|(a, b)| (a - b).abs())
                    .sum::<f32>();
                assert!(difference > 1.0, "model {model}, waveguide {waveguide}");
            }
            takes.push(signal);
        }
    }
}

#[test]
fn default_waveguide_speaks_across_the_keyboard() {
    for rate in [44_100.0, 48_000.0, 96_000.0] {
        let mut dsp = StringsDSP::new(rate);
        dsp.reverb = 0.0;
        dsp.reverb_target = 0.0;
        for note in 21..=108 {
            dsp.all_off();
            dsp.note_on(note, 0.8, false);
            assert!(dsp.waveguides[0].active);
            let frames = (rate * 0.24) as usize;
            let mut energy = 0.0;
            for frame in 0..frames {
                let [left, right] = dsp.render_frame();
                assert!(left.abs() <= 1.0 && right.abs() <= 1.0);
                if frame >= frames / 2 {
                    energy += left * left + right * right;
                }
            }
            assert!(
                (energy / frames as f32).sqrt() > 0.004,
                "MIDI {note} at {rate} Hz"
            );
        }
    }
}

#[test]
fn waveguide_uses_width_and_bow_stroke_controls() {
    let render = |spread: f32, travel: f32| {
        let mut dsp = StringsDSP::new(48_000.0);
        dsp.performance[5] = 0.0;
        dsp.performance[6] = spread;
        dsp.performance[8] = travel;
        dsp.performance_targets = dsp.performance;
        dsp.reverb = 0.0;
        dsp.reverb_target = 0.0;
        dsp.note_on(43, 0.8, false);
        (0..4096).map(|_| dsp.render_frame()).collect::<Vec<_>>()
    };
    let centered = render(0.0, 0.5);
    assert!(centered.iter().all(|[left, right]| left == right));
    assert!(render(1.0, 0.5)
        .iter()
        .any(|[left, right]| (left - right).abs() > 0.01));
    assert_ne!(render(0.0, 0.0), render(0.0, 1.0));
}

#[test]
fn waveguide_switch_selects_spiccato_model() {
    let make = |enabled| {
        let mut dsp = StringsDSP::new(48_000.0);
        dsp.waveguide_enabled = enabled;
        dsp.set_spiccato(true);
        dsp.note_on(60, 0.8, false);
        dsp
    };
    let mut legacy = make(false);
    let mut physical = make(true);
    assert!(!legacy.waveguides[0].active && physical.waveguides[0].active);
    let mut difference = 0.0;
    for _ in 0..4800 {
        difference += (physical.render_frame()[0] - legacy.render_frame()[0]).abs();
    }
    assert!(difference > 0.1);
    assert_eq!(physical.voices[0].bow_contact, 0.0);
}

#[test]
fn physical_pizzicato_drives_the_bridge_and_rings_without_the_bow() {
    for rate in [44_100.0, 48_000.0, 96_000.0] {
        let mut dsp = StringsDSP::new(rate);
        dsp.reverb = 0.0;
        dsp.reverb_target = 0.0;
        dsp.set_legato(true);
        dsp.note_on(55, 0.75, true);
        assert!(dsp.waveguides[0].active && dsp.legato_voice.is_none());
        let mut attack = 0.0_f32;
        let mut tail = 0.0_f32;
        let mut return_peak = 0.0_f32;
        for frame in 0..(rate * 0.32) as usize {
            let [left, right] = dsp.render_frame();
            assert!(left.is_finite() && right.is_finite());
            if frame < (rate * 0.04) as usize {
                attack = attack.max(left.abs());
                for reflected in dsp.body.bridge_reflections() {
                    return_peak = return_peak.max(reflected.abs());
                }
            } else if frame >= (rate * 0.25) as usize {
                tail = tail.max(left.abs());
            }
        }
        assert!(attack > 0.02 && tail < attack * 0.5 && tail > 0.0001);
        assert!(return_peak > 0.0001);
        assert_eq!(dsp.waveguides[0].bow_engagement(), 0.0);
        dsp.note_off(55);
        for _ in 0..(rate * 0.15) as usize {
            dsp.render_frame();
        }
        assert!(!dsp.voices[0].active());
        dsp.all_off();
        assert_eq!(dsp.render_frame(), [0.0; 2]);
    }
}

#[test]
fn waveguide_handles_polyphony_and_clears_after_stop() {
    for rate in [44_100.0, 48_000.0, 96_000.0] {
        let mut dsp = StringsDSP::new(rate);
        dsp.waveguide_enabled = true;
        for note in (0..16).chain(112..128) {
            dsp.note_on(note, 0.8, false);
        }
        assert_eq!(
            dsp.waveguides.iter().filter(|guide| guide.active).count(),
            VOICES
        );
        for _ in 0..4096 {
            assert!(dsp
                .render_frame()
                .into_iter()
                .all(|sample| sample.is_finite() && sample.abs() <= 1.0));
        }
        dsp.all_off();
        assert_eq!(dsp.render_frame(), [0.0, 0.0]);
        dsp.note_on(62, 0.5, false);
        assert_eq!(
            dsp.waveguides[0].sample(
                160.0,
                0.1,
                0.0,
                0.0,
                0.5,
                (rate as f32).recip(),
                0.0,
                0.0,
                StringPosition::for_note(63),
            ),
            0.0
        );
    }
}

#[test]
fn master_volume_boosts_a_playing_note_and_keeps_chords_bounded() {
    let mut unity = StringsDSP::new(48_000.0);
    let mut boosted = StringsDSP::new(48_000.0);
    for synth in [&mut unity, &mut boosted] {
        synth.note_on(62, 0.8, false);
    }
    for _ in 0..4_800 {
        assert_eq!(unity.render_frame(), boosted.render_frame());
    }
    unsafe { strings_dsp_set_performance(&mut boosted, MASTER_VOLUME_INDEX, 2.0) };
    for _ in 0..4_800 {
        unity.render_frame();
        boosted.render_frame();
    }
    let mut quiet_peak = 0.0_f32;
    let mut loud_peak = 0.0_f32;
    for _ in 0..4_800 {
        quiet_peak = quiet_peak.max(unity.render_frame()[0].abs());
        loud_peak = loud_peak.max(boosted.render_frame()[0].abs());
    }
    assert!(quiet_peak > 0.01 && loud_peak > 1.9 * quiet_peak);
    for note in 44..74 {
        boosted.note_on(note, 1.0, true);
    }
    for _ in 0..4_800 {
        for sample in boosted.render_frame() {
            assert!(sample.is_finite() && sample.abs() <= 1.0);
        }
    }
}

#[test]
fn additive_bite_changes_the_pitched_attack_but_not_the_sustained_note() {
    let rate = 48_000.0;
    let mut soft = Voice::new(62, 0.8, Articulation::Bowed, rate, 0.0);
    let mut firm = soft;
    let performance = BowPerformance {
        vibrato: 0.0,
        bite: 0.0,
        pressure: 0.5,
        spread: 1.0,
        travel: 0.5,
        tuning_ratio: 1.0,
        speed: 0.5,
    };
    let stronger = BowPerformance {
        bite: 1.0,
        ..performance
    };
    let bow = bow_response(0.75);
    let mut attack_difference = 0.0;
    for frame in 0..4800 {
        let noise = if frame % 2 == 0 { -0.5 } else { 0.5 };
        let a = soft.sample(rate.recip(), 0.8, 1.0, noise, &bow, &performance);
        let b = firm.sample(rate.recip(), 0.8, 1.0, noise, &bow, &stronger);
        if frame < 1500 {
            attack_difference += (a[0] - b[0]).abs();
        } else if frame > 2400 {
            assert_eq!(a, b);
        }
    }
    assert!(attack_difference > 0.1);
}

#[test]
fn performance_controls_change_the_rendered_signal() {
    for (index, default) in PERFORMANCE_DEFAULTS[..10].iter().enumerate() {
        let render = |value| {
            let mut dsp = StringsDSP::new(48_000.0);
            dsp.waveguide_enabled = false;
            dsp.set_legato(true);
            unsafe { strings_dsp_set_performance(&mut dsp, index as u32, value) };
            dsp.note_on(62, 0.8, false);
            (0..24_000)
                .map(|frame| {
                    if frame == 9_600 {
                        dsp.note_on(65, 0.8, false);
                    }
                    dsp.render_frame()
                })
                .collect::<Vec<_>>()
        };
        let baseline = render(*default);
        let adjusted = render(0.0);
        let difference: f32 = baseline
            .iter()
            .zip(adjusted)
            .map(|(a, b)| (a[0] - b[0]).abs() + (a[1] - b[1]).abs())
            .sum();
        assert!(
            difference > 0.1,
            "control index {index} did not change the output"
        );
    }
}

#[test]
fn moving_toward_the_bridge_emphasizes_upper_partials() {
    let fingerboard = bow_response(0.0);
    let bridge = bow_response(1.0);
    let relative_upper_energy = |response: [f32; PARTIALS]| {
        response[3..].iter().map(|gain| gain * gain).sum::<f32>() / response[0].powi(2)
    };
    assert!(relative_upper_energy(bridge) > 2.0 * relative_upper_energy(fingerboard));
}

#[test]
fn invalid_control_values_leave_the_sounding_instrument_unchanged() {
    let mut invalid = StringsDSP::new(48_000.0);
    let mut reference = StringsDSP::new(48_000.0);
    invalid.note_on(60, 0.7, false);
    reference.note_on(60, 0.7, false);
    for value in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        unsafe {
            strings_dsp_set_bow_position(&mut invalid, value);
            strings_dsp_set_brightness(&mut invalid, value);
            strings_dsp_set_reverb(&mut invalid, value);
            strings_dsp_set_expression(&mut invalid, value);
            strings_dsp_set_performance(&mut invalid, 0, value);
        }
    }
    for _ in 0..2048 {
        assert_eq!(invalid.render_frame(), reference.render_frame());
    }
}

#[test]
fn waveguide_bow_lifts_after_pedal_release_and_low_strings_ring_longer() {
    for rate in [44_100.0, 48_000.0, 96_000.0] {
        let mut dsp = StringsDSP::new(rate);
        dsp.sustain(1.0);
        dsp.note_on(45, 0.7, false);
        dsp.note_on(81, 0.7, false);
        dsp.note_off(45);
        dsp.note_off(81);
        for _ in 0..(rate * 0.15) as usize {
            dsp.render_frame();
        }
        assert_eq!(dsp.voices[0].bow_contact, 1.0);
        assert_eq!(dsp.voices[1].bow_contact, 1.0);

        let low_start = dsp.voices[0].level;
        let high_start = dsp.voices[1].level;
        dsp.sustain(0.0);
        dsp.render_frame();
        assert!(dsp.voices[0].bow_contact > 0.98);
        assert!(dsp.voices[0].bow_contact < 1.0);
        for _ in 0..(rate * 0.015) as usize {
            dsp.render_frame();
        }
        assert!(dsp.voices[0].bow_contact < 0.01);
        assert!(dsp.voices[0].level / low_start > dsp.voices[1].level / high_start);
        for _ in 0..(rate * 0.15) as usize {
            dsp.render_frame();
        }
        assert!(!dsp.voices[0].active() && !dsp.voices[1].active());
    }
}
