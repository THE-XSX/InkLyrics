# 墨词 (InkLyrics)

**墨词（InkLyrics）**——将闲置的 Kobo 电子书变成 Windows 电脑的无线桌面音乐歌词副屏与播放控制器。

PC 端通过 Windows SMTC（System Media Transport Controls）实时监听当前播放曲目，自动抓取同步歌词与专辑封面；Kobo 端通过局域网直连，基于 Linux Framebuffer (`/dev/fb0`) 与 FBInk 原生渲染界面，并在退出后无缝恢复原有阅读环境。

---

## 在线宣传片 & 交互体验

点击下方链接即可在浏览器中直接打开 **墨词 InkLyrics 交互宣传片 & 桌面模拟器**（支持自动播放 7 幕功能宣传片，也可点击「✦ 直接自由交互体验」或在网页中戳封面、点歌词、按物理翻页键切歌、切换彩墨/黑白/暗夜/Zen 与横竖屏）：

- 🌐 **网页在线交互（即点即开）**：[点击进入 InkLyrics 交互宣传片](https://htmlpreview.github.io/?https://github.com/THE-XSX/InkLyrics/blob/main/docs/index.html)
- 🎛️ **本地直接打开**：打开 [docs/index.html](docs/index.html)（单文件打包版）或 [promo/index.html](promo/index.html) 播放宣传片，或以 `?interactive=1` 直接进入自由交互模式。

| 局域网 SMTC 实时同步 | 指尖戳词跳转 · 350ms 提前量 |
| :---: | :---: |
| <img src="docs/images/promo_2_desktop_sync.png" width="400" alt="局域网 SMTC 实时同步" /> | <img src="docs/images/promo_3_lyric_tap.png" width="400" alt="指尖戳词跳转" /> |
| **暗夜反色 & Zen 禅意大字** | **G-Sensor 重力旋转 & 物理翻页切歌** |
| <img src="docs/images/promo_4_zen_dark.png" width="400" alt="暗夜反色与 Zen 模式" /> | <img src="docs/images/promo_5_portrait_gsensor.png" width="400" alt="重力感应自动旋转与物理按键" /> |

<details>
<summary>查看更多宣传片关键画面（开场主题、技术架构与交互结尾）</summary>

| 灵魂发问 · 主题开场 | 工程过剩实录 | 自由交互结尾页 |
| :---: | :---: | :---: |
| <img src="docs/images/promo_1_intro.png" width="270" alt="宣传片开场" /> | <img src="docs/images/promo_6_specs.png" width="270" alt="技术架构卡片" /> | <img src="docs/images/promo_7_outro.png" width="270" alt="交互结尾页" /> |

</details>

---

## 界面示意图

以下截图均为 Kobo 端内置渲染引擎（`--dump-ui`）实机离屏渲染输出：

| 彩墨横屏 · 歌词模式 | 黑白墨水 · Carta 300 | 播放设置抽屉 |
| :---: | :---: | :---: |
| <img src="docs/images/1_color_landscape_sunny.png" width="260" alt="彩墨横屏歌词模式" /> | <img src="docs/images/3_bw_landscape_sunny.png" width="260" alt="黑白墨水横屏模式" /> | <img src="docs/images/7_sheet_color_landscape.png" width="260" alt="播放设置抽屉" /> |
| **彩墨竖屏 · 双语译文** | **Zen 禅意大字（含控制胶囊）** | **纯封面黑胶模式** |
| <img src="docs/images/2_color_portrait_nocturne.png" width="215" alt="彩墨竖屏双语歌词" /> | <img src="docs/images/4_zen_color_portrait_pill.png" width="215" alt="Zen 禅意模式" /> | <img src="docs/images/6_cover_color_portrait.png" width="215" alt="纯封面模式" /> |

<details>
<summary>查看更多界面（高分 Libra 屏自定义字体、横屏纯封面、等待连接与竖屏设置）</summary>

| Libra 高分横屏 · 自定义楷体 | 横屏纯封面模式 | 等待 PC 连接 |
| :---: | :---: | :---: |
| <img src="docs/images/9_libra_1264x1680_landscape_customfont.png" width="260" alt="Libra 高分横屏自定义字体" /> | <img src="docs/images/5_cover_color_landscape.png" width="260" alt="横屏纯封面模式" /> | <img src="docs/images/8_offline_color_landscape.png" width="260" alt="等待 PC 连接" /> |
| **Libra 高分竖屏** | **竖屏设置抽屉** | |
| <img src="docs/images/10_libra_1264x1680_portrait.png" width="215" alt="Libra 高分竖屏" /> | <img src="docs/images/11_sheet_color_portrait.png" width="215" alt="竖屏设置抽屉" /> | |

</details>

---

### 局域网同步与控制时序

```mermaid
sequenceDiagram
    participant Kobo as Kobo 电纸书 (inklyrics)
    participant PC as Windows PC (inklyrics-pc.exe)
    participant SMTC as Windows SMTC & 歌词源

    Kobo->>PC: UDP 广播 :18924 (INKLYRICS_DISCOVER)
    PC-->>Kobo: UDP 应答 (INKLYRICS_HERE:18923)
    Kobo->>PC: GET /state (获取初始曲目与歌词状态)
    loop 低功耗实时同步
        Kobo->>PC: GET /wait?seq=N (HTTP 长轮询)
        SMTC-->>PC: 曲目/进度/播放状态变化
        PC-->>Kobo: 返回最新 MusicState (JSON)
        opt 专辑封面更新
            Kobo->>PC: GET /cover (获取缩放后的封面像素)
        end
        Note over Kobo: tiny-skia 离屏绘制 -> FBInk 局部刷新 /dev/fb0
    end
    Kobo->>PC: GET /cmd?act=play_pause|next|prev|seek
    PC->>SMTC: 下发系统媒体控制指令
```

## 主要特性

- **Windows SMTC 监听与反向控制**
  - 自动读取当前媒体会话的歌名、歌手、专辑、播放状态、进度与封面。
  - 支持在 Kobo 上直接控制播放/暂停、上一首、下一首以及点击/跳转播放进度（Seek）。
- **多源同步歌词与双语翻译**
  - 自动检索并智能评分匹配 **网易云音乐**、**QQ 音乐** 与 **LRCLib** 的 LRC 同步歌词及翻译歌词。
  - 支持歌词时间轴偏移微调（`±500 ms`），并内置墨水屏刷新的提前量补偿。
- **原生 E-Ink 渲染与低功耗通信**
  - Kobo 端采用静态编译的 Rust 程序，通过 `tiny-skia` + `ab_glyph` 直接绘制像素到 `/dev/fb0`，结合 FBInk 实现局部刷新与全刷去残影。
  - PC 端通过 UDP 广播（`18924`）自动被 Kobo 发现，并使用 HTTP 长轮询（`18923`）低延迟推送状态变化与封面数据。
  - PC 端以 Windows 系统托盘图标后台运行（单实例互斥），支持右键菜单切换开机自启。
- **丰富的显示与交互模式**
  - **彩色 / 黑白墨水模式**：支持 Kobo 彩色屏幕（自动提取封面主题色）与黑白高对比度模式。
  - **多视图切换**：标准主界面（封面 + 歌词 + 进度 + 控制栏）、Zen 极简歌词模式（可选底部控制胶囊）、纯封面模式、双语翻译显示开关。
  - **横竖屏与物理按键**：支持横屏、竖屏以及基于设备重力传感器的自动旋转；支持触摸交互及 Kobo 物理翻页键（上/下首）、电源键操作。
  - **自定义歌词字体**：自动扫描设备上的字体目录（如 `/mnt/onboard/.adds/alpine/fonts`、`/mnt/onboard/fonts`、KOReader 字体目录等），可在设置面板中实时切换。
  - **无损退出阅读模式**：退出后自动清理临时文件、关闭 Wi-Fi 省电并重启 Nickel（若未运行 KOReader）。

## 目录结构

```text
InkLyrics/
├── kobo/                # Kobo 端 Rust 源码（ARMv7 musl 原生 Framebuffer 应用）
│   ├── Cargo.toml
│   └── src/
│       ├── main.rs      # 主事件循环、脏区调度、本地预览导出 (--dump-ui)
│       ├── render.rs    # UI 排版、字体管理、tiny-skia 渲染与 FBInk 刷新
│       ├── input.rs     # Linux evdev 触摸、物理按键与重力传感器处理
│       └── net.rs       # UDP 服务发现、HTTP 状态长轮询与本地配置读写
├── pc/                  # Windows PC 端 Rust 源码
│   ├── Cargo.toml
│   └── src/
│       ├── main.rs      # HTTP 服务 (:18923)、UDP 广播发现 (:18924) 与状态同步
│       ├── smtc.rs      # Windows SMTC 会话监听与媒体控制
│       ├── lyrics.rs    # 多平台歌词搜索、匹配评分与 LRC 解析
│       └── tray.rs      # Windows 系统托盘菜单、单实例与开机自启管理
├── docs/                # 单文件在线交互宣传片 (index.html) 与 README 截图 (images/)
│   ├── index.html       # 合并打包的单文件宣传片 & Kobo 模拟器（支持 htmlpreview / GitHub Pages）
│   └── images/          # 宣传片关键画面与 --dump-ui 实机渲染截图
├── promo/               # 交互式宣传片源码（HTML/CSS/JS 模块化源文件）
├── build_koboroot.py    # 交叉编译并打包通用安装包 KoboRoot.tgz
└── music_mode.sh        # Kobo 端启动与退出恢复脚本（暂停/恢复 Nickel）
```

## 快速开始

### 1. 安装 Kobo 端

1. 获取或构建安装包 `dist/KoboRoot.tgz`。
2. 用数据线连接 Kobo 电脑端，将 `KoboRoot.tgz` 复制到 Kobo 设备的 `.kobo/` 目录下。
3. 安全弹出设备，Kobo 将自动重启并完成安装（安装包内包含 NickelMenu v0.6.0、FBInk 与基础中英文字体，且保留原有 NickelMenu 配置）。
4. 重启完成后，在 Kobo 菜单（NickelMenu）中点击 **`InkLyrics`** 即可进入歌词模式。

> 提示：若需使用更多中文字体，可将 `.ttf` / `.otf` 字体文件放入 Kobo 的 `/mnt/onboard/fonts/` 或 `/mnt/onboard/.adds/alpine/fonts/` 目录，程序会自动识别。

### 2. 运行 PC 端

1. 确保 Windows 电脑与 Kobo 处于同一局域网（同一 Wi-Fi）。
2. 双击运行构建好的 `inklyrics-pc.exe`，程序将在右下角系统托盘常驻。
3. 首次运行时，如弹出 Windows 防火墙提示，请允许访问**专用网络**（需放行 `18923/TCP` 与 `18924/UDP` 端口）。
4. 打开任意支持 Windows 媒体控制（SMTC）的播放器开始播放音乐，Kobo 端将自动发现 PC 并同步显示。

## 从源码构建

### 环境要求

- **Rust 工具链**（`cargo` / `rustup`）
- **Kobo 交叉编译目标**：`armv7-unknown-linux-musleabihf` 及对应的交叉编译工具链/链接器
- **Python 3.10+**（用于执行打包脚本 `build_koboroot.py`）

### 构建 PC 端（Windows）

```powershell
cd pc
cargo build --release
```

生成的可执行文件位于 `pc/target/release/inklyrics-pc.exe`。

### 构建并打包 Kobo 端

在项目根目录运行：

```powershell
python build_koboroot.py
```

脚本会自动完成以下工作：
1. 调用 `cargo build --release --target armv7-unknown-linux-musleabihf` 编译 Kobo 端二进制。
2. 从 GitHub 下载（并缓存到 `.cache_deps/`）NickelMenu v0.6.0 及 KOReader 发行版中的 `fbink` 与 Noto/Droid 字体。
3. 生成通用安装包 `dist/KoboRoot.tgz`。

如果已经提前编译好了 ARM 二进制文件，可跳过编译步骤直接打包：

```powershell
python build_koboroot.py --no-build
```

### 本地 UI 预览（无需 Kobo 真机）

Kobo 端支持在 Windows/macOS/Linux 主机上直接离屏渲染并导出多套布局截图，方便调试排版：

```powershell
cd kobo
cargo run -- --dump-ui ./ui_shots
```

运行后将在 `kobo/ui_shots/` 下生成 11 张涵盖横屏/竖屏、彩色/黑白、Zen 模式、设置面板及不同分辨率（如 758×1024、1264×1680）的预览 PNG 图片。

## 开源致谢

- [NickelMenu](https://github.com/pgaskin/NickelMenu) — Kobo 原生菜单扩展入口
- [FBInk](https://github.com/NiLuJe/FBInk) / [KOReader](https://github.com/koreader/koreader) — 电子墨水屏刷新工具与开源字体打包来源
- Rust 社区生态：`tiny-skia`、`ab_glyph`、`ureq`、`serde`、`image`、`windows-rs` 等

## 许可证

本项目基于 [GNU General Public License v3.0 (GPL-3.0)](LICENSE) 开源。
