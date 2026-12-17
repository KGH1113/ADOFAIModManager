# GPUI 앱 배포와 기존 설치본 이전

## 승인된 배포 방식

2026-12-14에 다음 다섯 가지를 승인했다. 실제 기기 검증이 이번 단계의 범위다. **공개 배포는 승인되지 않았다.** [Release 워크플로](../../.github/workflows/release.yml)는 태그를 빌드하고 서명된 산출물만 보관한다. 기존 태그의 수동 실행에서 `create_draft`를 명시적으로 선택한 경우에만 비공개 초안을 만든다.

| 항목 | 승인한 내용 |
| --- | --- |
| 기존 사용자 | 모든 정식 릴리스에 `latest.json`과 Mac 두 아키텍처용 `.app.tar.gz`를 포함한다. 첫 GPUI 릴리스를 건너뛴 사용자도 같은 주소에서 최신 호환 버전을 받는다. |
| Windows | NSIS의 사용자별 설치와 세 언어를 유지한다. Tauri와 GPUI가 같은 설치 파일을 실행한다. |
| Linux | deb·rpm을 유지하고 GPUI AppImage를 추가한다. 각 형식은 같은 형식으로만 올린다. |
| 서명 | 기존 minisign 키와 CI 비밀 값을 유지한다. macOS는 ad-hoc으로 서명하고 Windows Authenticode는 적용하지 않는다. |
| 공개 범위 | 자동 공개와 태그 생성은 금지한다. 실제 업데이트 검증을 마친 뒤 공개 여부는 별도로 결정한다. |

## 업데이트 주소와 신뢰 기준

기본 주소는 `https://github.com/KGH1113/ADOFAIModManager/releases/latest/download/`다. GitHub Releases의 정적 파일을 쓰면 앱마다 GitHub API 할당량을 소모하지 않는다. 본문에 넣는 파일 URL은 `releases/download/vX.Y.Z/<파일명>`으로 고정한다. 확인과 다운로드 사이에 최신 버전이 바뀌어도 같은 바이트를 받는다.

| 파일 | 소비자 | 필드와 서명 |
| --- | --- | --- |
| `latest.json` | 기존 Tauri | `version`, `notes`, `pub_date`, `platforms`를 유지한다. 각 항목은 `url`과 기존 minisign 서명 파일을 base64로 감싼 `signature`를 갖는다. |
| `gpui.json` | GPUI | `schema_version: 1`, `version`, `notes`, `published_at`, `assets`를 쓴다. 각 항목에 `name`, `url`, `os`, `arch`, `format`, `size`, `sha256`, 원문 minisign `signature`를 넣는다. |
| `latest.json.minisig` | 배포 검증 | `latest.json` 전체에 대한 별도 서명이다. 구형 Tauri는 목록에 담긴 설치 파일 서명을 확인한다. |
| `gpui.json.minisig` | GPUI | 최종 `gpui.json`의 바이트 전체에 대한 원문 minisign 서명이다. 줄바꿈까지 보존한다. |

두 스키마를 하나의 `latest.json`으로 합치는 것도 가능하다. 확인한 `tauri-plugin-updater 2.12.0`의 `RemoteRelease` 역직렬화는 `platforms`가 있으면 정적 목록으로 처리하며, `gpui-updater-core 0.4.4`의 `Manifest`는 추가 필드를 허용한다. 다만 Mac에서 고르는 파일과 서명 표기가 다르고, 한쪽 형식 변경이나 긴급 복구가 다른 쪽까지 건드릴 수 있다. [생성기](../../packaging/prepare-update-release.mjs)는 같은 입력으로 두 파일을 만들고 날짜·버전·노트를 일치시킨다. 게시 직후 캐시 때문에 목록과 서명이 일시적으로 어긋나면 설치를 거부하고 재시도한다.

### 서명 키와 버전

