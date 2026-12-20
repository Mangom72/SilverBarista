<p align="center"><img src="assets/icon.png" alt="" width="96" height="96"></p>
<h1 align="center">SilverBarista</h1>

<p align="center">
  <strong>SilverPalace(실버 팰리스) 커피 공방 미니게임을 F8로 자동 진행합니다.</strong><br>
  실버팰리스 커피 공방 매크로 · Windows용 프로그램
</p>

<p align="center">
  <a href="https://github.com/Mangom72/SilverBarista/releases/latest"><img alt="최신 릴리스" src="https://img.shields.io/github/v/release/Mangom72/SilverBarista?style=flat-square&color=b9b2ef"></a>
  <a href="https://github.com/Mangom72/SilverBarista/actions/workflows/windows.yml"><img alt="Windows 검사 상태" src="https://github.com/Mangom72/SilverBarista/actions/workflows/windows.yml/badge.svg"></a>
  <a href="LICENSE"><img alt="MIT 라이선스" src="https://img.shields.io/badge/license-MIT-8cc8aa?style=flat-square"></a>
</p>

<p align="center">
  <a href="https://github.com/Mangom72/SilverBarista/releases/latest/download/SilverBarista.exe"><strong>다운로드</strong></a>
  · <a href="#설치">설치</a>
  · <a href="#빠른-시작">빠른 시작</a>
  · <a href="#문제-해결">문제 해결</a>
  · <a href="docs/README.en.md">English</a>
</p>

<p align="center">
  <img src="docs/images/window.png" alt="현재 점수와 목표, 사용할 일정표, 게임 창을 보여 주는 SilverBarista 창" width="430">
</p>

<p align="center"><sub>예시 값으로 만든 화면입니다.</sub></p>

SilverBarista는 SilverPalace의 커피 공방(커피 주문, 일일 영업)을 대신 하는 매크로입니다. 게임 화면에서 주문 카드를 읽어 원두, 컵, 토핑을 고르고, 목표한 만큼 벌면 영업을 종료하고 보상까지 수령합니다. 화면만 보고 마우스와 키보드로 조작하며, 게임 파일이나 메모리는 건드리지 않습니다.

> [!WARNING]
> 매크로 사용은 게임 약관에 어긋날 수 있고 계정이 제재받을 수 있습니다. 약관을 확인하고 본인 책임으로 사용하십시오. 탐지를 피하는 기능은 없습니다.

## 주요 기능

| 기능 | 하는 일 |
| --- | --- |
| 주문 자동 제조 | 재료가 1~4개인 주문을 읽어 만듭니다. 연달아 빨리 끝내 완료된 카드가 남아 있어도 3번 칸에 뜬 다음 주문을 바로 읽습니다. |
| 타이밍 바 | 스노우탑 주문의 타이밍 바에서 화살표가 금색 구간에 올 때 누릅니다. |
| 실패 복구 | 음료가 틀리면 같은 주문을 다시 만들고, 입력이 씹히면 다른 방법으로 다시 누릅니다. |
| 일정표 목표 | 쓸 자유 일정표 수를 정하면 필요한 상자와 점수를 계산해 그만큼만 합니다. |
| 남은 일정표 모두 쓰기 | "제조 시작" 화면에서 켜면 남은 일정표를 읽고 영업을 시작해 모두 씁니다. 기본은 꺼짐입니다. |
| 자동 종료와 수령 | 목표에 닿으면 만들던 커피를 멈추고 영업 종료 후 보상을 수령합니다. 한 판으로 모자라면 다시 도전합니다. |
| 게임 위 위젯 | 시간, 진행률, 점수, 지금 만드는 주문을 게임 화면 위에 표시합니다. 클릭은 게임으로 통과합니다. |
| 자동 업데이트 | 새 버전이 나오면 받아 두었다가 다시 시작할 때 바꿉니다. 끌 수 있습니다. |
| 한국어 / 영어 | 앱 화면의 언어를 바꿀 수 있습니다. |

## 요구 사항

- Windows 10 또는 11 (x64). 별도 런타임은 필요 없습니다.
- **UI 언어를 한국어로** 설정한 SilverPalace
- **16:9** 게임 화면

2560x1440 전체 화면에서 만들고 확인했습니다. SilverPalace 창이 아니어도 게임 화면이 나오는 다른 창을 골라 쓸 수 있습니다. 다른 크기는 스크린샷을 720p부터 4K까지 바꿔 인식만 확인했고, PC에 직접 설치한 게임에서는 아직 확인하지 못했습니다.

