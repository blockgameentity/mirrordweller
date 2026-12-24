<div align="center">

# <img src="images/brand/VRCX-0.png" alt="Mirrordweller Logo" width="25"> Mirrordweller

### 它看好友，你看鏡子。

[English](README.md) | [Français](README.fr-FR.md) | [简体中文](README.zh-CN.md) | 繁體中文 | [日本語](README.ja-JP.md) | [한국어](README.ko-KR.md)

[![License](https://img.shields.io/badge/license-GPL--3.0-4c566a?style=flat&labelColor=1f2328)](LICENSE)

Windows · macOS · Linux

![Mirrordweller](images/screenshots/now.webp)

</div>

VRChat 桌面輔助工具：查看好友上線狀態與所在位置、記錄遇過的人和去過的世界、管理收藏等。

Mirrordweller 是 [VRCX-0](https://github.com/Map1en/VRCX-0) 的分支。VRCX-0 是 [VRCX](https://github.com/vrcx-team/VRCX) 的完全重寫版本，由 VRCX 前任維護者之一開發。以 Rust 重建，更快、更輕，多年累積的資料依然流暢。

## 主要特點

- **多年紀錄依然流暢** — VRCX 明顯變卡的資料量，Mirrordweller 依然流暢；老電腦、NAS 級小主機也能執行
- **記憶體用量比 VRCX 低約 50%–70%**
- **背景模式僅需數十 MB 記憶體**，核心功能照常運作
- **無縫遷移** — 自動匯入 VRCX 資料庫與設定，不更動 VRCX 原有資料庫，隨時可以切換回去

### VRCX 沒有的功能

- **活動** — 依時間軸回顧每次去過的世界、同房的人與當時的截圖；還能看到常遇見的路人
- **側欄模式** — 以窄側欄隨時留意好友動態；Windows、macOS 支援貼邊自動隱藏
- **桌面疊加介面** — 為桌面模式玩家準備的通知小視窗，取代系統通知；僅限 Windows
- **固定世界到側欄** — 隨時查看該世界的公開房間與好友所在房間，直接加入
- **快捷鍵** — 常用操作不必碰滑鼠；Windows 支援全域快捷鍵
- **鎖定** — 密碼鎖定介面，保護你的隱私
- **分享** — 世界收藏集、世界、角色、房間皆可產生分享連結
- **補錄遊戲紀錄** — 從 VRChat 本身的紀錄檔補回 Mirrordweller 未執行期間的遊戲紀錄
- **Chatbox** — 內建類似 [VRCOSC](https://github.com/VolcanicArts/VRCOSC) 的 Chatbox 功能，不必另開軟體：輪播狀態與正在播放的歌曲，送出的訊息可自動翻譯

### 進階

- **MCP 伺服器** — 讓外部 AI 工具直接使用你的本機社交資料
- **整合 API** — 為第三方應用程式提供遊戲內即時資料，詳見 [進階文件](guides/integration-api.md)（英文）
- **無介面模式（Headless）** — 無介面執行，詳見 [進階文件](guides/headless.md)（英文）

### 與 VRCX 的差異

| 功能           | VRCX                                           | Mirrordweller（+ 為新增）                                         |
| -------------- | ---------------------------------------------- | ----------------------------------------------------------------- |
| **社交自動化** | 依是否獨處切換狀態；自動回覆加入申請           | + 定時規則、多條情境規則與優先順序、結束後還原原本狀態            |
| **通知**       | 桌面、語音、XSOverlay、OVR Toolkit、腕部懸浮層 | + 桌面疊加介面、Discord Webhook、勿擾模式；所有通道依事件獨立篩選 |
| **VR 懸浮層**  | 瀏覽器算繪（100 MB+）；OpenVR                  | + 原生算繪（數十 MB）；OpenXR（**WiVRn 實測通過**）               |
| 螢幕截圖       | 檢視與搜尋中繼資料                             | + 格狀檢視、收藏、批次管理、匯出 ZIP、加框、傳送到 Discord        |
| 角色資訊       | 效能等級、檔案大小                             | + 完整效能指標，對照各平台上限                                    |
| 備份           | VRChat 登錄檔設定                              | + 資料庫定期備份、一鍵還原                                        |
| 好友位置       | 依同一房間分組                                 | + 世界檢視                                                        |
| 群組管理       | 逐一設定可見性                                 | + 批次退出、批次設定可見性；玩家列表顯示群組身分組                |
| 主題           | 內建主題、自訂 CSS 檔案                        | + 社群主題、背景圖片、應用程式內 CSS 編輯、強調色                 |
| 多帳號         | 多帳號遊戲紀錄混在一起                         | 遊戲紀錄依帳號分開儲存；用另一個帳號玩 VRChat 時互不影響          |

VRCX 的其他功能，Mirrordweller 也幾乎都有。

## 安裝

目前尚無安裝檔，請透過 Nix 執行，或[從原始碼建置](#從原始碼建置)。

```bash
nix run github:blockgameentity/mirrordweller
```

## 隱私

為了改進軟體，Mirrordweller 會收集匿名使用資訊，僅包含隨機產生的安裝 ID 與必要資訊，敏感內容在傳送前皆會去識別化。資料會傳送到 VRCX-0 專案的伺服器（`stats.vrcx-0.dev`），而不是 Mirrordweller。此功能預設開啟，可在 **設定 → 進階 → 收集匿名使用資訊** 中關閉。關閉後，每次更新仍會傳送一筆基本紀錄，用於統計活躍安裝數；若無法接受，建議不要使用本軟體。

## 回饋與交流

- VRCX-0（上游）社群：[Discord](https://discord.gg/fehKP3SVPN)
- 問題回報與功能建議：[GitHub Issues](https://github.com/blockgameentity/mirrordweller/issues)
- VRCX-0 開發 blog：[blog.vrcx-0.dev](https://blog.vrcx-0.dev/zh/)

## 技術架構

- 商業邏輯、VRChat 協定、儲存與背景工作全部由約 30 個 crate 組成的 Rust 工作區負責，由 Rune 繪製的介面只負責算繪
- 桌面版、無介面模式、MCP 伺服器與 AI 助理共用同一套執行環境
- 不使用 WebView：介面同樣以 Rust 撰寫，直接呼叫執行環境
- 分層邊界由 CI 中的架構測試強制把關
- VR 懸浮層原生算繪，同時支援 OpenVR 與 OpenXR

完整說明請見 [ARCHITECTURE.md](ARCHITECTURE.md)（英文）。

## 從原始碼建置

以下步驟適用於參與開發，或在本機自行建置 Mirrordweller。參與貢獻前，請先閱讀 [CONTRIBUTING.md](CONTRIBUTING.md)。

依賴：透過 rustup 安裝的穩定版 Rust 工具鏈。
Windows 使用者還需安裝 **Visual Studio Build Tools**，並勾選 **“使用 C++ 的桌面開發”**。
Linux 使用者還需安裝以下系統套件（Debian / Ubuntu 套件名稱）：`clang cmake pkg-config libasound2-dev libdbus-1-dev libfontconfig1-dev libssl-dev libxkbcommon-dev`。

```bash
git clone https://github.com/blockgameentity/mirrordweller
cd mirrordweller

cargo run --release -p mirrordweller
```

## 授權條款

Mirrordweller 採用 GNU General Public License v3.0（GPLv3）授權。

Mirrordweller 未獲 VRChat Inc. 認可或背書。VRChat 及所有相關標誌均為 VRChat Inc. 的商標或註冊商標。
