<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/logo-dark.png" />
    <source media="(prefers-color-scheme: light)" srcset="assets/logo.png" />
    <img src="assets/logo.png" width="128" alt="墨词 InkLyrics Logo" />
  </picture>
</p>

# 墨词 (InkLyrics)

**墨词（InkLyrics）**——将闲置的 Kobo 电子书变成电脑（Windows / macOS）的无线桌面音乐歌词副屏与播放控制器。

电脑端通过 Windows SMTC（System Media Transport Controls）或 macOS MediaRemote / AppleScript 实时监听当前播放曲目，自动抓取同步歌词与专辑封面；Kobo 端通过局域网直连，基于 Linux Framebuffer (`/dev/fb0`) 与 FBInk 原生渲染界面，并在退出后无缝恢复原有阅读环境。

---

## 在线宣传片 & 交互体验

点击下方链接即可在浏览器中直接打开 **墨词 InkLyrics 交互宣传片 & 桌面模拟器**（支持自动播放 7 幕功能宣传片，也可点击「✦ 直接自由交互体验」或在网页中戳封面、点歌词、按物理翻页键切歌、切换彩墨/黑白/暗夜/Zen 与横竖屏）：

- 🌐 **网页在线交互（即点即开）**：[点击进入 InkLyrics 交互宣传片](https://htmlpreview.github.io/?https://github.com/THE-XSX/InkLyrics/blob/main/docs/index.html)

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

## 主要特性

- **跨平台媒体监听与反向控制（Windows & macOS）**
  - 自动读取当前媒体会话的歌名、歌手、专辑、播放状态、进度与封面（Windows 使用 SMTC；macOS 采用 `mediaremote-adapter` 全局流式监听 + AppleScript 自动降级双引擎）。
  - 支持在 Kobo 上直接控制播放/暂停、上一首、下一首以及点击/跳转播放进度（Seek）。
- **多源同步歌词与双语翻译**
  - 自动检索并智能评分匹配 **网易云音乐**、**QQ 音乐** 与 **LRCLib** 的 LRC 同步歌词及翻译歌词。
  - 支持歌词时间轴偏移微调（`±500 ms`），并内置墨水屏刷新的提前量补偿。
- **原生 E-Ink 渲染与低功耗通信**
  - Kobo 端采用静态编译的 Rust 程序，通过 `tiny-skia` + `ab_glyph` 直接绘制像素到 `/dev/fb0`，结合 FBInk 实现局部刷新与全刷去残影。
  - 电脑端通过 UDP 广播（`18924`）自动被 Kobo 发现，并使用 HTTP 长轮询（`18923`）低延迟推送状态变化与封面数据。
  - 电脑端以 Windows 系统托盘 / macOS 菜单栏图标后台运行（单实例互斥），支持菜单切换开机自启。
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
├── pc/                  # 电脑端 Rust 源码（支持 Windows / macOS）
│   ├── Cargo.toml
│   └── src/
│       ├── main.rs      # HTTP 服务 (:18923)、UDP 广播发现 (:18924) 与状态同步
│       ├── artwork.rs   # 410×410 RGB24 封面缩放与 Kaleido 3 主题色提取
│       ├── lyrics.rs    # 多平台歌词搜索、匹配评分与 LRC 解析
│       ├── media/       # 跨平台媒体会话抽象层
│       │   ├── mod.rs
│       │   ├── windows.rs # Windows SMTC 会话监听与媒体控制
│       │   └── macos.rs   # macOS MediaRemote Adapter + AppleScript 双引擎
│       └── tray/        # 跨平台托盘 / 菜单栏常驻与单实例管理
│           ├── mod.rs
│           ├── windows.rs # Windows 系统托盘菜单与注册表开机自启
│           └── macos.rs   # macOS 菜单栏图标、flock 单实例锁与 LaunchAgent 自启
├── macos/               # macOS 应用打包配置与脚本
│   ├── Info.plist       # App Bundle 元信息与本地网络/自动化权限声明
│   └── bundle_macos.sh  # 组装 InkLyrics.app、Ad-hoc 签名并生成 Universal DMG
├── .github/workflows/
│   ├── release.yml      # CI 与自动发版入口（检测 pc/Cargo.toml 版本号自动打标发布 Release）
│   ├── build-macos.yml  # GitHub Actions macOS Universal (arm64 + x86_64) 自动打包流程
│   ├── build-windows.yml # GitHub Actions Windows x64 自动编译与测试流程
│   └── build-kobo.yml   # GitHub Actions Kobo ARMv7 自动打包流程
├── docs/                # 单文件在线交互宣传片 (index.html) 与 README 截图 (images/)
│   ├── index.html       # 合并打包的单文件宣传片 & Kobo 模拟器（支持 htmlpreview / GitHub Pages）
│   └── images/          # 宣传片关键画面与 --dump-ui 实机渲染截图
├── promo/               # 交互式宣传片源码（HTML/CSS/JS 模块化源文件）
├── build_koboroot.py    # 交叉编译并打包 KoboRoot.tgz（通用全量包）与 InkLyrics-lite.zip（精简免重启包）
└── inklyrics.sh         # Kobo 端启动与退出恢复脚本（暂停/恢复 Nickel）
```

## 快速开始

### 1. 安装 Kobo 端

提供两种安装方式，按设备现状任选其一即可：

- **方式一：通用一键包 `KoboRoot.tgz`（适合未装过 NickelMenu / KOReader 的原厂设备）**
  1. 获取或构建安装包 `outputs/KoboRoot.tgz`（内置 NickelMenu v0.6.0、FBInk 与基础字体，且保留原有 NickelMenu 配置）。
  2. 用数据线连接 Kobo，将 `KoboRoot.tgz` 复制到设备根目录的 `.kobo/` 目录下（**无需解压**）。
  3. 安全弹出设备，Kobo 将自动重启并完成安装。
- **方式二：极简免重启包 `InkLyrics-lite.zip`（适合已安装 KOReader + NickelMenu 的设备）**
  1. 获取或构建 `outputs/InkLyrics-lite.zip`（仅约 `665 KB`，直接复用设备已有 `/mnt/onboard/.adds/koreader/` 下的 `fbink` 与字体）。
  2. 用数据线连接 Kobo，将 `InkLyrics-lite.zip` **解压到 Kobo 盘根目录**（合并其中的 `.adds/` 目录即可，**无需重启**）。

安装完成后，在 Kobo 菜单（NickelMenu）中点击 **`InkLyrics`** 即可进入歌词模式。

> 提示：若需使用更多中文字体，可将 `.ttf` / `.otf` 字体文件放入 Kobo 的 `/mnt/onboard/fonts/` 或 `/mnt/onboard/.adds/alpine/fonts/` 目录，程序会自动识别。

### 2. 运行电脑端

#### Windows 端
1. 确保 Windows 电脑与 Kobo 处于同一局域网（同一 Wi-Fi）。
2. 双击运行构建好的 `inklyrics-pc.exe`，程序将在右下角系统托盘常驻。
3. 首次运行时，如弹出 Windows 防火墙提示，请允许访问**专用网络**（需放行 `18923/TCP` 与 `18924/UDP` 端口）。
4. 打开任意支持 Windows 媒体控制（SMTC）的播放器开始播放音乐，Kobo 端将自动发现 PC 并同步显示。

#### macOS 端
1. 确保 Mac 与 Kobo 处于同一局域网（同一 Wi-Fi）。
2. 从 Releases 或 GitHub Actions 的 `InkLyrics-macOS-universal` Workflow Artifact 下载 `InkLyrics-macOS-universal.dmg`（支持 Apple Silicon 与 Intel 双架构），双击打开并将 `InkLyrics.app` 拖入「应用程序（`/Applications`）」。
3. **解除 Gatekeeper 隔离属性**（首次运行必做，因安装包采用 Ad-hoc 签名而未经 Apple 公证，直接双击可能提示“已损坏”或“无法验证开发者”）：
   ```bash
   xattr -cr /Applications/InkLyrics.app
   ```
4. 启动 `InkLyrics.app` 后，顶部菜单栏会出现唱片图标（无 Dock 图标）。
5. **授予“本地网络”与“自动化”权限**：
   - 在 macOS 15 Sequoia 及以上版本首次启动时，系统会弹出 **“允许 InkLyrics 查找并连接到本地网络上的设备”** 提示，请务必点击 **允许**（若误点拒绝，可前往 `系统设置 -> 隐私与安全性 -> 本地网络` 重新开启 `InkLyrics`），否则无法接收 Kobo 的局域网发现广播（`18924/UDP`）与请求（`18923/TCP`）。
   - 若系统提示授予 `osascript` / Apple Events “自动化”权限（用于兜底引擎读取或控制 Apple Music / Spotify），同样请选择 **允许**。

## 从源码构建

### 环境要求

- **Rust 工具链**（`cargo` / `rustup`）
- **Kobo 交叉编译目标**：`armv7-unknown-linux-musleabihf` 及对应的交叉编译工具链/链接器
- **Python 3.10+**（用于执行打包脚本 `build_koboroot.py`）
- **macOS 打包额外依赖**（仅构建 macOS App/DMG 时需要）：CMake、Xcode Command Line Tools（用于编译通用版 `MediaRemoteAdapter.framework`）

### 构建电脑端（Windows）

```powershell
cd pc
cargo build --release
```

生成的可执行文件位于 `pc/target/release/inklyrics-pc.exe`。

### 构建与打包 macOS 端（Universal）

仓库内置 `.github/workflows/release.yml`（统一调度 `build-macos.yml`、`build-windows.yml`、`build-kobo.yml`）：
- 推送到 `main` 分支时，自动执行 macOS、Windows、Kobo 三端构建与测试并上传 Artifact。
- 若 `pc/Cargo.toml` 中的版本号（如 `0.2.1`）尚未在远端创建对应 `v0.2.1` 标签，工作流会自动为当前提交创建标签并发布 GitHub Release（包含全部 4 份产物），**无需手动打 tag**；也仍兼容手动推送 `v*` 标签或网页端 `workflow_dispatch`。

若在本地 macOS 机器上打包，可参考工作流编译 `MediaRemoteAdapter.framework` 后执行：

```bash
cd pc && cargo build --release
cd ..
./macos/bundle_macos.sh \
  pc/target/release/inklyrics-pc \
  /path/to/MediaRemoteAdapter.framework \
  /path/to/mediaremote-adapter.pl \
  outputs
```

### 构建并打包 Kobo 端

在项目根目录运行：

```powershell
python build_koboroot.py
```

脚本会自动完成以下工作：
1. 调用 `cargo build --release --target armv7-unknown-linux-musleabihf` 编译 Kobo 端二进制。
2. 从 GitHub 下载（并缓存到 `.cache_deps/`）NickelMenu v0.6.0 及 KOReader 发行版中的 `fbink` 与 Noto/Droid 字体。
3. 同时生成通用全量包 `outputs/KoboRoot.tgz` 与 KOReader 精简包 `outputs/InkLyrics-lite.zip`。

如果已经提前编译好了 ARM 二进制文件，可跳过编译步骤直接打包（或加 `--lite-only` 仅生成精简包）：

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
- [mediaremote-adapter](https://github.com/ungive/mediaremote-adapter) — macOS 15.4+ 兼容的 MediaRemote 媒体会话桥接适配器
- Rust 社区生态：`tiny-skia`、`ab_glyph`、`ureq`、`serde`、`image`、`windows-rs`、`tray-icon`、`muda`、`objc2` 等

## 许可证

本项目基于 [GNU General Public License v3.0 (GPL-3.0)](LICENSE) 开源。
