# Gopeed Lite

<p align="center">
  <img src="ui/egui/assets/logo.svg" width="128" height="128" alt="Gopeed Lite logo">
</p>

> ## ⚠️ 纯 AI 修改声明（重要）
>
> **本项目是对上游 Gopeed 的纯 AI 修改版本，未经人工逐行审查、测试与安全评估，不具备可靠性保证。**
>
> - 可能存在功能错误、界面错乱、数据损坏、下载异常、性能问题或安全漏洞。
> - 可能破坏已有配置、任务记录或下载文件；使用前请自行备份 `~/.local/share/gopeed` 和下载目录。
> - 本版本与 Gopeed 官方无关，不是官方发行版；请不要把本版本的问题反馈给上游官方。
> - 本项目按 GPL-3.0 协议按“现状”提供，不附带任何明示或暗示担保。使用风险由使用者自行承担。

Gopeed Lite 是一个基于 Go 后端与 Rust/egui 桌面前端的 Linux 下载管理器，由上游 Gopeed 裁剪并重写桌面端而来。

## 项目来源与许可证

- 上游项目：[GopeedLab/gopeed](https://github.com/GopeedLab/gopeed)
- 基础提交：`main` 分支 `3feef67`（2026-12-20）
- 许可证：**GPL-3.0**，完整条款见 [LICENSE](LICENSE)；本衍生版本同样按 GPL-3.0 发布。
- 本仓库的修改、README 及新增脚本均由 AI 生成；没有上游官方背书。

## 对上游的主要修改

### 后端（Go）

- 保留 HTTP/HTTPS、FTP/FTPS/FTPES、HLS、BitTorrent、magnet、ed2k 下载能力，以及 REST API、配置、分类、脚本/Webhook、代理等核心功能。
- 移除桌面端插件/扩展体系及其相关运行时、WebView、FFI、扩展 API 路由和扩展工具代码。
- 新增 `cmd/desktop` 作为桌面端 sidecar 后端：仅监听 `127.0.0.1` 随机端口，通过标准输出报告监听地址，并由前端进程随生命周期管理。
- 桌面端不再集成更新检查、新版本提示与 updater 逻辑。

### 桌面端（Rust/egui）

- 删除原 Flutter 桌面界面，使用 Rust + egui 在 `ui/egui` 重写桌面前端。
- 对齐原桌面端的页面结构与布局：主窗口、任务筛选侧栏、任务卡片、创建任务子窗口、任务详情抽屉、下载进度子窗口、设置页。
- 实现明暗主题、8 种主题色、界面缩放和 20+ 语言资源。
- 桌面集成：
  - 常驻后台服务（`--service`）持有 Go sidecar、系统托盘和单实例 socket；egui 窗口（`--gui`）只负责界面
  - 关闭窗口只退出窗口进程，后台继续下载；点击托盘或再次启动会重新拉起窗口
  - 系统托盘（StatusNotifierItem）：显示/创建任务/全部开始/全部暂停/打开下载目录/设置/退出
  - 桌面通知（完成/失败，支持打开文件/目录；窗口打开期间生效）
  - 单实例与参数转发（Unix socket）
  - `gopeed://` URL 协议与 `.torrent`/magnet 关联
  - 自定义无边框标题栏与窗口按钮
  - 任务右键菜单、拖放 `.torrent`、剪贴板链接自动填充
  - 启动窗口模式（正常/最小化/托盘）、窗口尺寸与最大化状态记忆
  - 在 niri 等不支持最小化的合成器上自动隐藏最小化按钮
- 仅支持 Linux 桌面；不提供 Windows/macOS 桌面端。

### 测试与打包

- Go 后端保留原有单元测试，并可通过 `go test ./...`、`go vet ./...` 检查。
- Rust 前端使用 `egui_kittest` 做界面与交互测试；提供可显式运行的离屏截图检查。
- 新增本地打包脚本：
  - `scripts/package-desktop.sh`：生成两个二进制并排的 Linux 目录包和 `.tar.gz`
  - `scripts/package-pacman.sh`：生成 Arch/Garuda 可用的 `.pkg.tar.zst`
- 新增 Arch 打包文件：`packaging/arch/`

## 从 Gopeed / 旧版本迁移

本版本属于原 Gopeed 的后端数据兼容分支，但桌面端已被重写，迁移前请先备份数据。

### 保留的兼容标识

为避免破坏已有安装、脚本和数据，以下技术标识**没有改名**：

- 可执行文件：`gopeed-desktop`、`gopeed-server`
- Arch 包名：`gopeed-desktop`
- URL 协议：`gopeed://`
- 桌面文件名：`gopeed-desktop.desktop`
- 数据目录：`$XDG_DATA_HOME/gopeed`（默认 `~/.local/share/gopeed`）
- 单实例 socket：`gopeed-desktop.sock`（后台服务）；窗口 IPC：`gopeed-desktop-gui.sock`

只有**显示名称**改为 **Gopeed Lite**（窗口标题、托盘、通知、桌面项、设置页自启动项等）。

### 数据与配置

- Go 后端仍使用同一套存储目录和配置结构；如果从上游 Gopeed 迁移，可先备份后继续指向原数据目录：
  ```bash
  cp -a ~/.local/share/gopeed ~/.local/share/gopeed.backup
  ```
- 不想复用旧数据时可指定隔离目录：
  ```bash
  gopeed-desktop --storage-dir /tmp/gopeed-lite-test
  ```
- 默认下载目录仍由后端初始化逻辑设为 `~/Downloads`，可在设置页修改。
- 迁移前如果曾使用旧桌面端或旧安装路径，先关闭旧进程，避免两个后端同时占用同一存储目录。

### 桌面项与自启动

- 第一次从新二进制/新路径启动时，会重新写入 `~/.local/share/applications/gopeed-desktop.desktop`，将名称更新为 Gopeed Lite，并把 `Exec` 指向当前运行的可执行文件。
- 自启动文件遵循 `XDG_CONFIG_HOME`（默认 `~/.config`），路径为 `$XDG_CONFIG_HOME/autostart/gopeed-desktop.desktop`。启动时如果已开启开机自启动，会自动用当前可执行文件刷新该文件（旧文件无需在设置页手动重开关）。
- 移动了可执行文件位置的话，需要从新位置再启动一次，即可同时刷新桌面项和自启动项路径。

## 下载（无需本地工具链）

GitHub Actions 会自动构建 Linux 版本并发布到 Releases 页面：

- **Releases**：<https://github.com/nuzutetsu007/gopeed-lite/releases>
- 便携包：`gopeed-lite-linux-x86_64.tar.gz`
- Arch/Garuda 包：`gopeed-desktop-2.1.1-*.pkg.tar.zst`

下载便携包后解压运行：

```bash
tar xzf gopeed-lite-linux-x86_64.tar.gz
cd gopeed-desktop-linux-x86_64
./gopeed-desktop
```

也可以直接安装 pacman 包：

```bash
sudo pacman -U gopeed-desktop-*.pkg.tar.zst
```

推送 `v*` 标签或手动运行 `release` 工作流会触发自动构建并上传产物；平时不需要在本机保留 Go/Rust 工具链。

## 构建与运行

### 环境要求

1. Go 1.27.4 或兼容的新版本
2. Rust stable
3. Linux 桌面开发库（X11/Wayland、OpenGL/EGL）

### 源码运行

```bash
cd ui/egui
cargo run --release
```

`ui/egui/build.rs` 会在首次构建时把 `cmd/desktop` 编译到 `ui/egui/resources/gopeed-server`。也可以通过 `GOPEED_SERVER_BIN` 复用已有 sidecar 二进制。

### 常用命令

```bash
gopeed-desktop                              # 启动/打开窗口
gopeed-desktop --hidden                     # 只启动后台服务与托盘，不打开窗口
gopeed-desktop --storage-dir /tmp/gopeed-test
gopeed-desktop --server http://127.0.0.1:9999
gopeed-desktop 'https://example.com/a.zip'
gopeed-desktop --quit                       # 退出后台服务、托盘和窗口
```

后台服务会在首次启动时与调用终端分离；关闭窗口后进程仍在后台运行，点击托盘图标或再次执行 `gopeed-desktop` 即可重新打开窗口。

## 打包

### 便携目录包

```bash
./scripts/package-desktop.sh
```

产物位于 `dist/gopeed-desktop-linux-x86_64/` 和同名 `.tar.gz`。两个二进制必须放在同一目录中：Rust 前端会自动在自身目录查找 `gopeed-server`。

### Arch/Garuda pacman 包

```bash
./scripts/package-pacman.sh
sudo pacman -U dist/gopeed-desktop-*.pkg.tar.zst
```

包会安装 `/usr/bin/gopeed-desktop`、`/usr/bin/gopeed-server`、桌面项、hicolor 图标和许可证文件。

## 命令行工具（上游保留）

```bash
go build -o gopeed ./cmd/gopeed
gopeed -D ./downloads https://example.com/demo.zip
gopeed resolve https://example.com/demo.zip
```

## 测试与检查

```bash
go test ./...
go vet ./...
cd ui/egui
cargo fmt -- --check
cargo clippy --all-targets -- -D warnings
cargo test
# 可选的离屏视觉检查（生成 PNG 到 /tmp/gopeed-visual）
GOPEED_SCREENSHOT_DIR=/tmp/gopeed-visual cargo test render_visual_check_screenshots -- --ignored
```

## 已知限制

- 仅支持 Linux。
- 不包含插件/扩展系统。
- 桌面端不包含更新检查、新版本提示和 updater。
- 桌面通知目前在窗口打开时由 egui 前端发出；关闭窗口后后台下载继续，但不会弹出新的任务完成通知。
- 相比原 Flutter 桌面端，部分非核心页面（例如 BT/ed2k 统计展示）为简化实现。
- **本项目为纯 AI 修改，不保证任何可靠性；遇到问题请先备份数据并自行排查。**

## GitHub 发布与 GPL-3.0 合规提示

GPL-3.0 允许修改、再分发并上传到 GitHub，但发布时需要满足以下条件：

1. 保留 `LICENSE`（GPL-3.0）及原有版权声明，不得移除或改成限制性协议。
2. 清楚标注这是修改版（本 README 的纯 AI 修改声明即可作为说明的一部分）。
3. 发布二进制时，需要提供可获取的完整对应源码（通常直接链接同一仓库/同一 tag 的源码）。
4. 不附加额外法律限制或技术限制阻止接收者行使 GPL 权利。
5. GPL 不授予项目名称/商标使用权；本仓库已改名为 Gopeed Lite，并明确与官方无关，避免误导。
6. 如果打包了第三方依赖二进制，建议同时附带/生成第三方许可证清单（MIT/BSD/Apache 等通常要求保留版权与许可声明）。

## 许可证

GPL-3.0，详见 [LICENSE](LICENSE)。本项目按“现状”提供，不附带任何担保；纯 AI 修改版本的使用风险由使用者自行承担。