- 기존 공개 키는 Tauri 설정의 `plugins.updater.pubkey`를 base64로 푼 텍스트의 둘째 줄이다. [드라이버](../../crates/amm-effects/src/updater/driver.rs)의 `PUBLIC_KEY`는 `RWTHl3u3FjNwYY2/zmmB1fc5ds9TBMb4wLW2K6G3i9IMkq3neqj+B0RR`이다. 배포용 비밀 키는 서명 단계에만 제공한다. `TAURI_SIGNING_PRIVATE_KEY`와 `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`는 기존 CI 비밀 값을 그대로 사용한다.
- 격리된 임시 디렉터리에서 기존 `@tauri-apps/cli` 2.11.5의 `signer sign --app-version X.Y.Z`만 사용한다. 각 설치 파일과 두 목록의 서명은 `minisign -Vm`과 기존 공개 키로 다시 확인한다. 네 줄짜리 minisign 원문을 GPUI에 사용하고 이를 한 번 base64로 감싼 값을 기존 설치본에 제공한다. 별도 자산 `.sig` 파일은 게시하지 않는다.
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
| `linux-x86_64-appimage` | `linux / x86_64 / appimage` | `*_amd64.AppImage` | 같은 AppImage |

모든 형식에서 제품명 `ADOFAI Mod Manager`, 식별자 `com.kgh.ADOFAIModManager`, 실행 파일명 `adofai-mod-manager`와 기존 설치 경로를 지킨다. Windows는 실행 파일에 `.exe`를 붙인다. `UMMInstallerEngine`은 메인 실행 파일 옆에 둔다. 엔진·`UMMPayload`·`ThirdPartyNotices`까지 매번 함께 교체한다. `.zip`은 `UMM Mod Archive`를 여는 보조 앱으로 등록한다. 버전 경로 또는 번들 ID만 같다고 웹뷰의 설정이 자동으로 이전되지는 않는다. 첫 실행 시 저장 언어와 자동 업데이트 설정을 이관한 뒤 업데이트 UI를 시작하고, 복구용 기존 저장소는 지우지 않는다.

### macOS

`bun run package:macos`는 릴리스 빌드를 만든 뒤 [패키징 스크립트](../../packaging/package-macos.mjs)를 실행한다. 스크립트는 기본으로 Cargo의 앱 버전과 `target/release`의 앱·엔진을 쓴다. 별도 `--binary`를 지정하고 `--engine`을 생략하면 .NET 10 Native AOT로 해당 아키텍처용 엔진도 빌드한다. 엔진 게시, macOS 대상 검사와 페이로드 복사는 [공통 빌드 모듈](../../packaging/desktop-engine.mjs)에서 개발 빌드와 공유한다. 이전에 준비한 엔진을 사용할 때는 `--engine target/release/UMMInstallerEngine`처럼 명시한다. Apple Silicon은 macOS 14.0, Intel은 12.0을 하한으로 한다. `lipo`와 `otool`로 앱과 엔진의 실제 아키텍처·하한을 확인하고, Harmony 구성과 아이콘·문서 연결을 검사한다. 예를 들어 Apple Silicon에서 워크스페이스를 빌드할 때는 다음을 실행한다.

```sh
MACOSX_DEPLOYMENT_TARGET=14.0 cargo build --locked --release -p adofai-mod-manager
bun packaging/package-macos.mjs --binary target/release/adofai-mod-manager \
  --version 0.3.2 --arch arm64 --out build/macos-arm64/0.3.2
```

`Contents/MacOS`에 두 실행 파일을 두고 `Contents/Resources`에 리소스를 둔다. 실행 파일과 번들을 안쪽부터 ad-hoc 서명한 뒤 `codesign --verify --deep --strict`를 실행한다. DMG와 tar 파일의 최상위에 같은 `ADOFAI Mod Manager.app` 하나를 넣는다. Tauri는 tar의 첫 경로 요소를 제거하고 기존 앱과 교체한 뒤 같은 실행 경로로 재시작한다. GPUI는 DMG를 읽기 전용으로 마운트하고 `ditto`로 복사한 다음 기존 번들 옆에서 이름을 바꿔 교체한다. 새 번들 이동 실패 시 기존 번들을 되돌린다. 설치 위치가 읽기 전용이거나 부모 폴더에 쓸 수 없으면 GPUI는 권한을 올리지 않는다. 앱을 사용자가 쓸 수 있는 폴더에 복사해야 한다. OS 하한을 올릴 때는 기존 설치본도 후보를 받는다는 점에 유의한다.

