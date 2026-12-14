# GPUI 앱 배포와 기존 설치본 이전

**권장안은 기존 설치본과 GPUI 설치본에 같은 버전의 앱을 제공하고, 두 업데이트 목록을 매 릴리스에 함께 싣는 것이다.** 0.3.x 사용자는 기존 주소에서 자신의 설치 형식에 맞는 GPUI 앱을 받는다. 첫 GPUI 릴리스를 건너뛴 사용자도 최신 버전으로 바로 올라올 수 있어야 한다. 현재 [Release 워크플로](../../.github/workflows/release.yml)는 태그와 수동 실행 모두 첫 작업에서 실패한다. 서명이나 업로드는 수행하지 않는다.

## 승인할 결정

| 항목 | 권장안 | 대안과 영향 |
| --- | --- | --- |
| 기존 사용자 지원 기간 | 모든 정식 릴리스에 `latest.json`과 두 Mac용 `.app.tar.gz`를 계속 포함한다. | 전환 기간을 정하면 종료 전에 마지막 호환 릴리스와 수동 이전 경로를 공지해야 한다. 목록을 한 번만 올리면 다음 릴리스부터 늦게 복귀한 사용자가 끊긴다. |
| Windows | 기존 NSIS 설치 범위를 유지하고 GPUI 이후에도 NSIS 설치 파일 하나를 쓴다. | MSI 전환은 제품 등록·제거·기존 설치 경로 이전과 재시작을 별도로 구현해야 한다. |
| Linux | x64 deb와 rpm을 유지하고, 설치 버튼에서만 권한을 요청한다. | 별도 휴대용 AppImage 채널은 추가 검증 후 선택한다. 기존 패키지를 자동으로 휴대용 형식으로 바꾸지 않는다. |
| 배포 서명 | 기존 minisign 키를 재사용하고, 우선 macOS ad-hoc 서명을 유지한다. | Developer ID·공증 및 Windows Authenticode 도입에는 인증서와 CI 자격 증명이 필요하다. 도입 시 대상 OS의 검증 정책도 강화한다. |
| 출시 시점 | 두 세대에서 후보 버전으로 올라가는 실제 설치 시험과 설정 이전을 확인한 다음 공개한다. | Windows·Linux 또는 Intel 검증이 끝나지 않은 상태에서는 태그를 정식 최신 릴리스로 공개하지 않는다. |

## 업데이트 주소와 신뢰 기준

기본 주소는 `https://github.com/KGH1113/ADOFAIModManager/releases/latest/download/`다. GitHub Releases의 정적 파일을 쓰면 앱마다 GitHub API 할당량을 소모하지 않는다. 본문에 넣는 파일 URL은 `releases/download/vX.Y.Z/<파일명>`으로 고정한다. 확인과 다운로드 사이에 최신 버전이 바뀌어도 같은 바이트를 받는다.

| 파일 | 소비자 | 필드와 서명 |
| --- | --- | --- |
| `latest.json` | 기존 Tauri | `version`, `notes`, `pub_date`, `platforms`를 유지한다. 각 항목은 `url`과 기존 minisign 서명 파일을 base64로 감싼 `signature`를 갖는다. |
| `gpui.json` | GPUI | `schema_version: 1`, `version`, `notes`, `published_at`, `assets`를 쓴다. 각 항목에 `name`, `url`, `os`, `arch`, `format`, `size`, `sha256`, 원문 minisign `signature`를 넣는다. |
| `gpui.json.minisig` | GPUI | 최종 `gpui.json`의 바이트 전체에 대한 원문 minisign 서명이다. 줄바꿈까지 보존한다. |

두 스키마를 하나의 `latest.json`으로 합치는 것도 가능하다. 확인한 `tauri-plugin-updater 2.12.0`의 `RemoteRelease` 역직렬화는 `platforms`가 있으면 정적 목록으로 처리하며, `gpui-updater-core 0.4.4`의 `Manifest`는 추가 필드를 허용한다. 다만 Mac에서 고르는 파일과 서명 표기가 다르고, 한쪽 형식 변경이나 긴급 복구가 다른 쪽까지 건드릴 수 있다. [생성기](../../scripts/prepare-update-release.mjs)는 같은 입력으로 두 파일을 만들고 날짜·버전·노트를 일치시킨다. 게시 직후 캐시 때문에 목록과 서명이 일시적으로 어긋나면 설치를 거부하고 재시도한다.

### 서명 키와 버전

