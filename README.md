# ADOFAI Mod Manager

ADOFAI용 Unity Mod Manager 설치 및 모드 관리 앱입니다. macOS·Windows·Linux에서 하나의 **Rust + GPUI** 앱을 사용하며, 설치 작업은 번들에 포함된 .NET Native AOT 엔진이 수행합니다. 설치된 앱을 실행하는 사용자에게 Bun이나 .NET SDK는 필요하지 않습니다.

## 기능

- 처음 실행 시 웰컴, 모딩 경험 선택, Steam alpha 안내, UMM 설치, 추천 모드 설치 방식 선택(올인원 Element 또는 JipperResourcePack 기반), 추천 모드 설치와 JRP·ElementNote 키 배치 설정
- GPUI에서 그리는 손가락별 키 입력 안내, 단계 전환과 효과 비교 미리보기
- Steam 라이브러리 자동 탐색, 수동 게임 선택, UMM 설치·복구·후크 제거·원본 복원
- 모드 카탈로그 검색, ZIP 검사·설치, 활성화, 삭제, 폴더 열기
- TUF API 기반 모드 탐색, 추천·의존성 모드 다운로드, 설치된 모드의 업데이트 확인과 다운로드
- ZIP 드래그 앤 드롭 및 파일 연결, 설치 전에 게임과 모드 정보 확인
- 게임 로그와 UMM 로그, 한국어·영어·스페인어·간체 중국어, 동작 줄이기 지원
- 설정에서 시작 안내 다시 보기, 자동 업데이트 변경과 새 버전 확인

## 개발

저장소 루트에서 `bun run dev`를 실행합니다. Bun은 .NET 10 Native AOT 엔진과 UMM 페이로드를 준비한 뒤 Cargo로 `adofai-mod-manager`를 실행합니다. Rust 코드만 바꿨다면 `cargo run --locked -p adofai-mod-manager`로 다시 열 수 있습니다. 엔진이나 페이로드를 변경했을 때는 `bun run prepare:desktop`을 다시 실행하세요.

- Bun 1.3.11, Rust stable 1.98 이상, .NET 10 SDK, 엔진 검사와 캡처용 Python 3.9 이상을 사용합니다. 의존성 버전은 루트 `Cargo.lock`으로 관리합니다.
- macOS는 Xcode와 Metal을 사용합니다. Apple Silicon 빌드는 macOS 14 이상, Intel 빌드는 12 이상을 대상으로 합니다. Windows x64에서는 Visual Studio의 C++ 데스크톱 빌드 도구와 Windows SDK를 준비하세요.
- x86_64에서는 온보딩 영상을 푸는 AV1 디코더(rav1d)의 어셈블리를 빌드하므로 `nasm`이 PATH에 있어야 합니다(macOS는 `brew install nasm`, Ubuntu는 `apt-get install nasm`, Windows는 `choco install nasm`). Apple Silicon은 필요 없습니다.
- Ubuntu 22.04 x64에서 GPUI와 Native AOT에 사용하는 패키지는 다음과 같습니다. GPUI 0.2.2와 `xattr` 호환성을 위해 `libc` 0.2.189 잠금을 유지합니다.

```sh
sudo apt-get update
sudo apt-get install -y build-essential clang cmake pkg-config zlib1g-dev libssl-dev \
  libfontconfig1-dev libfreetype6-dev libx11-dev libx11-xcb-dev libxcb1-dev libxcb-xkb-dev \
  libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev libvulkan-dev \
  libasound2-dev libudev-dev libdbus-1-dev libzstd-dev
```

### Development

Install Bun 1.3.11, Rust 1.98 or newer with rustfmt and Clippy, the .NET 10 SDK and Python 3.9 or newer. Use Xcode with Metal on macOS, Visual Studio C++ desktop tools on Windows, or the Ubuntu packages above on Linux. x86_64 builds also need `nasm` on the PATH for the assembly of rav1d, the AV1 decoder behind the guide's clips. Run the following commands from the repository root. Bun prepares the Native AOT sidecar and payload before Cargo starts the GPUI app. Subsequent Rust-only runs can use `cargo run --locked -p adofai-mod-manager`.

```sh
bun run dev
bun run check
bun run build
```

## 빌드와 검증 / Build and verification

| 명령 / Command | 설명 / Purpose |
| --- | --- |
| `bun run dev` | 엔진과 페이로드를 준비하고 디버그 앱을 실행합니다. Runs the native app with a freshly prepared engine. |
| `bun run check` | Rust 형식·Clippy·테스트, 엔진과 배포 스크립트를 검사합니다. Runs the workspace, engine and release script checks. |
| `bun run build` | `target/release`에 앱, 엔진, 페이로드를 준비합니다. Builds release binaries and stages the payload. |
| `bun run package:macos --out output/mac-test` | 빈 디렉터리에 개발용 서명으로 앱·DMG·이전용 tar를 만듭니다. Creates an ad-hoc signed app, DMG and compatibility archive in an empty folder on macOS. |