### Windows

[패키징 스크립트](../../packaging/package-windows.mjs)는 `makensis`와 [설치 스크립트](../../packaging/package-windows.nsi)를 사용한다. `bun run build` 뒤 `bun packaging/package-windows.mjs --engine target/release/UMMInstallerEngine.exe --out build/windows`를 실행한다. NSIS 3은 `MAKENSIS`, 기본 설치 경로, 기존 Tauri 캐시 또는 PATH에서 찾는다.

- `HKCU\\Software\\kgh\\ADOFAI Mod Manager`의 기존 경로와 `Installer Language`를 읽는다. 기본 위치는 `%LOCALAPPDATA%\\ADOFAI Mod Manager`다. `HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\ADOFAI Mod Manager`의 버전·제품·제거 정보를 갱신하고 기존 시작 메뉴 바로 가기와 `UMM Mod Archive` 연결을 이어받는다. 이전 ZIP 연결을 보존하고 다른 프로그램이 연결을 인수했다면 제거 시 덮어쓰지 않는다. Windows의 사용자 선택 기본 앱은 강제로 변경하지 않는다.
- Korean, English, SimpChinese를 포함한다. Tauri의 `/P /UPDATE /R /ARGS ...` 호출은 설치 경로·언어 선택을 생략하고 `/ARGS` 뒤의 원래 따옴표를 유지한다. 대상 실행 파일의 쓰기 잠금이 풀릴 때까지 최대 60초 기다린다. 같은 볼륨에 임시로 풀고 관리 대상 파일과 리소스 디렉터리를 통째로 교체한다. 이동 중 실패하면 기존 파일을 복원한다. 등록 실패 시 재실행하지 않으며 수동 복구가 필요할 수 있다. `/R` 요청은 설치 성공 콜백에서만 실행한다.
- 제거가 끝나면 현재 사용자의 Windows PowerShell이 제거 프로세스 종료를 기다렸다가 해당 프로세스의 `%TEMP%\~nsu*.tmp\Un.exe` 사본 하나와 빈 상위 폴더만 지운다. 다른 앱의 제거 파일과 구버전이 남긴 사본은 소유자를 구별할 수 없어 검색하거나 삭제하지 않는다. PowerShell 실행이 차단되거나 파일 잠금이 재시도 후에도 풀리지 않으면 사본이 남을 수 있다.
- GPUI 기본 `.exe` 교체는 설치 프로그램 자체를 메인 실행 파일로 덮을 수 있어 NSIS에 쓰지 않는다. 현재 드라이버는 검증한 설치 프로그램을 `/P /UPDATE /R`로 시작한 뒤 앱을 닫고, 재시작은 NSIS에 맡긴다. 설치 프로그램 실행 후의 실패는 설치 프로그램이 복구해야 한다. 읽기 전용 경로 및 UAC가 필요한 설치는 추가 검증 대상이다.
- WiX로 MSI를 만들면 기본 MSI 설치기를 쓸 수 있다. 기존 NSIS 제거와 MSI 제품 코드·업그레이드 코드, 설치 범위, 대기 및 재실행까지 설계해야 한다. 단일 실행 파일 교체는 엔진과 페이로드를 버전별로 내장·추출하고 이전 파일을 정리할 때만 안전하다. 그 경우에도 최초 설치와 기존 NSIS 브리지는 필요하다.

### Linux

[Linux 패키징 스크립트](../../packaging/package-linux.mjs)는 x86_64에서 `dpkg-deb`, `rpmbuild`, ImageMagick, `appimagetool`을 사용한다. `bun run build` 뒤 `bun packaging/package-linux.mjs --engine target/release/UMMInstallerEngine --out build/linux`를 실행한다. 별도 도구 경로는 `APPIMAGETOOL`로 지정한다.