- 기존 공개 키는 Tauri 설정의 `plugins.updater.pubkey`를 base64로 푼 텍스트의 둘째 줄이다. [드라이버](../../crates/amm-update/src/driver.rs)의 `PUBLIC_KEY`는 `RWTHl3u3FjNwYY2/zmmB1fc5ds9TBMb4wLW2K6G3i9IMkq3neqj+B0RR`이다. 배포용 비밀 키는 서명 단계에만 제공한다. 현재 워크플로에는 비밀 키를 사용하는 단계가 없다.
- 서명 도구는 기존 키 인코딩과 탭으로 구분한 버전 주석을 지원해야 한다. 배포 전에 Rust minisign 기반 도구로 시험 키와 구버전 클라이언트를 대조하고, 기존 키 포맷과 맞는지 확인한다. 네 줄짜리 minisign 원문을 GPUI에 사용하고 이를 한 번 base64로 감싼 값을 기존 설치본에 제공한다. 별도 자산 `.sig` 파일은 게시하지 않는다.
- Tauri의 `verify_signature`는 파일 및 전역 서명을 검증한 뒤에만 trusted comment를 읽는다. 탭으로 나눈 필드 중 `version:`의 값이 없으면 `requireSignedVersion: true`에서 거부한다. 앞의 `v`를 제거한 SemVer가 같아야 하며 파싱 불가 시 원문을 비교한다. GPUI는 공백으로 구분한 같은 토큰에 `VersionBinding::Required`를 적용한다. 두 비교 규칙이 일치하도록 정식 배포 버전은 빌드 메타데이터 없는 `X.Y.Z`로 한정한다.
- `StaticManifestSource`에서 목록 서명을 먼저 확인하고 `Verification::Strict`로 파일 크기·SHA-256·minisign을 검증한다. 서명된 구버전 파일에 새 버전 번호를 붙이면 거부한다. Mac은 번들 버전도 대조한다. ad-hoc은 `CodeSigning::Off`로 설정했다. OS 코드 서명과 업데이트 키는 별도다. 서명된 목록을 오래 재전송해 새 버전을 숨길 위험은 남는다. 정기 재서명 운영을 정하기 전에는 장기간 릴리스가 없는 앱이 만료되어 업데이트를 못 받지 않도록 `expires`를 생략한다.
- 키를 교체할 때는 기존 키를 가진 0.3.x 사용자를 고려해야 한다. 키 분실 시 이들에게 새 키를 신뢰시키는 자동 경로가 사라진다. 공개 전 백업을 확인하고 임의로 교체하지 않는다.

## 설치 형식과 이전

| Tauri 플랫폼 | GPUI의 OS / CPU / 형식 | Tauri가 받는 파일 | GPUI가 받는 파일 |
| --- | --- | --- | --- |
| `darwin-aarch64` | `macos / aarch64 / dmg` | `*_aarch64.app.tar.gz` | `*_aarch64.dmg` |
| `darwin-x86_64` | `macos / x86_64 / dmg` | `*_x64.app.tar.gz` | `*_x64.dmg` |
| `windows-x86_64` | `windows / x86_64 / nsis` | `*_x64-setup.exe` | 같은 NSIS 설치 파일 |
| `linux-x86_64-deb` | `linux / x86_64 / deb` | `*_amd64.deb` | 같은 deb |
| `linux-x86_64-rpm` | `linux / x86_64 / rpm` | `*.x86_64.rpm` | 같은 rpm |

모든 형식에서 제품명 `ADOFAI Mod Manager`, 식별자 `com.kgh.ADOFAIModManager`, 실행 파일명 `adofai-mod-manager`와 기존 설치 경로를 지킨다. Windows는 실행 파일에 `.exe`를 붙인다. `UMMInstallerEngine`은 메인 실행 파일 옆에 둔다. 엔진·`UMMPayload`·`ThirdPartyNotices`까지 매번 함께 교체한다. `.zip`은 `UMM Mod Archive`를 여는 보조 앱으로 등록한다. 버전 경로 또는 번들 ID만 같다고 웹뷰의 설정이 자동으로 이전되지는 않는다. 첫 실행 시 저장 언어와 자동 업데이트 설정을 이관한 뒤 업데이트 UI를 시작하고, 복구용 기존 저장소는 지우지 않는다.

### macOS