macOS 미리보기는 임시 설정을 쓰며 잠긴 화면에서도 앱 내용만 PNG로 저장할 수 있습니다. 아래 예시는 한국어 900×560 모드 목록입니다. [화면 개발 가이드](docs/gpui-rewrite/architecture.md)와 [캡처 안내](docs/gpui-rewrite/capture.md)에서 다른 장면을 확인하세요.

For a debug-only macOS preview, build once, then select a scene and a logical window size. The example writes a Korean mods preview using an isolated profile.

```sh
cargo build --locked -p adofai-mod-manager
AMM_SIZE=900x560 AMM_PREVIEW=mods:41-list bun run capture --lang ko output/mods.png
```

Windows·Linux 설치 파일과 운영체제 서명, 구버전에서의 이전 작업은 [배포 설계](docs/gpui-rewrite/distribution.md)의 승인 및 실기 검증이 남아 있습니다. 현재 태그를 올려도 릴리스 워크플로는 게시 전에 중단됩니다. See the [parity checklist](docs/gpui-rewrite/parity.md) for platform verification gaps. Publication is blocked pending installer and upgrade testing.

## 구조

- `crates/amm-app`에서 네이티브 창, 화면, 키보드 입력, 파일 열기와 앱 업데이트 UI를 구현합니다.
- `crates/amm-domain`에는 화면과 분리한 도메인 규칙, 설정 값, 번역 문자열과 테스트가 있습니다.
- `crates/amm-effects`는 엔진 통신, 다운로드, 설정 파일, 기존 설정 가져오기, OS 연동과 앱 업데이트 설치를 담당합니다.
- `crates/amm-dev`에는 화면 캡처 같은 개발 도구가 있습니다.
- `engine/`에는 .NET 엔진과 검사 코드, `resources/`에는 아이콘·UMM 페이로드·라이선스 고지, `packaging/`에는 패키징 스크립트, `scripts/`에는 개발과 검증 도구가 있습니다.

## 설치 엔진

모드 탐색과 온보딩 추천·의존성 설치는 모두 `https://api.tuforums.com/v2/mods`에서 조회한 목록과 버전을 사용합니다. ZIP은 TUF의 `/v2/mods/{slug}/{version}/download` 엔드포인트를 통해 설치할 때 내려받습니다. TUF 다운로드가 GitHub 릴리스 페이지로 이어지면 그 릴리스에서 이 OS에 맞는 ZIP을 받습니다([자세히](docs/tuf-platform-downloads.md)). TUF 조회 실패는 오류로 표시하며, 하드코딩된 목록으로 대체하지 않습니다. 디버그 미리보기는 별도의 모의 데이터를 사용합니다.

모드 리스트의 **업데이트 확인** 버튼은 TUF 목록의 버전과 설치 버전을 비교하며, 새 버전도 TUF 다운로드 엔드포인트로 받습니다. 다운로드 파일은 `.zip` 임시 파일로 저장하고 실제 ZIP 서명·메타데이터를 검사한 뒤 설치합니다. 로컬 ZIP 가져오기와 드래그 앤 드롭도 지원합니다.

UMM 0.34.2 payload와 UMM이 함께 배포하는 순정 Harmony 2.4.3(MonoMod.Core 1.3.6, Apple Silicon 등 ARM64 지원)을 포함하며, 설치에는 Harmony 2.4.3 이상 2.x만 사용합니다. 게임의 UMM이나 Harmony가 번들보다 오래됐거나 없으면 화면 아래 가운데에 **UMM 업데이트가 있어요** 토스트를 띄웁니다. 설치 탭으로 가면 토스트는 아래로 내려가며 사라지고, 설치 상태 카드의 제목이 **UMM 업데이트가 필요해요.**로 바뀌어 새 버전과 **UMM 업데이트** 버튼을 보여 줍니다. 웰컴의 UMM 설치 단계에도 같은 버튼이 있습니다. **나중에**는 이번 실행 동안만 토스트를 숨깁니다. 얼불춤이 켜져 있으면 실패로 띄우지 않고, 게임을 종료하면 이어서 업데이트합니다. 업데이트는 UMM 파일을 교체하며 설치한 모드와 UMM 설정은 유지합니다. 번들보다 새 UMM에는 업데이트를 권하지 않습니다.

