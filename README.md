# ADOFAI Mod Manager

ADOFAI용 Unity Mod Manager 설치 및 모드 관리 앱입니다. macOS·Windows·Linux에서 하나의 **Tauri 2 + React + TypeScript** 앱을 사용하며, 설치 작업은 번들에 포함된 .NET Native AOT 엔진이 수행합니다. 설치된 앱을 실행하는 사용자에게 Bun이나 .NET SDK는 필요하지 않습니다.

## 기능

- 처음 실행 시 웰컴, 모딩 경험 선택, Steam alpha 안내, UMM 설치, 추천 모드 설치 방식 선택(올인원 Element 또는 JipperResourcePack 기반), 추천 모드 설치와 JRP·ElementNote 키 배치 설정
- 기존 남색·파랑·분홍 디자인과 앱 아이콘 유지. 궤도 그래픽에는 앱 아이콘을 넣지 않음
- Motion의 포인터 반응·스프링과 GSAP의 단계별 등장·설치 완료 연출
- Steam 라이브러리 자동 탐색, 수동 게임 선택, UMM 설치·복구·후크 제거·원본 복원
- 모드 카탈로그 검색, ZIP 검사·설치, 활성화, 삭제, 폴더 열기
- TUF API 기반 모드 탐색, 추천·의존성 모드 다운로드, 설치된 모드의 업데이트 확인과 다운로드
- ZIP 드래그 앤 드롭 및 파일 연결, 설치 전에 게임과 모드 정보 확인
- 게임 로그와 UMM 로그, 한국어·영어·간체 중국어, 동작 줄이기 지원
- 메인 화면 하단 메뉴에서 웰컴 다시 열기

## 개발

개발 환경에는 Bun 1.3.11, Rust stable, .NET 10 SDK와 각 플랫폼의 네이티브 빌드 도구가 필요합니다. macOS는 Xcode Command Line Tools, Windows는 C++ 데스크톱 빌드 도구와 WebView2를 사용합니다. macOS 최소 버전은 Apple Silicon 빌드가 14, Intel 빌드가 12입니다. Intel 빌드의 하한은 .NET 10 Native AOT가 지원하는 가장 낮은 버전입니다.

프론트엔드 테스트는 Node.js 22.12 이상으로 실행합니다. Windows에서 사용할 수 있는 Node.js가 없으면 테스트 실행기가 공식 Node.js 22 배포본을 내려받아 SHA-256을 검증하고 `%LOCALAPPDATA%/ADOFAIModManager/tools/`에 캐시합니다. 최초 다운로드에는 네트워크가 필요하며 소스 작업 폴더는 변경하지 않습니다. 직접 설치한 실행 파일은 `AMM_NODE_BINARY`로 지정할 수 있습니다.