`bun run package:macos`는 릴리스 빌드를 만든 뒤 [패키징 스크립트](../../scripts/package-macos.mjs)를 실행한다. 스크립트는 기본으로 Cargo의 앱 버전과 `target/release`의 앱·엔진을 쓴다. 별도 `--binary`를 지정하고 `--engine`을 생략하면 .NET 10 Native AOT로 해당 아키텍처용 엔진도 빌드한다. 엔진 게시, macOS 대상 검사와 페이로드 복사는 [공통 빌드 모듈](../../scripts/desktop-engine.mjs)에서 개발 빌드와 공유한다. 이전에 준비한 엔진을 사용할 때는 `--engine target/release/UMMInstallerEngine`처럼 명시한다. Apple Silicon은 macOS 14.0, Intel은 12.0을 하한으로 한다. `lipo`와 `otool`로 앱과 엔진의 실제 아키텍처·하한을 확인하고, Harmony 구성과 아이콘·문서 연결을 검사한다. 예를 들어 Apple Silicon에서 워크스페이스를 빌드할 때는 다음을 실행한다.

```sh
MACOSX_DEPLOYMENT_TARGET=14.0 cargo build --locked --release -p adofai-mod-manager
bun scripts/package-macos.mjs --binary target/release/adofai-mod-manager \
  --version 0.3.2 --arch arm64 --out build/macos-arm64/0.3.2
```

`Contents/MacOS`에 두 실행 파일을 두고 `Contents/Resources`에 리소스를 둔다. 실행 파일과 번들을 안쪽부터 ad-hoc 서명한 뒤 `codesign --verify --deep --strict`를 실행한다. DMG와 tar 파일의 최상위에 같은 `ADOFAI Mod Manager.app` 하나를 넣는다. Tauri는 tar의 첫 경로 요소를 제거하고 기존 앱과 교체한 뒤 같은 실행 경로로 재시작한다. GPUI는 DMG를 읽기 전용으로 마운트하고 `ditto`로 복사한 다음 기존 번들 옆에서 이름을 바꿔 교체한다. 새 번들 이동 실패 시 기존 번들을 되돌린다. 설치 위치가 읽기 전용이거나 부모 폴더에 쓸 수 없으면 GPUI는 권한을 올리지 않는다. 앱을 사용자가 쓸 수 있는 폴더에 복사해야 한다. OS 하한을 올릴 때는 기존 설치본도 후보를 받는다는 점에 유의한다.

### Windows

- **권장 후보**는 NSIS 3의 `makensis`와 전용 `.nsi`다. 기존 설치본의 사용자별 설치 폴더·제품 등록 키·제거 프로그램·시작 메뉴·ZIP 연결을 인수하고 Korean, English, SimpChinese를 포함한다. 기존 Tauri의 passive 호출인 `/P /UPDATE /R /ARGS ...`를 처리해야 한다. 실행 중인 앱이 종료될 때까지 기다린 뒤 리소스를 포함한 전체 설치를 교체하고 성공한 경우에만 재실행한다. 기존 인수로 받은 ZIP 경로는 공백·한글·따옴표를 포함할 수 있다. 새 설치와 업데이트, 취소·실패 복구, 중복 등록과 이중 실행을 각각 시험한다.
- GPUI 기본 `.exe` 교체는 설치 프로그램 자체를 메인 실행 파일로 덮을 수 있어 NSIS에 쓰지 않는다. 현재 드라이버는 검증한 설치 프로그램을 `/P /UPDATE /R`로 시작한 뒤 앱을 닫고, 재시작은 NSIS에 맡긴다. 설치 프로그램 실행 후의 실패는 설치 프로그램이 복구해야 한다. 읽기 전용 경로 및 UAC가 필요한 설치는 추가 검증 대상이다.
- WiX로 MSI를 만들면 기본 MSI 설치기를 쓸 수 있다. 기존 NSIS 제거와 MSI 제품 코드·업그레이드 코드, 설치 범위, 대기 및 재실행까지 설계해야 한다. 단일 실행 파일 교체는 엔진과 페이로드를 버전별로 내장·추출하고 이전 파일을 정리할 때만 안전하다. 그 경우에도 최초 설치와 기존 NSIS 브리지는 필요하다.

### Linux