## 설치

1. [SilverBarista.exe를 받아](https://github.com/Mangom72/SilverBarista/releases/latest/download/SilverBarista.exe) 원하는 폴더에 두고 실행하십시오. 설치 과정은 없고, 약 9MB인 파일 하나에 모두 들어 있습니다.
2. Windows 검색에 나오게 하려면 **고급 → 시작 메뉴와 Windows 검색**에서 **추가**를 누르십시오. exe를 옮겼다면 **제거**한 뒤 다시 추가하십시오.

서명하지 않은 프로그램이라 처음 실행할 때 Windows SmartScreen 경고가 뜰 수 있습니다. [릴리스](https://github.com/Mangom72/SilverBarista/releases/latest)에 적힌 SHA-256과 받은 파일을 비교한 뒤 실행하십시오.

```powershell
Get-FileHash .\SilverBarista.exe
```

지우려면 시작 메뉴에서 **제거**한 뒤 exe와 `%LOCALAPPDATA%\SilverBarista` 폴더를 삭제하십시오.

## 빠른 시작

1. 게임 설정에서 **UI 언어를 한국어로** 바꾸십시오. 화면의 한국어 글자를 읽으므로 다른 언어에서는 작동하지 않습니다.
2. **게임 창 → 매크로를 쓸 창**에서 게임 창을 고르십시오. 처음 실행하면 열려 있는 SilverPalace 창을 먼저 고릅니다. 다른 창에서 게임을 한다면 목록에서 그 창을 고르십시오.
3. **사용할 일정표**에 쓸 장수를 넣으십시오. 가진 장수보다 많이 넣지 마십시오.
4. 게임에서 커피 공방 영업을 시작하고 **F8**을 누르십시오. 다시 누르면 멈춥니다.

매크로는 고른 창이 맨 앞에 있을 때만 입력합니다. 다른 창으로 바꾸면 기다렸다가 게임 화면으로 돌아오면 이어서 합니다.

<p align="center">
  <img src="docs/images/widget.png" alt="실행 시간, 진행률, 완료 수, 점수, 만드는 주문이 세 줄로 표시된 위젯" width="390">
</p>

## 사용 안내

### 목표와 보상

경영 점수 500점마다 상자 1개를 받고, 한 판에 최대 50개까지 받습니다. 상자 하나를 수령하는 데 일정표 2장을 씁니다. 홀수로 넣으면 남는 1장은 쓰지 않습니다.

| 상황 | 동작 |
| --- | --- |
| 목표를 채움 | 영업 종료 → 보상 수령 → 정지 |
| 못 채운 채 판이 끝남 | 보상 수령 → 다시 도전 → 남은 만큼 계속 |
| 일정표 100장을 넘는 목표 | 50상자마다 수령하고 다시 도전 |
| 목표보다 많이 벌음 | 받을 상자를 줄여 정한 장수만 사용 |
| 일정표가 모자람 | 받을 수 있는 만큼 수령하고 정지. 하나도 받을 수 없으면 수령하지 않고 정지 |

**자동으로 영업 종료하고 수령**을 끄면 목표에서 멈추기만 합니다. **목표 사용**을 끄면 직접 멈출 때까지 만듭니다.

자동 수령을 켠 채로 직접 영업을 종료하면, 판이 일찍 끝난 것으로 보고 수령한 뒤 다시 도전합니다. 그만하려면 **F8**로 먼저 멈추십시오.

### 남은 일정표 모두 쓰기

**시작 화면에서 남은 일정표 모두 쓰기**를 켜고, 게임의 "제조 시작" 버튼이 보이는 화면에서 **F8**을 누르십시오. 오른쪽 위의 남은 일정표를 읽어 **사용할 일정표** 대신 그만큼을 목표로 삼고, 영업 시작부터 보상 수령까지 이어서 합니다. 숫자를 확실히 읽지 못하면 시작하지 않습니다. 영업 중에 켜면 평소처럼 **사용할 일정표**를 따릅니다.

### 업데이트

켤 때와 6시간마다 GitHub에서 새 버전을 확인합니다. 새 버전은 릴리스의 SHA-256과 같을 때만 exe와 바꾸고, 창에 **다시 시작** 버튼을 보여 줍니다. 매크로가 도는 중에는 다시 시작하지 않습니다. 원하지 않으면 **고급 → 자동 업데이트**를 끄십시오.

### 단축키

| 기본 키 | 동작 |
| --- | --- |
| <kbd>F8</kbd> | 시작 / 정지 |
| <kbd>F9</kbd> | 프로그램 종료 |

설정에서 F1~F12 중 다른 키로 바꿀 수 있습니다. 종료 키는 **없음**으로 둘 수 있습니다. 창을 닫아도 트레이에서 계속 실행됩니다.

## 개인정보

화면은 이 PC에서만 분석하며 어디에도 보내지 않습니다. 인터넷은 GitHub에서 새 버전을 확인하고 받을 때만 쓰며, 설정이나 기록은 보내지 않습니다. 설정, 실행 기록, 읽지 못한 주문 카드와 보상 화면은 `%LOCALAPPDATA%\SilverBarista` 폴더에 저장합니다.

## 문제 해결

<details>
<summary><strong>F8을 눌러도 "창 대기"로 나옵니다</strong></summary>

**게임 창**에서 고른 창이 맨 앞에 있어야 합니다. 게임 화면을 한 번 클릭하십시오. 목록은 펼칠 때마다 새로 찾습니다.
</details>

<details>
<summary><strong>"게임 화면 대기"에서 넘어가지 않습니다</strong></summary>

게임 언어가 한국어인지, 게임 화면이 16:9인지 확인하십시오. 창 위아래나 옆에 검은 여백이 있으면 위치가 어긋납니다.
</details>

<details>
<summary><strong>인식은 되는데 클릭이 되지 않습니다</strong></summary>

게임이 관리자 권한으로 실행 중이면 Windows가 입력을 막습니다. 게임이 매크로 입력을 받지 않을 수도 있습니다.
</details>

<details>
<summary><strong>브라우저로 게임을 하는데 다른 탭에서도 움직입니다</strong></summary>

창은 프로그램 단위로 구분합니다. 브라우저를 골랐다면 매크로를 켠 동안 게임 탭만 앞에 두십시오.
</details>

해결되지 않으면 [이슈](https://github.com/Mangom72/SilverBarista/issues)에 증상과 Windows 버전, 화면 해상도를 남겨 주십시오. 스크린샷을 올리기 전에 왼쪽 아래의 UID를 가리십시오.

## 개발

Rust로 만들었습니다. 화면은 egui, 위젯과 트레이, 입력은 Windows API를 바로 씁니다.

| 위치 | 내용 |
| --- | --- |
| `rust/src/main.rs` / `app.rs` | 실행 시작점 / 이름, 파일 위치, 실행 기록, 시작 메뉴 |
| `rust/src/game.rs` / `win.rs` | 진행 순서, 영업 종료와 수령 / 창 찾기, 캡처, 입력 |
| `rust/src/vision.rs` / `image.rs` | 주문, 점수, 타이밍 바, 종료 화면 인식 / 이미지 축소와 비교 |
| `rust/src/logic.rs` | 주문 고르기, 타이밍 예측, 목표 판정 |
| `rust/src/ui.rs` / `shell.rs` / `look.rs` | 설정 창 / 위젯과 트레이 / 색과 그림 |
| `rust/src/update.rs` | 자동 업데이트 |
| `rust/src/lang.rs` / `settings.rs` | 앱 언어 / 설정 저장과 보상 계산 |
| `rust/src/tests.rs` | 테스트 |
| `assets/templates`, `tests/samples` | 인식용 이미지, 테스트용 화면 조각 |
| `src`, `tests/test_macro.py` | 1.x Python 버전 |

[Rust](https://rustup.rs/) 1.95 이상과 Visual Studio의 C++ 빌드 도구가 필요합니다.

```powershell
cd rust
cargo test --release
cargo build --release
```

테스트는 게임에 입력을 보내지 않습니다. exe는 `rust/target/release` 폴더에 만들어집니다. MinGW로 만들 때는 Git Bash에서 `cargo` 대신 `./cargo.sh`를 쓰십시오. 의존성을 바꿨다면 `rust/licenses.py`를 실행해 라이선스 전문을 새로 모으십시오.

## 라이선스

코드는 [MIT 라이선스](LICENSE)로 배포합니다. 게임 화면에서 가져온 이미지(`assets/templates`, `tests/samples`)의 권리는 게임사에 있으며 MIT 라이선스가 적용되지 않습니다. 글꼴과 구성 요소는 [타사 구성 요소 안내](THIRD_PARTY_NOTICES.md)를 참고하십시오. 전문은 앱의 **고급 → 라이선스**에서도 열 수 있습니다.

SilverPalace 개발사·배급사와 관련이 없는 개인 프로젝트입니다.