- v0.3.2 공개 deb와 rpm에서 확인한 패키지 이름은 `adofai-mod-manager`다. deb는 `X.Y.Z`와 `amd64`, rpm은 `0:X.Y.Z-1`과 `x86_64`를 유지한다. 두 파일은 각각 `/usr/bin/adofai-mod-manager`, `/usr/bin/UMMInstallerEngine`에 설치된다. 리소스는 `/usr/lib/ADOFAI Mod Manager/{UMMPayload,ThirdPartyNotices}`에 둔다. 엔진은 개발용으로 실행 파일 옆을 먼저 찾는다.
- `/usr/share/applications/ADOFAI Mod Manager.desktop`과 hicolor의 `32x32`, `128x128`, `256x256@2` 아이콘 파일을 유지한다. 실제 v0.3.2 deb의 데스크톱 파일에는 설정에 있던 ZIP MIME 선언과 파일 인수가 누락되어 있었다. 이번 패키지에는 `MimeType=application/zip;` 및 `Exec=adofai-mod-manager %F`를 명시했다.
- WebKitGTK·GTK 의존성을 제거했다. XCB·xkbcommon 및 X11 확장, Wayland, Vulkan, fontconfig·FreeType, D-Bus와 엔진용 ICU·OpenSSL·zlib 등을 명시한다. Vulkan 드라이버와 포털은 호스트에서 제공한다. rpm의 기존 License 필드는 비어 있어 임의의 사용 허가를 부여하지 않고 `LicenseRef-Unknown`으로 표기한다.
- `/usr/lib/ADOFAI Mod Manager/install-format`은 `deb`, `rpm`, `appimage` 중 한 줄이다. `LinuxPackage::detect()`는 표식이 없으면 실제 마운트 여부와 dpkg·rpm의 실행 파일 소유권을 확인한다. 배포판 이름으로 패키지를 추측하지 않는다.
- [패키지 설치기](../../crates/amm-effects/src/updater/linux.rs)은 패키지 관리자가 최종 경로를 쓰므로 엔진에 임시 경로를 지정해 쓰기 권한을 검사한다. 일반 사용자로 다운로드·검증한 뒤 명시적 동의가 있을 때만 `pkexec dpkg -i` 또는 `pkexec rpm -U`를 실행한다. pkexec를 시작할 수 없거나 127을 반환하면 `sudo -A`와 전용 `SUDO_ASKPASS`를 쓴다. zenity를 먼저 찾고 없으면 kdialog를 쓴다. 암호는 앱을 거치지 않는다. 사용자가 취소했거나 패키지 설치가 이미 실패하면 두 번째 설치를 시도하지 않는다. 절대 경로, Polkit, 인증 대화상자, 임시 디렉터리의 실행 권한, 누락된 의존성과 재시작은 실제 배포판에서 검증해야 한다.
- AppImage에는 같은 트리와 루트의 AppRun, 데스크톱 항목, 아이콘을 담는다. 시스템 라이브러리와 FUSE가 필요하다. `gpui-updater`가 `$APPDIR`에 속하는 실행 파일과 실제 `$APPIMAGE` 경로를 확인한 경우에만 원본 이미지를 교체한다. 단순히 압축을 푼 디렉터리에 실행 중인 이미지 파일을 덮어쓰지 않는다. 재시작 경로는 셸에 위치 인수로 전달해 공백과 따옴표를 보존한다.

### 0.2.6 AppImage 이전 근거

**`linux-x86_64-appimage`만 사용한다.** `linux-x86_64` 공통 키는 생성·검증 양쪽에서 허용하지 않는다. `linux-x86_64-deb`와 `linux-x86_64-rpm`은 매번 필수다. 세 형식 모두 확장자를 검사하므로 deb나 rpm이 AppImage를 전달받을 수 없다.

