# Strings

English · [日本語](README.md) · [简体中文](README.zh-Hans.md)

Strings is a sample-free string instrument for macOS, iPhone, and iPad. It runs as a standalone SwiftUI app or as an AUv3 instrument in compatible DAWs. The Rust engine supports 32 voices and four articulations. The interface is available in English, Japanese, and Simplified Chinese.

Keyboard, knob, pedal, and sound-panel motion uses the bundled [Anime.js 5.0.0](https://github.com/juliangarnier/anime/releases/tag/v5.0.0) and respects the system Reduce Motion setting.

The [audio demo](docs/strings-demo.wav) plays bowed chords, pizzicato, legato, changes in bow position, and spiccato at different velocities.
Compare legato [before](docs/audio/legato-before.wav) and [after](docs/audio/legato-after.wav) the change. Both files use the same phrase and settings with reverb off.
Compare sustained bowing with the [additive engine](docs/audio/bowed-additive.wav) and the [early waveguide recording](docs/audio/bowed-waveguide.wav). Both WAVs use the same 8.11-second phrase with reverb off and matched average levels. At about 6 seconds, the bow pressure, speed, and contact point change during a held note. Waveguide is the default for sustained bowing and legato when no preference is saved. Turn it off using the waveform button on Mac or the sound controls on iPhone and iPad to use additive synthesis. The switch takes effect on the next note and also applies to pizzicato. Ensemble width spreads the string registers in stereo, and frog-to-tip position changes the pressure and speed applied to the string.
Compare body resonance [before](docs/audio/body-before.wav) and [after](docs/audio/body-after.wav). Both files use the same phrase and settings with reverb off. The phrase moves through the low, middle, and high registers, with a legato passage crossing registers at about six seconds.
Compare the two-way bridge and body model [before](docs/audio/bridge-before.wav) and [after](docs/audio/bridge-after.wav). Both files use the same notes, gains, and timing, with reverb off.
Compare the soundpost and bass bar [before](docs/audio/soundpost-bass-bar-before.wav) and [after](docs/audio/soundpost-bass-bar-after.wav). Both use the bridge demo phrase with reverb off and a shared export gain.
Compare the tailpiece and string afterlength [before](docs/audio/tailpiece-afterlength-before.wav) and [after](docs/audio/tailpiece-afterlength-after.wav). Both use the bridge demo phrase with reverb off and a shared export gain.
Compare nut and fingerboard reflections [before](docs/audio/nut-fingerboard-before.wav) and [after](docs/audio/nut-fingerboard-after.wav). Both renders use the same open- and stopped-string phrase, with reverb off and a shared export gain.
Compare pizzicato [before](docs/audio/pizzicato-waveguide-before.wav) and [after](docs/audio/pizzicato-waveguide-after.wav) the switch to waveguide synthesis. Both use the same nine-second phrase with reverb off and a shared export gain.
Compare spiccato [before](docs/audio/spiccato-waveguide-before.wav) and [after](docs/audio/spiccato-waveguide-after.wav) waveguide synthesis. Both WAVs use the same seven-second phrase with varied velocities, repeated notes and chords, with reverb off and a shared export gain.
Hear the same phrase on [string III (G3)](docs/audio/fingering-string-iii.wav) and [string II (D4)](docs/audio/fingering-string-ii.wav) with bowing and pizzicato, reverb off, and a shared export gain.
Compare [normal bowing](docs/audio/bowed-harmonics-normal.wav) and [midpoint harmonics](docs/audio/bowed-harmonics-harmonic.wav) using the same pitches and phrase, with reverb off and a shared export gain.
Compare [normal bowing](docs/audio/bowed-tremolo-normal.wav) and [tremolo](docs/audio/bowed-tremolo-tremolo.wav) on the same phrase, with reverb off and a shared export gain. In tremolo, Bow Speed adjusts the speed of the alternating strokes.
Compare the bridge mute [off](docs/audio/sordino-off.wav) and [on](docs/audio/sordino-on.wav) on the same bowed phrase, with reverb off and a shared export gain.
Compare the same bowed phrase with the [EQ off](docs/audio/equalizer-off.wav) and the [default EQ on](docs/audio/equalizer-on.wav), with reverb off and a shared export gain.
Compare the same phrases [before](docs/audio/master-output-before.wav) and [after](docs/audio/master-output-after.wav) the output-level adjustment, and [before](docs/audio/bow-release-limit-before.wav) and [after](docs/audio/bow-release-limit-after.wav) the bow-stroke limit.
Compare [additive legato](docs/audio/legato-additive.wav) with [waveguide legato](docs/audio/legato-waveguide.wav). These files reuse the 7.45-second legato phrase above, with reverb off and matched RMS levels. Enable **Legato** and **Waveguide** to carry the string vibration and bow state through pitch changes.

## Screenshots

| macOS Strings tab (Japanese) | macOS Effects tab (Japanese) |
| --- | --- |
| <img src="docs/screenshots/macos-ja.png" alt="Strings tab with instrument models and parameter reset" width="480"> | <img src="docs/screenshots/macos-effects-ja.png" alt="Effects tab with EQ, filter and reverb" width="480"> |

[iPhone 17e (earlier layout)](docs/screenshots/iphone-en.png)

## Build

Strings targets macOS 15 and iOS or iPadOS 18 or later. Install Xcode and Rust through rustup.

1. Open `Strings.xcodeproj`. Choose **Strings-macOS** for Mac or **Strings** for iPhone and iPad.
2. On Apple silicon, run `rustup target add aarch64-apple-ios aarch64-apple-ios-sim` for iOS builds. On Intel, run `rustup target add x86_64-apple-darwin x86_64-apple-ios`.
3. For a physical iPhone or iPad, select your development team for both the app and the AUv3 extension in **Signing & Capabilities**.

After editing `project.yml`, run `xcodegen generate` to update the Xcode project.

Run `cargo test --manifest-path NativeEngine/Cargo.toml --release` for DSP regression tests. On macOS, run `Tests/check-au.sh` to check AUv3 parameter compatibility and sample-timed MIDI and automation.

## Play

Mac displays the full 88-key range from A0 to C8. Drag a knob up or down to adjust its value. Double-click to restore its default. You can resize the window horizontally. On iPhone and iPad, tap the octave arrows to change the keyboard range. Use the sound controls to adjust tone and articulation.

- **Sustained** supports bowed chords. **Legato** uses a single bowed voice. Overlap two keys to connect them without restarting the attack. Release the newer key to return to the previous one if it is still held.
- **Spiccato** simulates a short bow bounce. Higher velocity gives a sharper attack and a slightly longer note. The hand button switches to **Pizzicato**.
- **Bow position** moves the string contact point from fingerboard to bridge. **Bow stroke** adjusts the position from frog to tip. Controls also include expression, vibrato depth, bow bite, bow pressure, legato transition time, body resonance, ensemble width, brightness, reverb, master volume, and A4 tuning from 430–450 Hz.
- Turn off sustain to release the note when you let go of the key. Use the stop button or **Esc** on Mac to clear notes, sustain, and reverb output.

Body uses a bridge-driven model of coupled top plate, back plate, and cavity air motion. Higher plate modes add detail. The response blends across the low, middle, and high registers, and Body controls how much of that radiation is mixed in. The low register has the strongest and longest cavity response. The middle register blends both plates, while the upper register favors shorter plate resonances.

Choose 12 or 24 dB/oct (the default) in the filter slope selector. Enable the low-pass to shape the strings and body resonance before room reverb. Cutoff spans 60 Hz to 18 kHz, and Resonance boosts the area around the cutoff. Use the diagonal-line button to enable the low-pass and the adjacent 12/24 dB/oct switch to change its slope. On iPhone and iPad, tone knobs and switches sit directly above the keyboard.

Compare the same nine-second phrase with the filter [off](docs/audio/filter-24db-off.wav), [on at 1.1 kHz with 0% resonance](docs/audio/filter-24db-on.wav), and [sweeping from 7.5 kHz to 420 Hz and back with resonance varying from 5% to 85%](docs/audio/filter-24db-sweep.wav). The sweep begins at 0.25 and 4.25 seconds. Resonance varies in opposite directions relative to cutoff in the two passes. All versions use the same export gain and have reverb disabled.

### MIDI and AUv3

| MIDI | Action |
| --- | --- |
| Note On / Off | A0–C8, with velocity |
| CC11 | Expression, including held notes |
| CC64 | Sustain |
| CC67 | Pizzicato |
| CC120 / CC123 | Stop all sound and clear sustain |

The standalone app detects connected CoreMIDI sources. In an AUv3-compatible DAW, choose **Strings: Bowed Ensemble**. AUv3 supports mono or stereo output from 44.1–96 kHz. Spiccato takes precedence when both its parameter and Legato are enabled. After registration, validate the extension on Mac with `auval -v aumu ST01 LStr`.

AUv3 accepts legacy MIDI messages and MIDI 1.0 UMP event lists sent by the host.

AUv3 honors host-specified parameter ramp durations across render blocks. Cutoff and resonance drive the filter at the scheduled value on each sample.

When bowing, the bridge also excites the other open strings near their resonant pitches. These resonances follow master tuning, and the engine estimates the bowed string from the MIDI note.

**String** selects IV (lowest) through I (highest). With String set to Auto, **Position** prefers a fingering near the specified number of semitones above an open string. Notes below the chosen string use automatic selection. These settings apply from the next note in waveguide mode.

The **three-band EQ** provides center frequency, gain (±12 dB), and Q for each band. Defaults are +2.5 dB at 145 Hz, +3 dB at 410 Hz, and 0 dB in the high band. EQ is applied before reverb.

Use the Strings and Effects tabs above the keyboard to switch parameter panels. Bypassing the EQ in Effects preserves its band settings.

A bowed note has a maximum stroke length of 5.5 seconds, even with the key or sustain pedal held. The string, body and room then decay naturally.

The Instrument knob under Strings selects Original, Stradivari, Guarneri del Gesù, Amati, or Guadagnini. These are voiced body-resonance models inspired by the makers. They have not been calibrated against measurements of individual instruments.

## Roadmap

- 🟢 [Done] Four articulations, performance and tone controls, MIDI, and AUv3
- 🟢 [Done] English, Japanese, and Simplified Chinese interface
- 🟢 [Done] AUv3 MIDI event lists with automated checks for mono output and note release
- 🟢 [Done] Host-specified AUv3 ramp durations and cross-block cutoff and resonance regression tests
- 🟢 [Done] Sympathetic open-string resonance through the bridge during bowing
- 🟢 [Done] String torsion at the bow contact and extra damping from the fingertip
- 🟢 [Done] Tailgut compliance and damping in the tailpiece load returned to the bridge
- 🟢 [Done] Frequency-dependent radiation through the two f-holes in each register
- 🟢 [Done] Front and back plate coupling through flexible ribs
- 🟢 [Done] Two transverse string polarizations with slightly different periods
- 🟢 [Done] Bow-hair contact width that follows pressure and bow position
- 🟢 [Done] String-specific internal damping that follows wave travel time
- 🟢 [Done] String-specific stiffness dispersion with delay compensation for the fundamental
- 🟢 [Done] Small pitch rise from bow-induced string deflection and tension
- 🟢 [Done] Pizzicato waveguide coupled to the bridge, body, and open strings
- 🟢 [Done] Pitch-independent whole-body resonances with feedback through the bridge
- 🟢 [Done] Spiccato waveguide with bow contact and rebound
- 🟢 [Done] String selection and fingering position with string-specific tone and decay
- 🟢 [Done] Bowed octave harmonics from a light midpoint touch
- 🟢 [Done] Bowed tremolo with alternating velocity and varying bow pressure
- 🟢 [Done] Bridge mute mass and damping in the waveguide
- 🟢 [Done] Three-band parametric EQ with AUv3 automation
- 🟢 [Done] Low-register mechanical damping through the endpin and floor contact
- 🟢 [Done] Waveguide bow onset driven by string motion, with a short de-click fade
- 🟢 [Done] Four maker-inspired body profiles with AUv3 selection
- ⭕️ [Pending] Physical-device latency measurements and testing with external MIDI hardware and DAWs
