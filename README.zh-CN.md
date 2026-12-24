<div align="center">

# <img src="images/brand/VRCX-0.png" alt="Mirrordweller Logo" width="25"> Mirrordweller

### 它看好友，你看镜子。

[English](README.md) | [Français](README.fr-FR.md) | 简体中文 | [繁體中文](README.zh-Hant.md) | [日本語](README.ja-JP.md) | [한국어](README.ko-KR.md)

[![License](https://img.shields.io/badge/license-GPL--3.0-4c566a?style=flat&labelColor=1f2328)](LICENSE)

Windows · macOS · Linux

![Mirrordweller](images/screenshots/now.webp)

</div>

VRChat 桌面辅助工具：查看好友在线状态和所在位置、记录遇到过的人和去过的世界、管理收藏等。

Mirrordweller 是 [VRCX-0](https://github.com/Map1en/VRCX-0) 的分支。VRCX-0 是 [VRCX](https://github.com/vrcx-team/VRCX) 的完全重写版本，由 VRCX 前维护者之一开发。基于 Rust 重建，更快、更轻，多年积累的数据依然流畅。

## 主要特点

- **多年记录依然流畅** — VRCX 明显变卡的数据量，Mirrordweller 依然流畅；低配电脑、NAS 级小主机也能运行
- **内存占用比 VRCX 低约 50%–70%**
- **后台模式仅需几十 MB 内存**，核心功能照常运行
- **无缝迁移** — 自动导入 VRCX 数据库和设置，不改动 VRCX 原有数据库，随时可以切换回去

### VRCX 没有的功能

- **活动** — 按时间线回看每次去过的世界、同房的人和当时的截图；还能看到常遇见的路人
- **侧栏模式** — 以窄侧栏随时关注好友动态；Windows、macOS 支持贴边自动隐藏
- **桌面叠加界面** — 为桌面模式玩家准备的通知小窗，替代系统通知；仅限 Windows
- **固定世界到侧边栏** — 随时查看该世界的公开房间和好友所在房间，直接加入
- **快捷键** — 常用操作无需鼠标；Windows 支持全局热键
- **锁定** — 密码锁定界面，保护你的隐私
- **分享** — 世界合集、世界、模型、房间均可生成分享链接
- **补录游戏日志** — 从 VRChat 自身的日志补回 Mirrordweller 未运行期间的游戏日志
- **Chatbox** — 内置类似 [VRCOSC](https://github.com/VolcanicArts/VRCOSC) 的 Chatbox 功能，无需另开软件：轮播状态和正在播放的歌曲，发送的消息可自动翻译

### 进阶

- **MCP 服务器** — 让外部 AI 工具直接使用你的本地社交数据
- **集成 API** — 为第三方应用提供游戏内实时数据，详见 [进阶文档](guides/integration-api.md)（英文）
- **无头模式（Headless）** — 无界面运行，详见 [进阶文档](guides/headless.md)（英文）

### 与 VRCX 的对比

| 功能           | VRCX                                           | Mirrordweller（+ 为新增）                                         |
| -------------- | ---------------------------------------------- | ----------------------------------------------------------------- |
| **社交自动化** | 按是否独处切换状态；自动回复加入请求           | + 定时规则、多条情境规则与优先级、结束后恢复原状态                |
| **通知**       | 桌面、语音、XSOverlay、OVR Toolkit、腕部悬浮层 | + 桌面叠加界面、Discord Webhook、勿扰模式；所有通道按事件独立筛选 |
| **VR 悬浮层**  | 浏览器渲染（100 MB+）；OpenVR                  | + 原生渲染（几十 MB）；OpenXR（**WiVRn 实测通过**）               |
| 截图           | 查看和搜索元数据                               | + 网格视图、收藏、批量管理、ZIP 导出、加框、发送到 Discord        |
| 模型详情       | 性能等级、文件大小                             | + 完整性能指标，对照各平台上限                                    |
| 备份           | VRChat 注册表设置                              | + 数据库定时备份、一键恢复                                        |
| 好友位置       | 按同一房间分组                                 | + 世界视图                                                        |
| 群组管理       | 逐个设置可见性                                 | + 批量退出、批量设置可见性；玩家列表显示群组身份组                |
| 主题           | 内置主题、自定义 CSS 文件                      | + 社区主题、背景图片、应用内 CSS 编辑、强调色                     |
| 多账号         | 多账号游戏日志混在一起                         | 游戏日志按账号分开存储；用另一个账号玩 VRChat 时互不影响          |

VRCX 的其他功能，Mirrordweller 也基本都有。

## 安装

暂无安装包，请通过 Nix 运行，或[从源码构建](#从源码构建)。

```bash
nix run github:blockgameentity/mirrordweller
```

## 隐私

为了改进软件，Mirrordweller 会收集匿名使用信息，只包括随机生成的安装 ID 和必要信息，敏感内容在发送前都会脱敏。数据发送到 VRCX-0 项目的服务器（`stats.vrcx-0.dev`），而不是 Mirrordweller。此功能默认开启，可在 **设置 → 高级 → 启用诊断数据收集（匿名）** 中关闭。关闭后，每次更新仍会发送一条基础记录，用于统计活跃安装数；如果无法接受，建议不要使用本软件。

## 反馈与交流

- VRCX-0（上游）社区：[Discord](https://discord.gg/fehKP3SVPN)
- 问题反馈与功能建议：[GitHub Issues](https://github.com/blockgameentity/mirrordweller/issues)
- VRCX-0 开发 blog：[blog.vrcx-0.dev](https://blog.vrcx-0.dev/zh/)

## 技术架构

- 业务逻辑、VRChat 协议、存储和后台任务全部由约 30 个 crate 组成的 Rust 工作区负责，由 Rune 绘制的界面只负责渲染
- 桌面版、无头模式、MCP 服务器和 AI 助手共用同一套运行时
- 不使用 WebView：界面同样由 Rust 编写，直接调用运行时
- 分层边界由 CI 中的架构测试强制保证
- VR 悬浮层原生渲染，同时支持 OpenVR 和 OpenXR

完整说明见 [ARCHITECTURE.md](ARCHITECTURE.md)（英文）。

## 从源码构建

以下步骤适用于参与开发或在本地自行构建 Mirrordweller。参与贡献前，请先阅读 [CONTRIBUTING.md](CONTRIBUTING.md)。

依赖：通过 rustup 安装的稳定版 Rust 工具链。
Windows 用户还需安装 **Visual Studio Build Tools**，并勾选 **"使用 C++ 的桌面开发"**。
Linux 用户还需安装以下系统依赖（Debian / Ubuntu 包名）：`clang cmake pkg-config libasound2-dev libdbus-1-dev libfontconfig1-dev libssl-dev libxkbcommon-dev`。

```bash
git clone https://github.com/blockgameentity/mirrordweller
cd mirrordweller

cargo run --release -p mirrordweller
```

## 许可

Mirrordweller 采用 GNU General Public License v3.0（GPLv3）授权。

Mirrordweller 未获 VRChat Inc. 认可或背书。VRChat 及所有相关标识均为 VRChat Inc. 的商标或注册商标。