1. `git show v0.2.6:src-tauri/Cargo.lock`의 `tauri-plugin-updater`는 2.12.0이다. 그 태그의 `src-tauri/src/updates.rs`는 별도 target을 지정하지 않는다. 서명 키와 `requireSignedVersion`도 0.3.x와 같다.
2. `tauri-utils/src/platform.rs`의 `bundle_type()`과 플러그인의 `src/updater.rs`의 `installer_for_bundle_type`, `Installer::name`, `get_urls`를 확인했다. 실제 0.2.6 AppImage(SHA-256 `ad1ea122fb68427a448db8921aa2f3f59037703d832c61bc55c5413cc0422e6d`)를 Ubuntu에서 `unsquashfs -o 944632 -cat`으로 읽은 결과 실행 파일 안의 표식은 `__TAURI_BUNDLE_TYPE_VAR_APP`이다. 따라서 `appimage` 접미사가 붙은 키를 먼저 조회한다. v0.3.2 deb와 rpm의 대응 표식은 각각 `_DEB`, `_RPM`이었다.
3. `install_inner`에서 deb와 rpm은 각각 패키지 설치기로 가고, `install_appimage`는 gzip 아카이브 외에 원본 실행 이미지도 지원한다. 같은 파일 시스템에서 기존 파일을 백업하고 새 바이트를 쓰며 권한을 보존한다. 표식을 인식할 수 없는 구버전은 공통 키가 없으므로 업데이트를 받지 않는다. 구형 안내창은 표식 없는 기존 마운트에만 남겨 두며 GPUI AppImage에는 표시하지 않는다. 실제 0.2.6에서 후보로 재시작하는 시험은 다음 기기 QA 항목이다.

## 앱 제거와 업데이트 캐시

검증한 설치 파일은 사용자별 캐시의 `com.kgh.ADOFAIModManager/<채널>/<아키텍처>/<형식>/`에 둔다. 배포판 채널은 `updates`, 루프백 시험판 채널은 `test-updates`다. `verified-X.Y.Z`는 다음 실행에서 다시 검증할 설치 파일이고 `copying`은 로컬 복사 중인 파일이다. `cache.lock`은 같은 캐시를 동시에 바꾸지 않도록 보호한다.

- **Windows**에서 NSIS로 앱을 완전히 제거하면 무인·대화형 모두 `%LOCALAPPDATA%\com.kgh.ADOFAIModManager` 아래 두 채널의 `x86_64\nsis`에서 위 파일과 비어 있는 상위 폴더를 정리한다. Temp에서도 이 앱의 사용이 끝난 다운로드, 검증 완료 파일과 인계한 설치 파일을 정리한다. 사용 중인 잠금, 다른 파일, 설정, 디렉터리 연결은 건드리지 않는다. `/UPDATE`가 붙은 교체 과정에서는 제거기가 캐시와 임시 다운로드를 모두 유지한다.
- **macOS**에서 앱 번들을 휴지통으로 옮겨도 `~/Library/Caches/com.kgh.ADOFAIModManager/<채널>/<아키텍처>/dmg/`는 남는다.
- **Linux**에서 deb·rpm을 제거해도 패키지 관리자는 사용자의 홈 디렉터리를 정리하지 않는다. AppImage 파일을 지워도 별도 제거기가 실행되지 않는다. 세 형식 모두 캐시는 `$XDG_CACHE_HOME/com.kgh.ADOFAIModManager/<채널>/x86_64/<형식>/`에 남는다. 절대 경로로 지정한 `XDG_CACHE_HOME`이 없으면 `~/.cache`를 쓰며 형식은 `deb`, `rpm`, `appimage` 중 하나다.

macOS와 Linux에서 캐시도 지우려면 앱과 설치 프로그램을 모두 종료한 뒤 해당 형식 폴더에서 위 캐시 파일만 삭제한다. 남겨 둔 경우 재설치 후 다음 업데이트 확인 때 최신 목록에 맞춰 다시 검증하거나 정리한다.

## 앱 연결

앱 업데이트의 결정은 모두 [app_update](../../crates/amm-domain/src/app_update/)가 한다. 단계, 화면에 보일 값, 확인 시점, 낡은 결과 버리기, 설치 잠금이 거기에 있다. [AppUpdates](../../crates/amm-effects/src/updater/mod.rs)는 gpui-updater 엔티티와 시간제한·주기 확인 타이머, 네이티브 잠금을 맡아 `app_update::Effect`를 실행하고 `Observed`, `Timeout`, `CheckTick`, `LockResult` Action으로 답한다. 스토어는 시작할 때 `Startup`을 보내고 창 활성화와 네트워크 복구 때 `Wake`를 보낸다. 저장된 언어, 자동 업데이트, 알림 값은 flow가 `SetLanguage`, `SetAutomatic`, `SetNotify`로 옮긴다. `linux_package`는 설치된 형식에 따른 `Some(LinuxPackage::Deb)`, `Some(LinuxPackage::Rpm)`, `Some(LinuxPackage::AppImage)` 중 하나다. 다른 OS에서는 `None`이다. Linux에서 형식을 모르면 업데이트를 제공하지 않는다.