Linux CI 기준은 Ubuntu 22.04 x64입니다. WebKitGTK 4.1과 .NET Native AOT용 Clang·zlib가 필요합니다. Ubuntu에서는 다음 패키지를 설치하세요. 다른 배포판은 [Tauri 개발 환경 문서](https://v2.tauri.app/start/prerequisites/#linux)를 참고하세요.

```sh
sudo apt-get update
sudo apt-get install -y libwebkit2gtk-4.1-dev build-essential curl wget file libxdo-dev libssl-dev librsvg2-dev libayatana-appindicator3-dev patchelf clang zlib1g-dev libfuse2
```

```sh
bun install --frozen-lockfile
bun run dev
```

`dev`는 설치 엔진과 리소스를 준비한 뒤 Tauri를 실행합니다. 프론트엔드만 확인하려면 `bun run prepare:desktop`, `bun run frontend:dev`를 실행하고 개발 주소에 `?preview=1`을 붙입니다. `&umm=old`를 더하면 이전 앱 버전이 설치한 UMM 0.32.5 상태에서 시작하고, `&ummError=access_denied`처럼 엔진 오류 코드를 더하면 첫 업데이트가 그 오류로 실패해 안내 화면을 확인할 수 있습니다. 프리뷰는 Steam이 켜진 macOS처럼 동작해 시작 옵션 단계를 보여 주며, `&launch=windows`는 시작 옵션이 필요 없는 Windows, `&steamAccounts=2`는 계정 고르기, `&steamStuck=1`은 Steam이 꺼지지 않는 경우, `&launchReason=steam_option_conflict`처럼 이유 코드를 더하면 직접 넣기 안내를 확인할 수 있습니다. `&umm=old&restore=inexact`는 예전 패치를 깨끗한 백업 없이 걷어 낸 경우로, UMM 줄의 게임 파일 검사 안내를 보여 줍니다. `&appMods=empty`는 게임 폴더 Mods가 빈 채 앱 안에만 모드가 있는 경우, `&appMods=mixed`는 양쪽에 모드가 있고 하나가 겹치는 경우이며, `&moveError=app_management`처럼 오류 코드를 더하면 첫 모드 옮기기가 일부만 옮긴 뒤 실패합니다. 이 프리뷰는 명시적으로 표시된 샘플 데이터만 사용하며 실제 게임에 접근하지 않습니다. 배포 번들에는 샘플 API가 포함되지 않습니다.

## 빌드와 검증

```sh
bun run check
bun run check:engine
bun run prepare:desktop
bun run check:desktop
bun run build --bundles app              # macOS
bun run build --bundles app,dmg          # macOS 배포 이미지
bun run build --target x86_64-apple-darwin --bundles app,dmg --config src-tauri/tauri.intel-mac.conf.json  # Intel Mac에서 실행
bun run build --bundles nsis             # Windows에서 실행
bun run build:linux                     # Linux에서 .deb, .rpm, AppImage 생성 (릴리스는 0.2.6까지만 AppImage 포함)
```

macOS 앱은 `build/ADOFAI Mod Manager.app`에 복사됩니다. 원본 번들과 플랫폼별 설치 파일은 `src-tauri/target/release/bundle/`에 생성됩니다. `--target`을 명시하면 `src-tauri/target/<target>/release/bundle/`에 생성됩니다. 각 플랫폼의 빌드는 해당 OS에서 실행하세요. macOS ARM64·x64, Windows x64·ARM64, Linux GNU x64·ARM64 엔진 타깃을 지원합니다. Linux ARM64에서는 `bun run build --target aarch64-unknown-linux-gnu --bundles deb`를 사용하세요. [AppImage 도구는 ARM 교차 컴파일을 지원하지 않습니다.](https://v2.tauri.app/distribute/appimage/)

CI는 macOS ARM64·Intel x64, Windows x64, Linux x64에서 프론트엔드·설치 엔진·Rust 테스트 및 앱 패키징을 수행합니다. Linux 결과물은 `.deb`(Debian·Ubuntu)와 `.rpm`(Fedora·openSUSE)입니다. 기존 AppImage 사용자를 옮기기 위해 0.2.6까지만 AppImage도 함께 배포합니다. 로컬 macOS 빌드는 개발용 서명이며, 배포용 Developer ID 서명과 공증은 별도로 구성합니다.

Linux 게임 탐색은 일반 Steam·Flatpak Steam·추가 Steam 라이브러리와 수동 선택을 지원하며, 네이티브 Unity Mono 및 Proton의 Windows 게임 폴더를 인식합니다. 실제 게임 실행 및 모드 호환성은 별도 검증이 필요합니다.

## 구조

- `frontend/`: React 화면, 기능별 API·스키마·모델·상태·훅과 테스트
- `src-tauri/`: 데스크톱 앱, 플랫폼 연동, 다운로드 및 번들 설정
- `Engine/`: .NET 설치 엔진, 플랫폼별 게임 탐색, 모드 관리 및 검증
- `Resources/`: 앱 아이콘 원본, UMM 페이로드와 라이선스 고지
- `scripts/`: 공통 앱 실행·리소스 준비·엔진 검증

## 스크립트

- `desktop.mjs`: `bun run dev`와 `bun run build`의 공통 진입점
- `prepare-desktop.mjs`: 대상 OS의 Native AOT 엔진, 설치 페이로드, 아이콘 준비
- `test-native-engine.py`: 번들 엔진의 JSON 프로토콜·프리셋·모드 가져오기·삭제 검증. 실제 게임 대신 임시 폴더를 사용합니다. `python3 scripts/test-native-engine.py <engine-path>`로 실행하며 CI에서도 사용합니다.

## 설치 엔진

모드 탐색과 온보딩 추천·의존성 설치는 모두 `https://api.tuforums.com/v2/mods`에서 조회한 목록과 버전을 사용합니다. ZIP은 TUF의 `/v2/mods/{slug}/{version}/download` 엔드포인트를 통해 설치할 때 내려받습니다. TUF 다운로드가 GitHub 릴리스 페이지로 이어지면 그 릴리스에서 이 OS에 맞는 ZIP을 받습니다([자세히](docs/tuf-platform-downloads.md)). TUF 조회 실패는 오류로 표시하며, 하드코딩된 목록으로 대체하지 않습니다. 개발용 브라우저 미리보기는 별도의 mock 데이터를 사용합니다.

모드 리스트의 **업데이트 확인** 버튼은 TUF 목록의 버전과 설치 버전을 비교하며, 새 버전도 TUF 다운로드 엔드포인트로 받습니다. 다운로드 파일은 `.zip` 임시 파일로 저장하고 실제 ZIP 서명·메타데이터를 검사한 뒤 설치합니다. 로컬 ZIP 가져오기와 드래그 앤 드롭도 지원합니다.

UMM 0.34.2 payload와 UMM이 함께 배포하는 순정 Harmony 2.4.3(MonoMod.Core 1.3.6, Apple Silicon 등 ARM64 지원)을 포함하며, 설치에는 Harmony 2.4.3 이상 2.x만 사용합니다. 게임의 UMM이나 Harmony가 번들보다 오래됐거나 없으면 화면 아래 가운데에 **UMM 업데이트가 있어요** 토스트를 띄웁니다. 설치 탭으로 가면 토스트는 아래로 내려가며 사라지고, 설치 상태 카드의 제목이 **UMM 업데이트가 필요해요.**로 바뀌어 새 버전과 **UMM 업데이트** 버튼을 보여 줍니다. 웰컴의 UMM 설치 단계에도 같은 버튼이 있습니다. **나중에**는 이번 실행 동안만 토스트를 숨깁니다. 얼불춤이 켜져 있으면 실패로 띄우지 않고, 게임을 종료하면 이어서 업데이트합니다. 업데이트는 UMM 파일을 교체하며 설치한 모드와 UMM 설정은 유지합니다. 번들보다 새 UMM에는 업데이트를 권하지 않습니다.

UMM은 모든 OS에서 [UnityDoorstop](https://github.com/NeighTools/UnityDoorstop) 4.6.0으로 시작합니다(LGPL-2.1, `Resources/UMMPayload/Doorstop`). 게임 어셈블리를 고치지 않으므로 Steam의 파일 검사나 게임 업데이트 뒤에도 유지되며, Doorstop만 지원하는 모드도 쓸 수 있습니다. Doorstop 파일은 게임 폴더(macOS는 앱 번들 밖)에 둡니다. 이전 버전이 고친 `UnityEngine.CoreModule.dll`은 업데이트 때 원본으로 되돌리고, 원본 사본이 없으면 UMM 부분만 걷어 낸 뒤 Steam 파일 검사를 권합니다. Windows는 `winhttp.dll`만으로 동작합니다. macOS와 Linux는 Steam 시작 옵션 `"<게임 폴더>/run.sh" %command%`(Proton은 `WINEDLLOVERRIDES="winhttp=n,b" %command%`)가 필요해, AMM이 마지막으로 로그인한 계정(여러 개면 고르게 함)의 `localconfig.vdf`에 기존 옵션을 유지한 채 넣습니다. Steam은 종료할 때 이 파일을 덮어쓰므로 확인을 받은 뒤 Steam을 종료하고, 끝나면 다시 켭니다. 자동으로 넣을 수 없으면(Steam 밖의 게임, 읽을 수 없는 설정, 다른 로더의 시작 옵션 등) 이유와 함께 Steam의 **속성... → 일반 → 시작 옵션**에 붙여 넣을 내용을 안내합니다. 시작 옵션이 들어가기 전까지는 이전 버전의 어셈블리 패치를 그대로 두어 모드가 계속 켜지고, `run.sh`가 그 패치를 보면 Doorstop을 꺼 UMM이 두 번 켜지지 않습니다. 다른 로더가 이미 Doorstop을 쓰는 게임 폴더에는 설치하지 않습니다. macOS에서는 Finder, Dock, Spotlight로 켜면 Steam을 거치지 않아 모드 없이 켜진다고 안내합니다.

UMM 공식 설치기(콘솔)는 macOS에서 `.app`을 게임 폴더로 삼아 모드를 `ADanceOfFireAndIce.app/Mods`에 넣습니다. UMM 0.34.1부터는 게임 폴더의 `Mods`에 폴더가 하나도 없을 때만 그쪽을 읽고, 얼불춤 모드는 대부분 게임 폴더(`steamapps/common/A Dance of Fire and Ice/Mods`)를 전제로 동작하므로, AMM은 앱 안에서 모드를 찾으면 게임 폴더로 옮기자고 권합니다. 모드 탭에서는 게임 폴더 `Mods`가 비었으면 빈 목록 자리에, 모드가 있으면 부제 줄("앱 안의 모드 3개는 켜지지 않아요 · 옮기기")에 보여 주고, 다른 탭에서는 화면 아래 토스트로 알립니다. UMM 업데이트 토스트가 있으면 그게 먼저 나오고, **나중에**는 이번 실행 동안만 숨깁니다. 옮기기 전 확인 창에 옮길 모드와 두 폴더를 보여 주며, 게임이 꺼져 있어야 옮깁니다. 모드 폴더를 통째로 옮기므로 설정도 함께 옮겨지고, 게임 폴더에 같은 모드(폴더 이름이나 Id)가 이미 있으면 그쪽을 그대로 쓰고 앱 안의 사본은 AMM의 `removed-mods`에 보관합니다. 다 옮긴 뒤 빈 `.app/Mods`(`.DS_Store`만 남은 경우 포함)는 지웁니다. macOS 앱 관리 권한 등으로 막히면 이미 옮긴 모드는 그대로 두고 남은 개수와 해결 방법을 안내합니다.

사이드바 아래의 **게임 실행** 버튼은 모든 OS에서 Steam(`steam://rungameid/977950`)으로 게임을 켭니다. 버튼 안 아랫줄이 Steam을 켜는 중, 게임을 켜는 중, 실행 중, 업데이트 중, 시작 옵션이 없어 모드 없이 켜짐 같은 상태를 보여 주며, UMM이나 Steam이 없으면 숨깁니다. 1분 안에 게임이 켜지지 않으면 다시 시도 토스트를 띄웁니다.

업데이트가 실패하면 엔진이 원인 코드(Windows 제어된 폴더 액세스, 권한, macOS 앱 관리, 다른 프로그램이 사용 중, 저장 공간, 게임 폴더 없음, 게임 파일 손상, AMM 파일 누락 등)와 파일 경로·원문 메시지·남은 공간을 돌려줍니다. 앱은 이를 상황·이유·해결 단계·바로 가는 버튼(Windows 보안, 시스템 설정의 앱 관리, Steam 게임 파일 무결성 검사, 관리자 권한으로 업데이트 등)으로 안내하고, 접힌 **오류 정보**에 복사할 수 있는 세부 내용을 둡니다. 토스트에서 시작한 업데이트는 토스트에 짧은 이유를, 설치 화면과 웰컴에서 시작한 업데이트는 바로 안내 창을 띄웁니다. 엔진은 파일을 바꾸기 전에 게임 파일과 저장 공간을 확인하고, 중간에 실패하면 바꾼 파일을 모두 되돌립니다. 읽기 전용 속성이 남은 UMM 파일도 교체합니다. Windows의 관리자 권한 업데이트는 UAC 확인 후 그 설치 한 번만 엔진을 관리자 권한으로 실행합니다. 엔진은 게임 실행 중 변경을 차단하고, 게임 어셈블리와 모드 교체 전에 백업합니다. 모드 삭제는 확인 후 영구 삭제됩니다. ZIP은 메타데이터·파일 수·압축 해제 용량·심볼릭 링크·경로 이탈을 검사합니다.

UMM을 설치하고 모드 메뉴(Ctrl+F10)를 안내한 뒤, 추천 모드를 설치할 방식을 고릅니다. 이 화면은 고르기만 하고 설치하지 않습니다. 올인원(Element)은 Element 소개로 넘어가 ‘설치하고 계속하기’로 Element를 설치하고, JipperResourcePack 기반은 JRP·Keyboard Chatter Blocker·Enhanced Effect Remover를 화면마다 설치하거나 건너뜁니다. 건너뛰면 TUF 소개로 넘어갑니다. 올인원으로 설치하면 ElementNote가 손 10K, 발 0K 키뷰어로 시작하고, Element 소개 다음에 ElementNote의 4K·8K·10K·12K·16K 키를 JRP와 같은 화면에서 정합니다. ElementNote가 아직 실행된 적이 없어도 되도록 데이터 폴더에 `pending-keys.json`을 남기고, ElementNote가 다음 시작 때 적용합니다.

새로 설치하는 JipperResourcePack 1.5.2.0·1.5.3.0, KeyboardChatterBlocker 0.1.2, TUFHelper 3.1.1, Enhanced Countdown 0.2.0–0.2.3에는 추천 기본값을 적용합니다. JRP와 KCB의 키 제한 프로필을 동기화하고, JRP나 Element가 함께 활성화되어 있으면 TUF의 중복 표시를 끕니다. 기존 설정의 키 배치·스타일·다운로드 경로와 알 수 없는 항목을 보존하고, 첫 설정 수정 전에 `.amm-backup`을 만듭니다. 재설치와 업데이트에서도 설정 파일을 유지합니다. JRP 설치 다음 화면에서 Key4·Key8·Key10·Key12·Key16을 고르고 키뷰어 배치에 맞춰 입력을 편집할 수 있습니다. Key4는 양손 중지·검지, Key8은 엄지를 제외한 손가락을 사용합니다. 입력 대기 중 해당 손가락이 내려갔다가 등록 후 올라옵니다. 엄지 키 두 개는 같은 엄지 동작을 사용하고, 손날 키는 호버 색만 표시합니다. 선택한 스타일과 키 배열만 저장하고 다른 스타일의 배열과 발·Ghost·사용자 지정 키 텍스트를 보존합니다. 기존 Key20 설정은 보존하되 편집 화면에서는 Key16을 선택합니다. JRP의 JALib과 TUFHelperLite의 ADOFAI IPC 의존성도 자동으로 설치합니다.

모드 목록의 별도 프리셋 편집은 ADOFAI Tweaks 2.9.3과 Jipper Key Viewer 1.7.2를 지원합니다. Jipper Key Viewer 프리셋은 게임에서 생성한 기존 프로필을 사용합니다.

이 프로젝트는 Unity Mod Manager 및 7th Beat Games의 공식 제품이 아닌 커뮤니티 도구입니다. 제3자 라이선스는 앱의 `ThirdPartyNotices`에 포함됩니다.

Linux 앱 데이터는 `$XDG_DATA_HOME/ADOFAIModManager` 또는 `~/.local/share/ADOFAIModManager`에 저장됩니다. 모든 플랫폼에서 `ADOFAI_MOD_MANAGER_DATA`로 엔진 데이터 경로를 지정할 수 있습니다.
