//! C entry points shared by the standalone instrument and the Audio Unit.
use super::StringsDSP;

fn set_unit_value(target: &mut f32, value: f32) {
    if value.is_finite() {
        *target = value.clamp(0.0, 1.0);
    }
}

#[no_mangle]
pub extern "C" fn strings_dsp_create(rate: f64) -> *mut StringsDSP {
    Box::into_raw(Box::new(StringsDSP::new(rate)))
}

// The Swift owner keeps one live, exclusively accessed handle per render callback.
#[no_mangle]
pub unsafe extern "C" fn strings_dsp_destroy(dsp: *mut StringsDSP) {
    drop(Box::from_raw(dsp));
}

#[no_mangle]
pub unsafe extern "C" fn strings_dsp_note_on(
    dsp: *mut StringsDSP,
    note: u32,
    velocity: f32,
    pizzicato: bool,
) {
    (*dsp).note_on(note, velocity, pizzicato);
}

#[no_mangle]
pub unsafe extern "C" fn strings_dsp_note_off(dsp: *mut StringsDSP, note: u32) {
    (*dsp).note_off(note);
}

#[no_mangle]
pub unsafe extern "C" fn strings_dsp_sustain(dsp: *mut StringsDSP, amount: f32) {
    (*dsp).sustain(amount);
}

#[no_mangle]
pub unsafe extern "C" fn strings_dsp_all_off(dsp: *mut StringsDSP) {
    (*dsp).all_off();
}

#[no_mangle]
pub unsafe extern "C" fn strings_dsp_set_brightness(dsp: *mut StringsDSP, amount: f32) {
    set_unit_value(&mut (*dsp).brightness_target, amount);
}

#[no_mangle]
pub unsafe extern "C" fn strings_dsp_set_legato(dsp: *mut StringsDSP, enabled: bool) {
    (*dsp).set_legato(enabled);
}

#[no_mangle]
pub unsafe extern "C" fn strings_dsp_set_spiccato(dsp: *mut StringsDSP, enabled: bool) {
    (*dsp).set_spiccato(enabled);
}

#[no_mangle]
pub unsafe extern "C" fn strings_dsp_set_waveguide(dsp: *mut StringsDSP, enabled: bool) {
    (*dsp).waveguide_enabled = enabled;
}

#[no_mangle]
pub unsafe extern "C" fn strings_dsp_set_bow_position(dsp: *mut StringsDSP, position: f32) {
    set_unit_value(&mut (*dsp).bow_target, position);
}

#[no_mangle]
pub unsafe extern "C" fn strings_dsp_set_reverb(dsp: *mut StringsDSP, amount: f32) {
    set_unit_value(&mut (*dsp).reverb_target, amount);
}

#[no_mangle]
pub unsafe extern "C" fn strings_dsp_set_expression(dsp: *mut StringsDSP, amount: f32) {
    set_unit_value(&mut (*dsp).expression_target, amount);
}

#[no_mangle]
pub unsafe extern "C" fn strings_dsp_set_performance(dsp: *mut StringsDSP, index: u32, value: f32) {
    if let Some(target) = (*dsp).performance_targets.get_mut(index as usize) {
        set_unit_value(target, value);
    }
}

#[no_mangle]
pub unsafe extern "C" fn strings_dsp_set_filter_enabled(dsp: *mut StringsDSP, enabled: bool) {
    (*dsp).low_pass.set_enabled(enabled);
}

#[no_mangle]
pub unsafe extern "C" fn strings_dsp_set_filter_slope_12(dsp: *mut StringsDSP, enabled: bool) {
    (*dsp).low_pass.set_slope_12(enabled);
}

#[no_mangle]
pub unsafe extern "C" fn strings_dsp_set_filter_cutoff(dsp: *mut StringsDSP, hz: f32) {
    (*dsp).low_pass.set_cutoff(hz);
}

#[no_mangle]
pub unsafe extern "C" fn strings_dsp_set_filter_resonance(dsp: *mut StringsDSP, amount: f32) {
    (*dsp).low_pass.set_resonance(amount);
}

#[no_mangle]
pub unsafe extern "C" fn strings_dsp_filter_cutoff(dsp: *mut StringsDSP) -> f32 {
    (*dsp).low_pass.cutoff_hz()
}

#[no_mangle]
pub unsafe extern "C" fn strings_dsp_filter_resonance(dsp: *mut StringsDSP) -> f32 {
    (*dsp).low_pass.resonance()
}

#[no_mangle]
pub unsafe extern "C" fn strings_dsp_automate_filter_cutoff(dsp: *mut StringsDSP, hz: f32) {
    (*dsp).low_pass.automate_cutoff(hz);
}

#[no_mangle]
pub unsafe extern "C" fn strings_dsp_automate_filter_resonance(dsp: *mut StringsDSP, amount: f32) {
    (*dsp).low_pass.automate_resonance(amount);
}

#[no_mangle]
pub unsafe extern "C" fn strings_dsp_render(
    dsp: *mut StringsDSP,
    left: *mut f32,
    right: *mut f32,
    frames: u32,
) {
    let dsp = &mut *dsp;
    for frame in 0..frames as usize {
        let [l, r] = dsp.render_frame();
        left.add(frame).write(l);
        right.add(frame).write(r);
    }
}