```rust
let updater = cx.new(|cx| {
    AppUpdates::new(app_version(), linux_package, sink, cx)
        .with_install_lock(move || runtime.try_update())
});
let state = app_update::State::new(version, language, Some(prefs.auto_update), prefs.update_notify,
    updater.read(cx).enabled(), updater.read(cx).needs_admin());
```

- 설정 저장은 `settings::Effect::Save`가 한다. 언어를 바꾸면 `SetLanguage`, 자동 업데이트를 바꾸면 `SetAutomatic`이 flow에서 간다. 누락된 설정은 기본으로 켠다. 꺼진 동안에는 수동 `check`만 허용한다. 다시 켜거나 창이 활성화되거나 네트워크 복구 시각에 마지막 확인 시작으로부터 30분이 지났다면 확인한다. 창 활성화와 네트워크 복구는 `Wake` Action이다. 예약 확인 타이머는 엔티티가 담당하고 `CheckTick`으로 알린다.
- `state.blocking()`으로 시작 화면과 설치 중 화면을 결정한다. 확인 10초, 다운로드·검증 5분의 제한이 지나면 해당 시도의 수신기를 버리고 앱을 연다. 블로킹 메타데이터 요청은 늦게 끝날 수 있어도 그 결과를 적용하지 않는다. `confirming()` 상태에서는 `CONFIRM_TITLE_KEY`, `CONFIRM_DESCRIPTION_KEY`, `admin_warning_key()`, `NOTES_KEY`를 사용한다. 동의는 `Confirm`, 닫기와 나중에 설치는 `Defer`다. 확인 또는 다운로드 중 미뤄도 검증은 계속되며 이후 창을 다시 띄우지 않는다.
- 설정에서는 `running`과 `status_key()`, `notes`, `action_key()`를 표시한다. 번역의 `version`은 `available`이다. 진단용 원문 오류는 노출하지 않는다. 실행 중에는 `restart`로만 설치한다. 엔진 작업·다운로드·대기 또는 확인 중인 가져오기 상태를 `SetBusy`로 즉시 동기화하고 `can_restart()` 버튼에 반영한다. 클릭 직후에도 네이티브 잠금을 잡아 재시작까지 유지한다. 설치 실패 시 잠금을 풀고 같은 검증 파일로 재시도한다. 검증 실패 시 새로 확인한다. 검증된 파일은 앱을 닫은 뒤에도 사용자 캐시의 `com.kgh.ADOFAIModManager/updates/<아키텍처>/<형식>/verified-<버전>`에 보관한다. 시험판은 `test-updates` 아래에 별도로 보관한다.
- 다음 확인에서 서명된 목록을 읽은 뒤 같은 버전의 캐시 파일만 새 임시 `download_dir`에 복사한다. gpui-updater가 크기, SHA-256, minisign 서명과 버전 일치 여부 및 운영체제별 요구 사항을 다시 확인한다. macOS에서는 번들 버전도 확인한다. 재검증을 통과한 파일만 설치를 제안한다. 최신 버전이 바뀌거나 검증에 실패하거나 사용자가 설치에 동의하면 캐시에서 지운다. 설치를 시작하지 못한 경우에는 같은 실행 세션의 임시 파일로 다시 시도한다. 목록을 받지 못한 경우에는 보관하며 캐시가 잠겨 있거나 쓰기 불가능하면 일반 다운로드로 진행한다.
- 일반 디버그 빌드는 수동 확인도 네트워크에 연결하지 않는다. `test-updates`를 명시한 시험 빌드만 `AMM_UPDATE_MANIFEST_URL=http://127.0.0.1:<포트>/gpui.json` 및 임시 공개 키 `AMM_UPDATE_PUBKEY`를 읽는다. 두 값이 없으면 동작하지 않는다. 일반 배포 빌드는 환경 변수 대신 컴파일된 URL과 공개 키만 사용한다.