- `dpkg-deb`와 `rpmbuild` 또는 nFPM으로 같은 바이너리 트리에서 패키지를 만든다. 기존 패키지의 실제 Package/Name·버전 순서·설치 경로를 이전 배포본과 대조한다. 실행 파일과 엔진, 리소스를 전용 디렉터리에 함께 놓고 기존 명령 경로와 데스크톱 항목, 아이콘, ZIP MIME 연결을 유지한다. WebKitGTK 의존성은 제거하고 GPUI의 런타임 라이브러리를 배포판별로 확인한다. 서로 다른 패키지에 설치 형식 표식을 남겨 앱이 실제 형식을 읽도록 한다. `/etc/os-release`는 추천용이라 설치 증거로 쓰지 않는다.
- [설치 프로토타입](../../crates/amm-update/src/linux.rs)은 패키지 관리자가 최종 경로를 쓰므로 엔진에 임시 경로를 지정해 쓰기 권한을 검사한다. 일반 사용자로 다운로드·검증한 뒤 명시적 동의가 있을 때만 `pkexec dpkg -i` 또는 `pkexec rpm -U`를 실행한다. pkexec를 시작할 수 없거나 127을 반환하면 `sudo -A`와 전용 `SUDO_ASKPASS`를 쓴다. zenity를 먼저 찾고 없으면 kdialog를 쓴다. 암호는 앱을 거치지 않는다. 사용자가 취소했거나 패키지 설치가 이미 실패하면 두 번째 설치를 시도하지 않는다. 절대 경로, Polkit, 인증 대화상자, 임시 디렉터리의 실행 권한, 누락된 의존성과 재시작은 실제 배포판에서 검증해야 한다.
- GPUI에서 AppImage를 다시 지원할 수 있으나 자체 포함 라이브러리와 데스크톱 통합을 시험해야 한다. `.tar.gz`는 쓰기 가능한 전용 디렉터리 전체를 `install_root`로 지정하는 휴대용 배포에 적합하다. 패키지 관리 대상 경로에는 어느 쪽도 덮어쓰지 않는다. 0.2.6이 마지막 Tauri AppImage다. 이전 버전은 파일 형식을 검사하지 않고 자신을 덮어쓰므로 이후 `latest.json`에 공통 `linux-x86_64` 키를 절대 넣지 않는다.

## 앱 연결

[AppUpdates](../../crates/amm-update/src/lib.rs)를 환경 설정과 번역기를 읽은 뒤 첫 렌더링 전에 한 번만 만든다. `linux_package`는 설치된 형식에 따른 `Some(LinuxPackage::Deb)` 또는 `Some(LinuxPackage::Rpm)`이다. 다른 OS에서는 `None`이다. Linux에서 형식을 모르면 업데이트를 제공하지 않는다.

```rust
let runtime = runtime.clone();
let updates = cx.new(|cx| {
    AppUpdates::new(app_version(), locale.language(), Some(prefs.auto_update), linux_package, cx)
        .with_install_lock(move || runtime.try_update())
});
updates.update(cx, |updates, cx| updates.bind_window(window, cx));
cx.observe(&updates, |_, _, cx| cx.notify()).detach();
```

- 설정 저장은 앱이 담당한다. 언어를 바꾸면 `set_language`, 자동 업데이트를 바꾸면 `set_automatic`을 호출한다. 누락된 설정은 기본으로 켠다. 꺼진 동안에는 수동 `check`만 허용한다. 다시 켜거나 창이 활성화되거나 네트워크 복구 시각에 마지막 확인 시작으로부터 30분이 지났다면 확인한다. 창은 `bind_window`, 네트워크 복구는 셸에서 `wake`로 연결한다. 예약 확인은 엔티티가 담당한다.
- `view().blocking()`으로 시작 화면과 설치 중 화면을 결정한다. 확인 10초, 다운로드·검증 5분의 제한이 지나면 해당 시도의 수신기를 버리고 앱을 연다. 블로킹 메타데이터 요청은 늦게 끝날 수 있어도 그 결과를 적용하지 않는다. `confirming()` 상태에서는 `CONFIRM_TITLE_KEY`, `CONFIRM_DESCRIPTION_KEY`, `admin_warning_key()`, `NOTES_KEY`를 사용한다. 동의는 `confirm`, 닫기와 나중에 설치는 `defer`다. 확인 또는 다운로드 중 미뤄도 검증은 계속되며 이후 창을 다시 띄우지 않는다.
- 설정에서는 `running`과 `status_key()`, `notes`, `action_key()`를 표시한다. 번역의 `version`은 `available`이다. 진단용 원문 오류는 노출하지 않는다. 실행 중에는 `restart`로만 설치한다. 엔진 작업·다운로드·대기 또는 확인 중인 가져오기 상태를 `set_busy`로 즉시 동기화하고 `can_restart()`를 버튼에 반영한다. 클릭 직후에도 네이티브 잠금을 잡아 재시작까지 유지한다. 설치 실패 시 잠금을 풀고 같은 검증 파일로 재시도한다. 검증 실패 시 새로 확인한다. 다운로드는 앱을 닫을 때까지 유지한다.
- 일반 디버그 빌드는 수동 확인도 네트워크에 연결하지 않는다. `test-updates`를 명시한 시험 빌드만 `AMM_UPDATE_MANIFEST_URL=http://127.0.0.1:<포트>/gpui.json` 및 임시 공개 키 `AMM_UPDATE_PUBKEY`를 읽는다. 두 값이 없으면 동작하지 않는다. 일반 배포 빌드는 환경 변수 대신 컴파일된 URL과 공개 키만 사용한다.

