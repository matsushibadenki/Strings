# Strings

English · [日本語](README.md) · [简体中文](README.zh-Hans.md)

Strings is a sample-free string instrument for macOS, iPhone, and iPad. It runs as a standalone SwiftUI app or as an AUv3 instrument in compatible DAWs. The Rust engine supports 32 voices and four articulations. The interface is available in English, Japanese, and Simplified Chinese.

Keyboard, knob, pedal, and sound-panel motion uses the bundled [Anime.js 5.0.0](https://github.com/juliangarnier/anime/releases/tag/v5.0.0) and respects the system Reduce Motion setting.

The [audio demo](docs/strings-demo.wav) plays bowed chords, pizzicato, legato, changes in bow position, and spiccato at different velocities.
Compare legato [before](docs/audio/legato-before.wav) and [after](docs/audio/legato-after.wav) the change. Both files use the same phrase and settings with reverb off.
Compare sustained bowing with the [additive engine](docs/audio/bowed-additive.wav) and the [early waveguide recording](docs/audio/bowed-waveguide.wav). Both WAVs use the same 8.11-second phrase with reverb off and matched average levels. At about 6 seconds, the bow pressure, speed, and contact point change during a held note. Waveguide is the default for sustained bowing and legato when no preference is saved. Turn it off using the waveform button on Mac or the sound controls on iPhone and iPad to use additive synthesis. The switch takes effect on the next bow stroke. Ensemble width spreads the string registers in stereo, and frog-to-tip position changes the pressure and speed applied to the string.
Compare body resonance [before](docs/audio/body-before.wav) and [after](docs/audio/body-after.wav). Both files use the same phrase and settings with reverb off. The phrase moves through the low, middle, and high registers, with a legato passage crossing registers at about six seconds.
Compare [additive legato](docs/audio/legato-additive.wav) with [waveguide legato](docs/audio/legato-waveguide.wav). These files reuse the 7.45-second legato phrase above, with reverb off and matched RMS levels. Enable **Legato** and **Waveguide** to carry the string vibration and bow state through pitch changes.

## Screenshots

| macOS | iPhone 17e |
| --- | --- |
| <img src="docs/screenshots/macos-en.png" alt="Strings for Mac in English with four control panels and an 88-key mini keyboard" width="720"> | <img src="docs/screenshots/iphone-en.png" alt="iPhone performance view with four control panels above the keyboard" width="220"> |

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

## Roadmap

- 🟢 [Done] Four articulations, performance and tone controls, MIDI, and AUv3
- 🟢 [Done] English, Japanese, and Simplified Chinese interface
- 🟢 [Done] AUv3 MIDI event lists with automated checks for mono output and note release
- 🟢 [Done] Host-specified AUv3 ramp durations and cross-block cutoff and resonance regression tests
- ⭕️ [Pending] Physical-device latency measurements and testing with external MIDI hardware and DAWs