## 릴리스 순서와 복구

1. 기존 태그 `vX.Y.Z`와 워크스페이스 앱 버전을 대조한다. Linux는 GPUI 0.2.2와 호환되는 `libc` 0.2.189 잠금을 유지한다. 각 러너에서 호스트 아키텍처와 [릴리스 테스트](../../packaging/prepare-update-release.test.mjs)를 확인한다.
2. Mac 2종, Windows, Linux 네 빌드가 모두 성공해야 서명한다. Mac의 DMG·tar 네 개, Windows NSIS 한 개, Linux 세 개를 모은다. 입력이 여덟 개가 아니거나 형식, 아키텍처, 서명 검증이 실패하면 중단한다. 두 목록 및 별도 서명까지 총 열두 개를 릴리스 노트와 함께 워크플로 산출물에 보관한다.
3. 태그 push에는 저장소 쓰기 권한이 없다. 수동으로 기존 태그를 선택하고 초안을 요청한 작업에만 쓰기 권한을 준다. 생성 명령에 `--verify-tag --draft`를 고정하고 `isDraft`를 확인한다. [검사기](../../packaging/verify-update-release.mjs)는 초안의 `untagged-*` 경로를 태그로 치환하고 양쪽 URL·서명·버전, GPUI 자산의 크기 및 제공된 다이제스트를 대조한다. 공개 명령은 없다.
4. 오류가 발견되면 초안 상태로 유지한다. 이미 배포된 버전의 문제는 정상 호환 버전을 최신으로 되돌려 추가 노출을 막은 뒤 두 채널에 더 높은 버전의 수정본을 준비한다. 이미 설치한 사용자는 자동 다운그레이드되지 않는다. 설치를 미룬 사용자는 앱 종료 후 재확인이 필요하다. 같은 버전의 서명 파일은 바꾸지 않는다.

### 로컬 확인 범위

2026-12-14 Apple Silicon에서 임시 키와 루프백 HTTP만 사용했다. 대상은 `~/amm-gpui/e2e/updates/` 아래의 복사본과 `update-fixture` 예제다. GPUI 0.3.2는 DMG를 받아 승인 뒤 0.4.0으로 재시작했다. Tauri 0.3.2(`a700abd`)는 실제 시작 대화상자에서 승인한 뒤 tar로 같은 GPUI 0.4.0을 실행했다. 두 결과의 실행 파일 해시가 후보와 일치했고 번들 서명 검사와 엔진 프로토콜 검사도 통과했다. 0.4.0 서명 파일을 0.4.1로 알린 목록은 거부됐다. 별도 `~/amm-gpui/e2e/gpui-page-catalog/`에서는 실제 GPUI 앱을 시험 채널로 빌드해 0.3.2 → 0.4.0 교체를 확인했다. 미루기, ZIP 잠금, 설정에서 승인과 재실행을 거쳐 설치본의 SHA-256과 코드 서명을 확인했다. Intel Mac, Windows, Linux에서는 실제 교체 검증이 남아 있다.

2026-12-14 두 번째 검증에서 실제 앱 0.3.2를 `--features test-updates`로 빌드하고 실제 업데이트 요청 없이 실행했다. Apple Silicon에서는 검증된 DMG 복사본, Windows 11에서는 기존 0.3.0 설치 위치를 인수한 NSIS, Ubuntu 24.04에서는 사용자별 임시 루트에 설치한 deb·rpm 및 FUSE의 AppImage를 확인했다. Windows의 이전 설치는 확인 후 복구했다. Ubuntu의 시스템 패키지는 변경하지 않았다. `AMM_PACKAGE_DIAGNOSTICS=1`은 이 시험 빌드에서만 프로세스·버전·실행 파일·패키지·업데이트 상태를 표준 오류로 남긴다. 기기별 설치, 관리자 인증, 설정 이전, X11·Wayland, Proton·Flatpak 및 전체 업데이트 검증은 다음 단계에서 수행한다.
