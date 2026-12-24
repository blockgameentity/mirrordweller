<div align="center">

# <img src="images/brand/VRCX-0.png" alt="Mirrordweller Logo" width="25"> Mirrordweller

### フレンドを見守るのはおまかせ。あなたは鏡をどうぞ。

[English](README.md) | [Français](README.fr-FR.md) | [简体中文](README.zh-CN.md) | [繁體中文](README.zh-Hant.md) | 日本語 | [한국어](README.ko-KR.md)

[![License](https://img.shields.io/badge/license-GPL--3.0-4c566a?style=flat&labelColor=1f2328)](LICENSE)

Windows · macOS · Linux

![Mirrordweller](images/screenshots/now.webp)

</div>

VRChat のためのデスクトップツール。フレンドのオンライン状況や居場所の確認、出会った人や訪れたワールドの記録、お気に入りの整理など。

Mirrordweller は [VRCX-0](https://github.com/Map1en/VRCX-0) のフォークです。VRCX-0 は、元 VRCX メンテナーの一人がゼロから書き直した [VRCX](https://github.com/vrcx-team/VRCX) です。Rust で再構築し、より速く、より軽く。何年分の記録があっても快適なままです。

## 主な特徴

- **何年分の記録でも快適** — VRCX が重くなるデータ量でも、Mirrordweller なら軽快。低スペック PC や NAS クラスの小型 PC でも動作
- **メモリ使用量は VRCX の約 50%〜70% 減**
- **バックグラウンドモードならメモリ数十 MB**、主要機能はそのまま動作
- **スムーズな乗り換え** — VRCX のデータベースと設定を自動インポート。VRCX 側のデータベースには手を加えないので、いつでも戻せます

### VRCX にない機能

- **アクティビティ** — 訪れたワールド、一緒にいた人、そのときのスクリーンショットをタイムラインで振り返り。よく見かける人もひと目で
- **サイドバーモード** — 細いサイドバーでフレンドの動きをいつでもチェック。Windows・macOS では画面端で自動的に隠せます
- **デスクトップのオーバーレイ** — デスクトップモードのプレイヤー向けに、最近の通知を小さなウィンドウで表示。システム通知の代わりに。Windows のみ
- **ワールドをサイドバーに固定** — そのワールドの公開インスタンスやフレンドの居場所をいつでも確認し、そのまま参加
- **ショートカット** — よく使う操作はマウスなしで。Windows ではグローバルショートカットにも対応
- **ロック** — パスコードで画面をロックし、プライバシーを保護
- **共有** — ワールドコレクション・ワールド・アバター・インスタンスの共有リンクを作成
- **ゲームログの補完** — Mirrordweller を起動していなかった間のゲームログを、VRChat 自身のログから取り戻せます
- **チャットボックス** — [VRCOSC](https://github.com/VolcanicArts/VRCOSC) のようなチャットボックス機能を内蔵。別アプリを立ち上げなくても、ステータスや再生中の曲を順番に表示。送るメッセージの自動翻訳にも対応

### 上級者向け

- **MCP サーバー** — 外部の AI ツールからローカルのソーシャルデータを直接活用
- **アプリ連携 API** — 外部アプリにゲーム中のデータをリアルタイムで提供。[詳細（英語）](guides/integration-api.md)
- **ヘッドレスモード** — UI なしで動作。[詳細（英語）](guides/headless.md)

### VRCX との違い

| 機能                           | VRCX                                                             | Mirrordweller（+ は追加分）                                                                              |
| ------------------------------ | ---------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------- |
| **ソーシャルオートメーション** | 一人かどうかでステータスを切り替え；招待リクエストに自動返信     | + 時間ルール、優先度付きの複数状況ルール、終了時に元のステータスへ復元                                   |
| **通知**                       | デスクトップ・読み上げ・XSOverlay・OVR Toolkit・手首オーバーレイ | + デスクトップのオーバーレイ、Discord 互換 Webhook、通知の一時停止；全チャンネルでイベントごとに絞り込み |
| **VR オーバーレイ**            | ブラウザ描画（100 MB 以上）；OpenVR                              | + ネイティブ描画（数十 MB）；OpenXR（**WiVRn で実機確認済み**）                                          |
| スクリーンショット             | メタデータの表示と検索                                           | + グリッド表示、お気に入り、一括管理、ZIP 書き出し、フレーム加工、Discord へ送信                         |
| アバター詳細                   | パフォーマンスランクとファイルサイズ                             | + 詳細なパフォーマンス指標をプラットフォームごとの上限と比較                                             |
| バックアップ                   | VRChat のレジストリ設定                                          | + データベースの定期バックアップ、ワンクリック復元                                                       |
| フレンドの現在地               | 同じインスタンスごとにまとめて表示                               | + ワールド表示                                                                                           |
| グループ管理                   | 公開設定は 1 件ずつ                                              | + 一括退出・一括公開設定；プレイヤーリストにグループロールを表示                                         |
| テーマ                         | 内蔵テーマ、カスタム CSS ファイル                                | + コミュニティテーマ、背景画像、アプリ内 CSS 編集、アクセントカラー                                      |
| 複数アカウント                 | 全アカウントのゲームログが混在                                   | ゲームログはアカウントごとに保存；別アカウントで VRChat を遊んでもお互いに影響なし                       |

VRCX のそのほかの機能も、Mirrordweller にほぼ揃っています。

## インストール

まだインストーラーはありません。Nix で実行するか、[ソースからビルド](#ソースからビルド)してください。

```bash
nix run github:blockgameentity/mirrordweller
```

## プライバシー

Mirrordweller は品質向上のため、匿名の利用データを送信します。送信するのはランダムに生成したインストール ID と必要最小限の情報だけで、個人に関わる情報は送信前に取り除きます。送信先は Mirrordweller ではなく、VRCX-0 プロジェクトのサーバー（`stats.vrcx-0.dev`）です。初期設定ではオンになっており、**設定 → 詳細 → 品質向上のための匿名データ送信** からオフにできます。オフにしても、利用中のインストール数を把握するため、アップデートのたびに基本的な記録を 1 件だけ送信します。ご了承いただけない場合は、本ソフトウェアのご利用をお控えください。

## フィードバック

- VRCX-0（フォーク元）のコミュニティ：[Discord](https://discord.gg/fehKP3SVPN)
- 不具合報告・機能リクエスト：[GitHub Issues](https://github.com/blockgameentity/mirrordweller/issues)
- VRCX-0 の開発ブログ：[blog.vrcx-0.dev](https://blog.vrcx-0.dev/ja/)

## 技術構成

- ビジネスロジック、VRChat プロトコル、データ保存、バックグラウンド処理はすべて約 30 の crate からなる Rust ワークスペースが担い、Rune で描画する画面は表示に専念
- デスクトップ版、ヘッドレスモード、MCP サーバー、AI アシスタントが同じランタイムで動作
- WebView は不使用。画面も Rust で書かれ、ランタイムを直接呼び出し
- レイヤー間の境界は CI のアーキテクチャテストで担保
- VR オーバーレイはネイティブ描画で、OpenVR と OpenXR の両方に対応

詳しくは [ARCHITECTURE.md](ARCHITECTURE.md)（英語）をご覧ください。

## ソースからビルド

以下の手順は、Mirrordweller の開発に参加する場合や、ローカルでビルドする場合に使用します。コントリビュートする前に [CONTRIBUTING.md](CONTRIBUTING.md) をご覧ください。

必要なもの：rustup 経由でインストールした安定版 Rust ツールチェーン。
Windows の場合は、**Visual Studio Build Tools** をインストールし、**「C++ によるデスクトップ開発」** を選択してください。
Linux の場合は、次のシステムパッケージ（Debian / Ubuntu での名前）もインストールしてください：`clang cmake pkg-config libasound2-dev libdbus-1-dev libfontconfig1-dev libssl-dev libxkbcommon-dev`。

```bash
git clone https://github.com/blockgameentity/mirrordweller
cd mirrordweller

cargo run --release -p mirrordweller
```

## ライセンス

Mirrordweller は GNU General Public License v3.0（GPLv3）の下で公開されています。

Mirrordweller は VRChat Inc. の公認を受けたものではありません。VRChat および関連するすべての名称・ロゴは VRChat Inc. の商標または登録商標です。
