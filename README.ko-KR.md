<div align="center">

# <img src="images/brand/VRCX-0.png" alt="Mirrordweller Logo" width="25"> Mirrordweller

### 친구는 앱이 지켜볼게요. 당신은 거울을 보세요.

[English](README.md) | [Français](README.fr-FR.md) | [简体中文](README.zh-CN.md) | [繁體中文](README.zh-Hant.md) | [日本語](README.ja-JP.md) | 한국어

[![License](https://img.shields.io/badge/license-GPL--3.0-4c566a?style=flat&labelColor=1f2328)](LICENSE)

Windows · macOS · Linux

![Mirrordweller](images/screenshots/now.webp)

</div>

VRChat 데스크톱 도우미. 친구의 접속 상태와 위치를 확인하고, 만난 사람과 방문한 월드를 기록하고, 즐겨찾기를 관리하는 등 다양한 기능을 제공합니다.

Mirrordweller는 [VRCX-0](https://github.com/Map1en/VRCX-0)의 포크입니다. VRCX-0은 VRCX의 이전 유지보수 담당자 중 한 명이 처음부터 다시 만든 [VRCX](https://github.com/vrcx-team/VRCX)입니다. Rust로 재구축해 더 빠르고 가벼우며, 몇 년치 기록이 쌓여도 쾌적합니다.

## 주요 특징

- **몇 년치 기록도 쾌적하게** — VRCX가 느려지는 데이터양도 Mirrordweller에서는 쾌적하게 동작하며, 저사양 PC나 NAS급 미니 PC에서도 실행 가능
- **VRCX 대비 메모리 약 50%–70% 절감**
- **백그라운드 모드는 메모리 수십 MB**, 핵심 기능은 그대로 동작
- **간편한 마이그레이션** — VRCX 데이터베이스와 설정을 자동으로 가져오며, VRCX 쪽 데이터베이스는 수정하지 않아 언제든 되돌아갈 수 있음

### VRCX에 없는 기능

- **활동** — 방문한 월드, 함께 있던 사람, 당시 스크린샷을 타임라인으로 돌아보기. 자주 마주친 사람도 확인 가능
- **사이드바 모드** — 좁은 사이드바로 친구 동향을 언제든 확인. Windows·macOS에서는 화면 가장자리 자동 숨김 지원
- **데스크톱 오버레이** — 데스크톱 모드 플레이어를 위한 알림 미니 창으로 시스템 알림을 대체. Windows 전용
- **월드 사이드바 고정** — 해당 월드의 공개 인스턴스와 친구가 있는 인스턴스를 언제든 확인하고 바로 참가
- **단축키** — 자주 쓰는 동작을 마우스 없이. Windows는 전역 단축키 지원
- **잠금** — 비밀번호로 화면을 잠가 개인정보 보호
- **공유** — 월드 컬렉션·월드·아바타·인스턴스 공유 링크 생성
- **게임 로그 보충** — Mirrordweller가 꺼져 있던 동안의 게임 로그를 VRChat 자체 로그에서 보충
- **채팅박스** — [VRCOSC](https://github.com/VolcanicArts/VRCOSC) 같은 채팅박스 기능을 내장해 별도 앱 없이 사용. 상태와 재생 중인 곡을 번갈아 표시하고, 보내는 메시지 자동 번역 지원

### 고급 사용자용

- **MCP 서버** — 외부 AI 도구에서 로컬 소셜 데이터를 직접 활용
- **통합 API** — 서드파티 앱에 게임 중 데이터를 실시간 제공. [자세히 보기 (영어)](guides/integration-api.md)
- **헤드리스 모드** — UI 없이 실행. [자세히 보기 (영어)](guides/headless.md)

### VRCX와의 차이

| 기능            | VRCX                                             | Mirrordweller (+ 는 추가된 기능)                                                       |
| --------------- | ------------------------------------------------ | -------------------------------------------------------------------------------------- |
| **소셜 자동화** | 혼자 여부에 따라 상태 전환; 참가 요청 자동 응답  | + 시간 규칙, 우선순위가 있는 여러 상황 규칙, 종료 시 이전 상태로 복원                  |
| **알림**        | 데스크톱·TTS·XSOverlay·OVR Toolkit·손목 오버레이 | + 데스크톱 오버레이, Discord 호환 Webhook, 방해 금지 모드; 모든 채널에서 이벤트별 필터 |
| **VR 오버레이** | 브라우저 렌더링(100 MB 이상); OpenVR             | + 네이티브 렌더링(수십 MB); OpenXR(**WiVRn에서 실기기 테스트 완료**)                   |
| 스크린샷        | 메타데이터 보기·검색                             | + 그리드 보기, 즐겨찾기, 일괄 관리, ZIP 내보내기, 프레임, Discord로 보내기             |
| 아바타 상세     | 성능 등급과 파일 크기                            | + 상세 성능 지표를 플랫폼별 상한과 비교                                                |
| 백업            | VRChat 레지스트리 설정                           | + 데이터베이스 정기 백업, 원클릭 복원                                                  |
| 친구 위치       | 같은 인스턴스별로 묶어 표시                      | + 월드 보기                                                                            |
| 그룹 관리       | 공개 설정은 하나씩                               | + 일괄 탈퇴·일괄 공개 설정; 플레이어 목록에 그룹 역할 표시                             |
| 테마            | 내장 테마, 커스텀 CSS 파일                       | + 커뮤니티 테마, 배경 이미지, 앱 내 CSS 편집, 강조색                                   |
| 여러 계정       | 모든 계정의 게임 로그가 한데 섞임                | 게임 로그를 계정별로 따로 저장; 다른 계정으로 VRChat을 플레이해도 서로 영향 없음       |

VRCX의 나머지 기능도 Mirrordweller에 대부분 있습니다.

## 설치

아직 설치 파일이 없습니다. Nix로 실행하거나 [소스에서 빌드](#소스에서-빌드)하세요.

```bash
nix run github:blockgameentity/mirrordweller
```

## 개인정보

Mirrordweller는 앱 개선을 위해 익명 사용 정보를 수집합니다. 무작위로 생성된 설치 ID와 꼭 필요한 정보만 보내며, 민감한 정보는 전송 전에 제거됩니다. 정보는 Mirrordweller가 아닌 VRCX-0 프로젝트의 서버(`stats.vrcx-0.dev`)로 전송됩니다. 기본으로 켜져 있으며 **설정 → 고급 → 익명 사용 정보 수집**에서 끌 수 있습니다. 꺼 두어도 활성 설치 수를 집계하기 위해 업데이트할 때마다 기본 기록 1건은 전송됩니다. 이에 동의하기 어렵다면 본 소프트웨어 사용을 권하지 않습니다.

## 피드백

- VRCX-0(원본 프로젝트) 커뮤니티: [Discord](https://discord.gg/fehKP3SVPN)
- 버그 제보 및 기능 요청: [GitHub Issues](https://github.com/blockgameentity/mirrordweller/issues)
- VRCX-0 개발 블로그: [blog.vrcx-0.dev](https://blog.vrcx-0.dev/en/)

## 기술 구조

- 비즈니스 로직, VRChat 프로토콜, 데이터 저장, 백그라운드 작업은 모두 약 30개 crate로 이루어진 Rust 워크스페이스가 담당하고, Rune으로 그리는 화면은 렌더링만 맡습니다
- 데스크톱 앱, 헤드리스 모드, MCP 서버, AI 어시스턴트가 같은 런타임을 공유합니다
- 웹뷰를 쓰지 않습니다. 화면도 Rust로 작성되어 런타임을 직접 호출합니다
- 레이어 간 경계는 CI의 아키텍처 테스트로 강제합니다
- VR 오버레이는 네이티브로 렌더링하며 OpenVR와 OpenXR을 모두 지원합니다

자세한 내용은 [ARCHITECTURE.md](ARCHITECTURE.md)(영어)를 참고하세요.

## 소스에서 빌드

다음 단계는 Mirrordweller 개발에 참여하거나 로컬에서 직접 빌드할 때 사용합니다. 기여하기 전에 [CONTRIBUTING.md](CONTRIBUTING.md)를 확인하세요.

필요 사항: rustup을 통해 설치한 안정 버전 Rust 툴체인.
Windows에서는 **Visual Studio Build Tools**를 설치하고 **"C++를 사용한 데스크톱 개발"** 을 선택해야 합니다.
Linux에서는 다음 시스템 패키지(Debian/Ubuntu 이름)도 설치해야 합니다: `clang cmake pkg-config libasound2-dev libdbus-1-dev libfontconfig1-dev libssl-dev libxkbcommon-dev`.

```bash
git clone https://github.com/blockgameentity/mirrordweller
cd mirrordweller

cargo run --release -p mirrordweller
```

## 라이선스

Mirrordweller는 GNU General Public License v3.0 (GPLv3)에 따라 배포됩니다.

Mirrordweller는 VRChat Inc.의 승인을 받은 프로젝트가 아닙니다. VRChat 및 관련된 모든 자산은 VRChat Inc.의 상표 또는 등록 상표입니다.
