# Strings

[English](README.en.md) · [日本語](README.md) · 简体中文

Strings 是一款适用于 macOS、iPhone 和 iPad 的弦乐音源。它既能作为独立的 SwiftUI 应用运行，也能在兼容的 DAW 中作为 AUv3 乐器使用。Rust 合成引擎无需录音采样，支持 32 音复音和四种奏法。界面支持英语、日语和简体中文。

键盘、旋钮、踏板和音色面板的动画使用应用内置的 [Anime.js 5.0.0](https://github.com/juliangarnier/anime/releases/tag/v5.0.0)，并遵循系统的「减弱动态效果」设置。

[音频示例](docs/strings-demo.wav) 依次展示弓奏和弦、拨奏、连奏、弓弦接触点的变化，以及不同力度的跳弓。
连奏试听对比：[改进前](docs/audio/legato-before.wav)与[改进后](docs/audio/legato-after.wav)。两段使用相同的乐句和音色设置，均关闭混响。
持续弓奏试听对比：[现有加法合成](docs/audio/bowed-additive.wav)与[早期波导录音](docs/audio/bowed-waveguide.wav)。两段使用相同的 8.11 秒乐句，关闭混响并匹配平均电平。约 6 秒起，在保持同一音符时改变弓压、弓速和接触点。首次使用时，持续弓奏和连奏默认采用波导。通过 Mac 的波形按钮或 iPhone、iPad 的音色设置关闭波导，即可切换到加法合成。切换从下一次起弓开始生效。合奏宽度影响各音区的立体声定位，弓根至弓尖的位置影响施加到弦上的压力与速度。
可试听[改进前](docs/audio/body-before.wav)和[改进后](docs/audio/body-after.wav)的琴体共鸣。两段使用同一乐句和音色设置，并关闭混响。乐句依次经过低、中、高音区，约六秒时开始跨音区连奏。
可试听[加法合成连奏](docs/audio/legato-additive.wav)与[波导连奏](docs/audio/legato-waveguide.wav)。两段沿用上方 7.45 秒的连奏乐句，均关闭混响并匹配均方根电平。同时启用**连奏**和**波导**后，换音时会保持弦振动与弓弦接触状态。

## 截图

| macOS | iPhone 17e |
| --- | --- |
| <img src="docs/screenshots/macos-zh-Hans.png" alt="简体中文的 Mac 版，含四个控制面板和 88 键迷你键盘" width="720"> | <img src="docs/screenshots/iphone-zh-Hans.png" alt="iPhone 演奏界面，键盘上方显示四个控制面板" width="220"> |

## 构建

系统要求为 macOS 15 或 iOS、iPadOS 18 及以上。请安装 Xcode，并通过 rustup 安装 Rust。

1. 打开 `Strings.xcodeproj`。在 Mac 上选择 **Strings-macOS**，在 iPhone 或 iPad 上选择 **Strings**。
2. 在 Apple 芯片的 Mac 上构建 iOS 版时，运行 `rustup target add aarch64-apple-ios aarch64-apple-ios-sim`。在 Intel Mac 上运行 `rustup target add x86_64-apple-darwin x86_64-apple-ios`。
3. 在 iPhone 或 iPad 真机运行前，分别在应用和 AUv3 扩展的 **Signing & Capabilities** 中选择开发团队。

修改 `project.yml` 后，可以运行 `xcodegen generate` 更新 Xcode 工程。

运行 `cargo test --manifest-path NativeEngine/Cargo.toml --release` 可执行 DSP 回归测试。在 macOS 上运行 `Tests/check-au.sh` 可检查 AUv3 参数兼容性，以及 MIDI 和自动化事件是否在指定的采样位置生效。

## 演奏

Mac 版同时显示 A0 至 C8 的全部 88 键。上下拖动旋钮可调节参数，双击可恢复默认值。窗口宽度可调。在 iPhone 和 iPad 上，可用箭头切换琴键音域，通过音色设置调整音色和奏法。

- **持续弓奏**支持和弦。**连奏**使用单声部弓奏。松开前一个琴键前先按下下一个琴键，音高就会衔接而无需重新起弓。若前一个键仍按住，松开后一个键时会返回前一个音。
- **跳弓**模拟弓短暂触弦后弹起的声音。力度越强，起音越清晰，音也会稍长。手形按钮可切换到**拨奏**。
- **运弓位置**控制弦上的接触点，范围从指板侧到琴码侧。**弓段位置**控制弓根到弓尖的位置。其他参数包括表情、揉弦深度、起弓力度、弓压、连奏过渡时间、琴体共鸣、合奏宽度、明亮度、混响、主音量及 430–450 Hz 的 A4 基准音高。
- 关闭延音后，松键即可让该音释放。停止按钮可清除发音、延音和混响，Mac 上也可按 **Esc**。

琴体共鸣以琴码传来的振动驱动面板，并计算面板、背板和腔内空气之间的耦合振动。高频部分加入板材的共振模态。响应随低、中、高音区平滑过渡，可通过琴体共鸣参数调整混入量。低音区的腔体共鸣最强、余韵最长。中音区突出面板与背板的共同振动，高音区则侧重衰减较快的板材共振。

低通滤波器可在 12 dB/oct 和默认的 24 dB/oct 之间切换。开启后，弦音与琴身共振会先经过滤波，再送入混响。截止频率范围为 60 Hz 至 18 kHz，共振可增强截止频率附近的声音。用斜线按钮开启低通，用旁边的 12／24 dB/oct 开关切换斜率。iPhone 和 iPad 的音色旋钮与开关直接显示在键盘上方。

用同一段 9 秒乐句对比[关闭滤波](docs/audio/filter-24db-off.wav)、[开启滤波（1.1 kHz，共振 0%）](docs/audio/filter-24db-on.wav)和[扫频（7.5 kHz 降至 420 Hz 再升回，共振在 5% 至 85% 之间变化）](docs/audio/filter-24db-sweep.wav)。两次扫频分别在 0.25 秒和 4.25 秒开始，共振相对于截止频率的变化方向在第二次扫频中反转。所有版本均关闭混响并使用相同的导出增益。

### MIDI 与 AUv3

| MIDI | 操作 |
| --- | --- |
| Note On / Off | A0–C8，支持力度 |
| CC11 | 表情，包括正在发声的音符 |
| CC64 | 延音开关 |
| CC67 | 拨奏开关 |
| CC120 / CC123 | 停止所有声音并清除延音 |

独立应用会检测已连接的 CoreMIDI 输入。在兼容 AUv3 的 DAW 中选择 **Strings: Bowed Ensemble**。扩展支持 44.1–96 kHz 的单声道或立体声输出。同时开启连奏与跳弓参数时，跳弓优先。在 Mac 上注册扩展后，可运行 `auval -v aumu ST01 LStr` 进行验证。

AUv3 支持传统 MIDI 消息和宿主发送的 MIDI 1.0 UMP 事件列表。

AUv3 会按宿主指定的采样数执行参数渐变，持续跨越渲染块。截止频率和共振的渐变值会逐采样应用到滤波器。

## 路线图

- 🟢 [Done] 四种奏法、演奏与音色参数、MIDI 和 AUv3
- 🟢 [Done] 英语、日语和简体中文界面
- 🟢 [Done] AUv3 MIDI 事件列表，以及单声道输出和音符结束的自动验证
- 🟢 [Done] AUv3 支持宿主指定的渐变时长，并自动验证跨块的截止频率与共振变化
- ⭕️ [Pending] 真机延迟测量、外接 MIDI 设备及 DAW 测试