UMM은 모든 OS에서 [UnityDoorstop](https://github.com/NeighTools/UnityDoorstop) 4.6.0으로 시작합니다(LGPL-2.1, `resources/UMMPayload/Doorstop`). 게임 어셈블리를 고치지 않으므로 Steam의 파일 검사나 게임 업데이트 뒤에도 유지되며, Doorstop만 지원하는 모드도 쓸 수 있습니다. Doorstop 파일은 게임 폴더(macOS는 앱 번들 밖)에 둡니다. 이전 버전이 고친 `UnityEngine.CoreModule.dll`은 업데이트 때 원본으로 되돌리고, 원본 사본이 없으면 UMM 부분만 걷어 낸 뒤 Steam 파일 검사를 권합니다. Windows는 `winhttp.dll`만으로 동작합니다. macOS와 Linux는 Steam 시작 옵션 `"<게임 폴더>/run.sh" %command%`(Proton은 `WINEDLLOVERRIDES="winhttp=n,b" %command%`)가 필요해, AMM이 마지막으로 로그인한 계정(여러 개면 고르게 함)의 `localconfig.vdf`에 기존 옵션을 유지한 채 넣습니다. Steam은 종료할 때 이 파일을 덮어쓰므로 확인을 받은 뒤 Steam을 종료하고, 끝나면 다시 켭니다. 자동으로 넣을 수 없으면(Steam 밖의 게임, 읽을 수 없는 설정, 다른 로더의 시작 옵션 등) 이유와 함께 Steam의 **속성... → 일반 → 시작 옵션**에 붙여 넣을 내용을 안내합니다. 시작 옵션이 들어가기 전까지는 이전 버전의 어셈블리 패치를 그대로 두어 모드가 계속 켜지고, `run.sh`가 그 패치를 보면 Doorstop을 꺼 UMM이 두 번 켜지지 않습니다. 다른 로더가 이미 Doorstop을 쓰는 게임 폴더에는 설치하지 않습니다. macOS에서는 Finder, Dock, Spotlight로 켜면 Steam을 거치지 않아 모드 없이 켜진다고 안내합니다.

UMM 공식 설치기(콘솔)는 macOS에서 `.app`을 게임 폴더로 삼아 모드를 `ADanceOfFireAndIce.app/Mods`에 넣습니다. UMM 0.34.1부터는 게임 폴더의 `Mods`에 폴더가 하나도 없을 때만 그쪽을 읽고, 얼불춤 모드는 대부분 게임 폴더(`steamapps/common/A Dance of Fire and Ice/Mods`)를 전제로 동작하므로, AMM은 앱 안에서 모드를 찾으면 게임 폴더로 옮기자고 권합니다. 모드 탭에서는 게임 폴더 `Mods`가 비었으면 빈 목록 자리에, 모드가 있으면 부제 줄("앱 안의 모드 3개는 켜지지 않아요 · 옮기기")에 보여 주고, 다른 탭에서는 화면 아래 토스트로 알립니다. UMM 업데이트 토스트가 있으면 그게 먼저 나오고, **나중에**는 이번 실행 동안만 숨깁니다. 옮기기 전 확인 창에 옮길 모드와 두 폴더를 보여 주며, 게임이 꺼져 있어야 옮깁니다. 모드 폴더를 통째로 옮기므로 설정도 함께 옮겨지고, 게임 폴더에 같은 모드(폴더 이름이나 Id)가 이미 있으면 그쪽을 그대로 쓰고 앱 안의 사본은 AMM의 `removed-mods`에 보관합니다. 다 옮긴 뒤 빈 `.app/Mods`(`.DS_Store`만 남은 경우 포함)는 지웁니다. macOS 앱 관리 권한 등으로 막히면 이미 옮긴 모드는 그대로 두고 남은 개수와 해결 방법을 안내합니다.

사이드바 아래의 **게임 실행** 버튼은 모든 OS에서 Steam(`steam://rungameid/977950`)으로 게임을 켭니다. 버튼 안 아랫줄이 Steam을 켜는 중, 게임을 켜는 중, 실행 중, 업데이트 중, 시작 옵션이 없어 모드 없이 켜짐 같은 상태를 보여 주며, UMM이나 Steam이 없으면 숨깁니다. 1분 안에 게임이 켜지지 않으면 다시 시도 토스트를 띄웁니다.

업데이트가 실패하면 엔진이 원인 코드(Windows 제어된 폴더 액세스, 권한, macOS 앱 관리, 다른 프로그램이 사용 중, 저장 공간, 게임 폴더 없음, 게임 파일 손상, AMM 파일 누락 등)와 파일 경로·원문 메시지·남은 공간을 돌려줍니다. 앱은 이를 상황·이유·해결 단계·바로 가는 버튼(Windows 보안, 시스템 설정의 앱 관리, Steam 게임 파일 무결성 검사, 관리자 권한으로 업데이트 등)으로 안내하고, 접힌 **오류 정보**에 복사할 수 있는 세부 내용을 둡니다. 토스트에서 시작한 업데이트는 토스트에 짧은 이유를, 설치 화면과 웰컴에서 시작한 업데이트는 바로 안내 창을 띄웁니다. 엔진은 파일을 바꾸기 전에 게임 파일과 저장 공간을 확인하고, 중간에 실패하면 바꾼 파일을 모두 되돌립니다. 읽기 전용 속성이 남은 UMM 파일도 교체합니다. Windows의 관리자 권한 업데이트는 UAC 확인 후 그 설치 한 번만 엔진을 관리자 권한으로 실행합니다. 엔진은 게임 실행 중 변경을 차단하고, 게임 어셈블리와 모드 교체 전에 백업합니다. 모드 삭제는 확인 후 영구 삭제됩니다. ZIP은 메타데이터·파일 수·압축 해제 용량·심볼릭 링크·경로 이탈을 검사합니다.

UMM을 설치하고 모드 메뉴(Ctrl+F10)를 안내한 뒤, 추천 모드를 설치할 방식을 고릅니다. 이 화면은 고르기만 하고 설치하지 않습니다. 올인원(Element)은 Element 소개로 넘어가 ‘설치하고 계속하기’로 Element를 설치하고, JipperResourcePack 기반은 JRP·Keyboard Chatter Blocker·Enhanced Effect Remover를 화면마다 설치하거나 건너뜁니다. 건너뛰면 TUF 소개로 넘어갑니다. 올인원으로 설치하면 ElementNote가 손 10K, 발 0K 키뷰어로 시작하고, Element 소개 다음에 ElementNote의 4K·8K·10K·12K·16K 키를 JRP와 같은 화면에서 정합니다. ElementNote가 아직 실행된 적이 없어도 되도록 데이터 폴더에 `pending-keys.json`을 남기고, ElementNote가 다음 시작 때 적용합니다.

새로 설치하는 JipperResourcePack 1.5.2.0·1.5.3.0, KeyboardChatterBlocker 0.1.2, TUFHelper 3.1.1, Enhanced Countdown 0.2.0–0.2.3에는 추천 기본값을 적용합니다. JRP와 KCB의 키 제한 프로필을 동기화하고, JRP나 Element가 함께 활성화되어 있으면 TUF의 중복 표시를 끕니다. 기존 설정의 키 배치·스타일·다운로드 경로와 알 수 없는 항목을 보존하고, 첫 설정 수정 전에 `.amm-backup`을 만듭니다. 재설치와 업데이트에서도 설정 파일을 유지합니다. JRP 설치 다음 화면에서 Key4·Key8·Key10·Key12·Key16을 고르고 키뷰어 배치에 맞춰 입력을 편집할 수 있습니다. Key4는 양손 중지·검지, Key8은 엄지를 제외한 손가락을 사용합니다. 입력 대기 중 해당 손가락이 내려갔다가 등록 후 올라옵니다. 엄지 키 두 개는 같은 엄지 동작을 사용하고, 손날 키는 호버 색만 표시합니다. 선택한 스타일과 키 배열만 저장하고 다른 스타일의 배열과 발·Ghost·사용자 지정 키 텍스트를 보존합니다. 기존 Key20 설정은 보존하되 편집 화면에서는 Key16을 선택합니다. JRP의 JALib과 TUFHelperLite의 ADOFAI IPC 의존성도 자동으로 설치합니다.

엔진의 프리셋 읽기와 저장은 ADOFAI Tweaks 2.9.3과 Jipper Key Viewer 1.7.2를 지원합니다. Jipper Key Viewer 프리셋은 게임에서 생성한 기존 프로필을 사용합니다.

이 프로젝트는 Unity Mod Manager 및 7th Beat Games의 공식 제품이 아닌 커뮤니티 도구입니다.

Linux 앱 데이터는 `$XDG_DATA_HOME/ADOFAIModManager` 또는 `~/.local/share/ADOFAIModManager`에 저장됩니다. 모든 플랫폼에서 `ADOFAI_MOD_MANAGER_DATA`로 엔진 데이터 경로를 지정할 수 있습니다.

## 라이선스

ADOFAIModManager의 자체 코드에는 [MIT 라이선스](LICENSE)가 적용됩니다. 제3자 코드와 리소스에는 각각의 라이선스가 적용됩니다. 자세한 내용은 각 파일에 포함된 고지와 앱의 `ThirdPartyNotices`를 참고하세요.
