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
        assert!(soft_attack > 0.01 && strong_attack > 1.8 * soft_attack);
        assert!(strong_duration > soft_duration + 4);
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
fn waveguide_switch_preserves_other_articulations() {
    for (pizzicato, spiccato) in [(true, false), (false, true)] {
        let make = |enabled| {
            let mut dsp = StringsDSP::new(48_000.0);
            dsp.waveguide_enabled = enabled;
            dsp.set_spiccato(spiccato);
            dsp.note_on(60, 0.8, pizzicato);
            dsp
        };
        let mut legacy = make(false);
        let mut experimental = make(true);
        for _ in 0..4800 {
            assert_eq!(experimental.render_frame(), legacy.render_frame());
        }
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
            dsp.waveguides[0].sample(160.0, 0.1, 0.0, 0.0, 0.5, (rate as f32).recip(), 0.0),
            0.0
        );
    }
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
