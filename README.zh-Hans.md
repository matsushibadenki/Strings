# Strings

[English](README.en.md) · [日本語](README.md) · 简体中文

Strings 是一款适用于 macOS、iPhone 和 iPad 的弦乐音源。它既能作为独立的 SwiftUI 应用运行，也能在兼容的 DAW 中作为 AUv3 乐器使用。Rust 合成引擎无需录音采样，支持 32 音复音和四种奏法。界面支持英语、日语和简体中文。

键盘、旋钮、踏板和音色面板的动画使用应用内置的 [Anime.js 5.0.0](https://github.com/juliangarnier/anime/releases/tag/v5.0.0)，并遵循系统的「减弱动态效果」设置。

[音频示例](docs/strings-demo.wav) 依次展示弓奏和弦、拨奏、连奏、弓弦接触点的变化，以及不同力度的跳弓。
连奏试听对比：[改进前](docs/audio/legato-before.wav)与[改进后](docs/audio/legato-after.wav)。两段使用相同的乐句和音色设置，均关闭混响。
持续弓奏试听对比：[现有加法合成](docs/audio/bowed-additive.wav)与[早期波导录音](docs/audio/bowed-waveguide.wav)。两段使用相同的 8.11 秒乐句，关闭混响并匹配平均电平。约 6 秒起，在保持同一音符时改变弓压、弓速和接触点。首次使用时，持续弓奏和连奏默认采用波导。通过 Mac 的波形按钮或 iPhone、iPad 的音色设置关闭波导，即可切换到加法合成。切换从下一个发音开始生效，也适用于拨弦。合奏宽度影响各音区的立体声定位，弓根至弓尖的位置影响施加到弦上的压力与速度。
可试听[改进前](docs/audio/body-before.wav)和[改进后](docs/audio/body-after.wav)的琴体共鸣。两段使用同一乐句和音色设置，并关闭混响。乐句依次经过低、中、高音区，约六秒时开始跨音区连奏。
可对比琴码与琴体双向耦合的[改进前](docs/audio/bridge-before.wav)和[改进后](docs/audio/bridge-after.wav)。两段使用相同的演奏数据和导出增益，并关闭混响。
可对比加入音柱和低音梁[之前](docs/audio/soundpost-bass-bar-before.wav)与[之后](docs/audio/soundpost-bass-bar-after.wav)。两段使用上述琴码示例的同一乐句，关闭混响并使用相同的导出增益。
可对比加入拉弦板与琴码后弦段共振[之前](docs/audio/tailpiece-afterlength-before.wav)与[之后](docs/audio/tailpiece-afterlength-after.wav)。两段使用琴码示例的同一乐句，关闭混响并使用相同的导出增益。
可对比加入弦枕与指板反射模型[之前](docs/audio/nut-fingerboard-before.wav)与[之后](docs/audio/nut-fingerboard-after.wav)。两段使用包含空弦音和按弦音的同一乐句，关闭混响并使用相同的导出增益。
拨弦波导试听对比：[改良前](docs/audio/pizzicato-waveguide-before.wav)与[改良后](docs/audio/pizzicato-waveguide-after.wav)。两段使用同一段九秒乐句，关闭混响并使用相同的导出增益。
跳弓波导试听对比：[改良前](docs/audio/spiccato-waveguide-before.wav)与[改良后](docs/audio/spiccato-waveguide-after.wav)。两段均为同一段七秒乐句，包含不同力度的同音、重复音与和弦，关闭混响并使用相同的导出增益。
同一乐句分别使用 [III 弦（G3）](docs/audio/fingering-string-iii.wav) 与 [II 弦（D4）](docs/audio/fingering-string-ii.wav) 演奏。包含弓奏与拨弦，关闭混响并使用相同的导出增益。
试听对比：[普通弓奏](docs/audio/bowed-harmonics-normal.wav)与[轻触弦中点的泛音](docs/audio/bowed-harmonics-harmonic.wav)。两段音高与乐句相同，关闭混响并使用相同的导出增益。
同一乐句的[普通弓奏](docs/audio/bowed-tremolo-normal.wav)和[颤弓](docs/audio/bowed-tremolo-tremolo.wav)试听，关闭混响并使用相同的导出增益。颤弓模式下，弓速旋钮控制往复速度。
同一弓奏乐句的[无弱音器](docs/audio/sordino-off.wav)与[有弱音器](docs/audio/sordino-on.wav)对比，关闭混响并使用相同的导出增益。
同一弓奏乐句的[关闭均衡器](docs/audio/equalizer-off.wav)与[开启默认均衡器](docs/audio/equalizer-on.wav)对比，关闭混响并使用相同的导出增益。
同一乐句的[输出电平调整前](docs/audio/master-output-before.wav)与[调整后](docs/audio/master-output-after.wav)，以及[限制弓长前](docs/audio/bow-release-limit-before.wav)与[限制后](docs/audio/bow-release-limit-after.wav)试听。
可试听[加法合成连奏](docs/audio/legato-additive.wav)与[波导连奏](docs/audio/legato-waveguide.wav)。两段沿用上方 7.45 秒的连奏乐句，均关闭混响并匹配均方根电平。同时启用**连奏**和**波导**后，换音时会保持弦振动与弓弦接触状态。

## 截图

| macOS 弦乐页面（日语） | macOS 效果页面（日语） |
| --- | --- |
| <img src="docs/screenshots/macos-ja.png" alt="带乐器模型和重置按钮的弦乐页面" width="480"> | <img src="docs/screenshots/macos-effects-ja.png" alt="显示均衡器、低通滤波器和混响的效果页面" width="480"> |

[iPhone 17e（早期界面）](docs/screenshots/iphone-zh-Hans.png)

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

弓奏时，琴码也会带动其他空弦，使接近空弦音高的成分产生共鸣。共鸣随基准音高变化，发声弦则根据 MIDI 音符估算。

**琴弦**可选 IV（最低）至 I（最高）。琴弦设为自动时，**把位**优先选择接近所指定半音数的按弦位置。音符低于所选弦的空弦音时改用自动选弦。波导模式下从下一个发音开始生效。

**三段参数均衡器**可分别调节低频、中频和高频的中心频率、增益（±12 dB）和 Q 值。默认在 145 Hz 提升 2.5 dB、410 Hz 提升 3 dB，高频为 0 dB。均衡处理位于混响之前。

通过键盘上方的“弦乐”和“效果”选项卡切换参数面板。关闭均衡器会保留各频段的设置。

弓奏即使持续按键或踩住延音踏板，每一弓最多持续 5.5 秒，随后琴弦、琴体和混响自然衰减。

通过“弦乐”页面的乐器旋钮可选择标准、斯特拉迪瓦里、瓜奈里·德尔·杰苏、阿马蒂或瓜达尼尼。各模式基于琴体共鸣与衰减建模，尚未使用具体乐器的实测数据校准。

## 路线图

- 🟢 [Done] 四种奏法、演奏与音色参数、MIDI 和 AUv3
- 🟢 [Done] 英语、日语和简体中文界面
- 🟢 [Done] AUv3 MIDI 事件列表，以及单声道输出和音符结束的自动验证
- 🟢 [Done] AUv3 支持宿主指定的渐变时长，并自动验证跨块的截止频率与共振变化
- 🟢 [Done] 弓奏时通过琴码激发空弦共鸣
- 🟢 [Done] 弓弦接触处的扭转振动与按弦时的额外阻尼
- 🟢 [Done] 尾绳的弹性与阻尼，以及拉弦板传回琴码的振动
- 🟢 [Done] 各音区左右 f 形音孔的空气惯性与辐射特性
- 🟢 [Done] 通过侧板弯曲耦合面板与背板振动
- 🟢 [Done] 两个正交方向的弦振动及周期差产生的拍频
- 🟢 [Done] 随弓压和接触位置变化的弓毛接触宽度
- 🟢 [Done] 各根琴弦的内部损耗与随传播时间变化的衰减
- 🟢 [Done] 由各弦刚度决定的泛音色散与基频延迟补偿
- 🟢 [Done] 弓奏引起的琴弦挠曲、张力变化与轻微音高上扬
- 🟢 [Done] 拨弦波导及其与琴码、琴体和空弦的振动耦合
- 🟢 [Done] 与音高无关的琴体整体共鸣及经琴码返回的振动
- 🟢 [Done] 模拟弓毛接触与回弹的跳弓波导
- 🟢 [Done] 选弦与把位指定，以及各弦的音色与衰减差异
- 🟢 [Done] 轻触弦中点的八度泛音
- 🟢 [Done] 通过弓速反向与弓压变化模拟颤弓
- 🟢 [Done] 在波导中模拟琴码弱音器的附加质量与阻尼
- 🟢 [Done] 低、中、高三段参数均衡及 AUv3 自动化
- 🟢 [Done] 低音区尾针与地面接触引起的机械阻尼
- 🟢 [Done] 由弓弦振动决定的波导起音及短时防爆音渐入
- 🟢 [Done] 四种以制琴师作品为灵感的琴体模型及 AUv3 切换
- ⭕️ [Pending] 真机延迟测量、外接 MIDI 设备及 DAW 测试