## 릴리스 순서와 복구

아래는 승인 후 복구할 배포 절차다. 현재 CI는 엔진과 워크스페이스, 두 목록의 생성 및 검증 스크립트를 테스트한다. `release.yml`의 `migration-gate`는 배포 계약을 검증할 때까지 유지한다.

1. 워크스페이스의 앱 버전과 태그 `vX.Y.Z`를 맞춘다. Linux에서는 GPUI 0.2.2와 호환되는 `libc` 0.2.189 잠금을 확인한다. [릴리스 테스트](../../scripts/prepare-update-release.test.mjs)와 Rust 검사를 통과한 동일한 커밋으로 각 OS를 빌드한다.
2. macOS 작업은 두 아키텍처의 앱과 엔진을 묶고 엔진 프로토콜을 검사한 뒤 아키텍처별 DMG와 tar를 서명한다. 승인과 실기 검증 후 Windows·Linux 설치 파일도 같은 버전으로 준비한다. 각 작업은 `update-<Rust target>`에 설치 파일과 같은 이름의 `.sig`를 보관한다.
3. 모든 작업이 성공해야 초안 생성 단계로 넘어간다. 두 Mac의 DMG·tar, Windows NSIS, deb, rpm 일곱 파일을 확인하고 두 목록을 만든 뒤 GPUI 목록에 서명한다. 누락·중복·서명 버전 불일치 시 중단한다. 초안 업로드 후 [검사기](../../scripts/verify-update-release.mjs)에서 GitHub의 `untagged-*` 경로를 태그 경로로 바꾸어 URL을 대조하고, GPUI 파일 크기와 제공된 다이제스트를 확인한다. 목록 생성기의 서명 주석 검사는 암호학적 검증을 대신하지 않는다.
4. 플랫폼별 0.3.x → 후보, 이전 GPUI → 후보 설치와 재시작, 설정·ZIP·엔진 동작을 확인한 뒤 수동으로 최신 릴리스로 공개한다. 정식 공개 전 문제는 초안을 비공개로 유지하고 새 태그로 고친다. 공개 후 문제는 직전의 정상 호환 릴리스를 최신으로 지정해 추가 노출을 막고, 두 채널에서 모두 받을 수 있는 더 높은 버전의 수정본을 낸다. 이미 다운로드를 미룬 사용자는 기존 파일을 보유하므로 앱 종료 후 재확인을 안내한다. 이미 설치한 사용자는 자동 다운그레이드되지 않는다. 같은 태그의 서명 파일을 교체하지 않는다.

### 로컬 확인 범위

2026-12-14 Apple Silicon에서 임시 키와 루프백 HTTP만 사용했다. 대상은 `~/amm-gpui/e2e/updates/` 아래의 복사본과 `update-fixture` 예제다. GPUI 0.3.2는 DMG를 받아 승인 뒤 0.4.0으로 재시작했다. Tauri 0.3.2(`a700abd`)는 실제 시작 대화상자에서 승인한 뒤 tar로 같은 GPUI 0.4.0을 실행했다. 두 결과의 실행 파일 해시가 후보와 일치했고 번들 서명 검사와 엔진 프로토콜 검사도 통과했다. 0.4.0 서명 파일을 0.4.1로 알린 목록은 거부됐다. 별도 `~/amm-gpui/e2e/gpui-page-catalog/`에서는 실제 GPUI 앱을 시험 채널로 빌드해 0.3.2 → 0.4.0 교체를 확인했다. 미루기, ZIP 잠금, 설정에서 승인과 재실행을 거쳐 설치본의 SHA-256과 코드 서명을 확인했다. Intel Mac, Windows, Linux에서는 실제 교체 검증이 남아 있다.
