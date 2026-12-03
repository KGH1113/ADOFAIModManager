# 앱 업데이트

## 사용자 동작

- 배포 앱은 시작할 때 새 버전을 확인하고 다운로드·서명 검증까지 마친 뒤, 설치하기 전에 **새 버전이 나왔어요** 창으로 묻는다. **업데이트하고 재시작**을 누르면 설치 후 재시작하고, **나중에 업데이트**를 누르거나 창을 닫으면 받은 파일을 유지한 채 앱을 연다. deb/rpm 설치본은 이 창에서 관리자 암호를 물어볼 수 있다고 알린다.
- 시작 확인은 최대 10초, 다운로드는 최대 5분으로 제한한다. 실패하면 기존 앱으로 계속 진행한다.
- 확인·다운로드 중 **나중에 업데이트**를 누르면 바로 앱을 사용할 수 있다. 다운로드는 계속되지만 자동 설치는 취소된다.
- 실행 중에는 30분마다 확인한다. 창으로 돌아오거나 네트워크가 복구됐을 때도 마지막 확인에서 30분이 지났으면 확인한다.
- 실행 중 받은 업데이트는 **업데이트하고 재시작** 버튼을 누를 때 적용한다. 모드 작업·다운로드·가져오기 확인이 진행 중이면 버튼이 비활성화된다.
- 설정에서 현재 실행 버전, 업데이트 상태와 변경 사항을 확인하고 재시도할 수 있다.
- 설정의 **자동 업데이트**(기본값 켬)를 끄면 시작할 때와 실행 중에 확인하지 않는다. 설정의 업데이트 확인 버튼으로만 확인·다운로드하며, 다시 켜면 마지막 확인에서 30분이 지났을 때 바로 확인한다. 이 값은 다른 설정과 함께 `localStorage`에 저장되고, 값이 없던 기존 설치본은 켠 상태로 시작한다.
- 개발 빌드에서는 실제 업데이트를 확인하지 않는다. 브라우저 미리보기는 모의 API를 사용한다.

## 서명 키와 최초 배포

무료 Tauri 서명 키를 사용한다. 현재 설정의 공개 키와 짝을 이루는 비밀 키는 이 작업 환경의 `.local/updater.key`에 생성했다. `.local/`은 Git에서 제외되며, 비밀 키는 파일 권한 600으로 보관한다. 키 내용은 앱이나 저장소에 포함하지 않는다.

**첫 배포 전에 비밀 키를 안전한 별도 위치에 백업한다.** 키를 잃으면 기존 설치본이 신뢰하는 업데이트를 만들 수 없다. 이 키에는 암호를 설정하지 않았으므로 파일 자체를 비밀로 유지한다.

GitHub 저장소의 Actions secrets에 다음 값을 등록한다.

| Secret | 값 |
| --- | --- |
| `TAURI_SIGNING_PRIVATE_KEY` | `.local/updater.key` 파일의 전체 내용. 파일 경로가 아님 |
| `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | 현재 키는 암호가 없으므로 생략 가능 |

`TAURI_SIGNING_PRIVATE_KEY`는 저장소 Secret에 등록됐으며 실제 GitHub Actions에서 세 운영체제의 서명된 파일 생성에 사용했다. 기존 배포 앱에는 업데이터가 없으므로 업데이터가 포함된 버전을 한 번 직접 설치해야 한다.

업데이트용 키는 운영체제의 코드 서명 인증서와 별개다. macOS는 ad-hoc 서명을 사용하며, macOS 실행 허용이나 Windows SmartScreen 경고가 남을 수 있다.

## 릴리스 절차

1. `package.json`, `frontend/package.json`, `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml`의 버전을 동일하게 올린다. 필요한 잠금 파일도 갱신한다.
2. 커밋을 준비하고 같은 버전의 `vX.Y.Z` 태그를 push한다. 기존 태그는 Release 워크플로에서 수동으로 실행할 수도 있다.
3. Release 워크플로가 검사 후 macOS ARM64·Intel x64, Windows x64, Linux x64(deb·rpm, 0.2.6까지는 AppImage 포함)용 파일을 빌드한다. Linux 번들 목록은 `prepare-update-release.mjs --linux-bundles`가 정한다. `tauri.release.conf.json`을 적용하는 릴리스 빌드에서만 업데이트 아티팩트 서명이 필요하다.
4. 모든 빌드가 성공하면 각 서명을 `latest.json`에 넣어 **초안 릴리스**를 만든다. 업데이트는 manifest의 서명만 사용하므로 `.sig` 파일은 업로드하지 않는다. 불완전한 플랫폼 구성은 거부한다. 생성된 릴리스 노트는 앱의 변경 사항에도 포함된다.
5. 각 OS에서 이전 버전 → 후보 버전으로 설치·재시작을 검증한 뒤 초안을 정식 최신 릴리스로 공개한다. 사전 릴리스로 게시하면 정식 업데이트 채널에는 노출되지 않는다.

`ci.yml`은 프런트엔드 타입·스타일·테스트·빌드를 한 번 실행하고, Windows/macOS/Linux에서 엔진 검사, 배포 엔진 프로토콜 검사, Rust 포맷·테스트를 실행한다. 설치 파일 패키징과 서명은 `release.yml`에서만 실행한다. CI에서는 무거운 UI 테스트가 공유 러너에서 경합하지 않도록 worker 수를 제한한다.

릴리스 파일명은 업로드 전에 공백 등을 점으로 정규화한다. GitHub가 파일명을 변경해 manifest의 다운로드 URL이 깨지지 않도록, 업로드 후 실제 파일명·크기·manifest 서명의 버전·다운로드 URL을 대조한다. 초안의 `untagged-*` URL은 공개 시 실제 버전 태그로 바뀌는 점도 검증에 반영한다.

앱은 `https://github.com/KGH1113/ADOFAIModManager/releases/latest/download/latest.json`을 확인한다. 저장소를 이전하면 이 주소와 릴리스 생성 설정을 함께 검토해야 한다.

같은 태그의 릴리스가 이미 있으면 워크플로는 기존 배포를 덮어쓰지 않고 실패한다. 새 버전 태그를 사용한다. 아직 `latest.json`이 없는 경우 설정에서는 업데이트 확인 오류가 표시되지만 앱 시작은 계속 진행한다.

## 지원 범위와 검증

- Windows는 NSIS 설치 프로그램, macOS는 `.app.tar.gz`로 업데이트한다. Linux는 설치한 형식 그대로 `.deb`, `.rpm`, AppImage로 업데이트한다. 업데이터는 `linux-x86_64-deb`·`linux-x86_64-rpm`을 먼저 찾고 없으면 `linux-x86_64`를 쓴다.
- AppImage 업데이터는 받은 파일을 형식 확인 없이 실행 중인 AppImage 위에 덮어쓴다. 그래서 AppImage 설치본을 deb/rpm으로 옮기는 자동 경로는 없고, `linux-x86_64`에 deb/rpm을 넣으면 AppImage 설치본이 망가진다.
- AppImage는 0.2.6(`LAST_APPIMAGE_VERSION`)까지만 배포한다. 0.2.6 manifest의 `linux-x86_64`는 AppImage를 가리키고, 그 뒤 manifest에는 `linux-x86_64` 키가 없다. 0.2.6 AppImage는 실행할 때마다 deb/rpm으로 다시 설치하라는 창을 띄우고, 설정에도 같은 안내를 표시한다. 권장 형식은 `/etc/os-release`의 `ID`·`ID_LIKE`로 고르며, 이미지 기반 시스템(`/run/ostree-booted`)에는 권장하지 않는다. 버전을 바꾸려면 스크립트와 `appimage-migration.tsx`의 상수를 함께 고친다.
- deb/rpm 업데이트는 `pkexec dpkg -i` 또는 `pkexec rpm -U`로 설치하므로 관리자 암호 창이 뜬다. pkexec가 실패하면 zenity·kdialog로 암호를 받아 `sudo`를 쓴다. 확인과 다운로드에는 권한이 필요 없고, 설치는 항상 사용자가 승인한 뒤에만 시작하므로 암호 창이 예고 없이 뜨지 않는다.
- deb/rpm은 배포판의 WebKitGTK를 사용한다. AppImage는 빌드 환경(Ubuntu 22.04)의 WebKitGTK를 포함하므로 시스템 라이브러리와 어긋날 수 있다. 시스템 `libwayland-client`를 쓰도록 포함본을 지우고, 실행 시 fontconfig에서 컬러 폰트를 숨겨 COLRv1 컬러 이모지에서 웹 프로세스가 중단되지 않게 한다.
- macOS는 Apple Silicon(`darwin-aarch64`, macOS 14+)과 Intel(`darwin-x86_64`, macOS 12+)을 별도 빌드로 배포한다. Intel 빌드는 `macos-15-intel` 러너에서 `src-tauri/tauri.intel-mac.conf.json`을 덧씌워 만든다. 두 빌드의 `.app.tar.gz` 이름이 같으므로 릴리스 파일명에 `_aarch64`·`_x64`를 붙여 구분하고, manifest 생성기는 CI 아티팩트 폴더(`update-<target>/`)로 각 아키텍처의 파일을 고른다.
- 업데이트는 최소 macOS 버전을 확인하지 않으므로, 각 빌드의 `minimumSystemVersion`을 올리면 그보다 낮은 OS 사용자도 실행할 수 없는 업데이트를 받는다. 또 .NET은 자기 하한보다 낮은 버전 지정을 조용히 올려버리므로, `prepare-desktop.mjs`는 빌드된 엔진의 최소 macOS가 앱 설정보다 높으면 빌드를 실패시킨다. 이때는 .NET 버전을 되돌리거나, 실행할 수 없게 되는 사용자를 감안하고 설정의 최소 버전을 올린다.
- 업데이트 파일은 다운로드 후 서명과 서명된 버전까지 검증한다. 설치 직전에는 네이티브 엔진 잠금과 모드 다운로드 상태도 확인한다.
- 다운로드는 프로세스 메모리에 보관하므로 설치 전에 앱을 종료하면 다음 실행에서 다시 다운로드한다.
- 자동화 검사: `bun run check`, `bun run check:release`, `bun run check:desktop`, `bun run frontend:build`.
- 상태 전이 테스트는 시작 시 설치 확인 창, 확인 창 거절, 나중에 설치, 자동 업데이트 끔, 중복 확인, 주기 확인, 작업 잠금, 다운로드·검증 실패, 설치 실패 후 재시도를 다룬다. 화면 테스트는 Strict Mode에서 한 번 확인하는지, 확인 창의 승인·거절과 deb/rpm 암호 안내, 자동 업데이트 전환, 재시작 버튼 잠금을 검증한다.
- 실제 OS의 앱 교체·재시작은 공개 릴리스 전 플랫폼별 배포본으로 확인해야 한다. 단위 테스트는 이 과정을 대체하지 않는다.

공식 동작: [Tauri Updater](https://v2.tauri.app/plugin/updater/), [macOS 서명](https://v2.tauri.app/distribute/sign/macos/), [Windows 서명](https://v2.tauri.app/distribute/sign/windows/).

## 이번 구현의 검증 결과

- 프런트엔드 타입 검사와 테스트 126개 통과. 기존 `umm-shortcut.test.ts`의 non-null assertion 경고 1개는 남아 있다.
- 릴리스 manifest 테스트 4개, Rust 테스트 10개 통과. 외부 TUF API를 사용하는 기존 Rust 테스트 4개는 기본 설정대로 제외했다.
- 프런트엔드 프로덕션 빌드와 GitHub Actions `actionlint` 검사 통과.
- macOS ARM64 릴리스 앱, 약 93 MB의 업데이트 압축 파일과 `.sig` 생성 성공. 공개 키 일치, 비밀 키 파일 권한 600, 서명의 앱 버전 포함을 확인했다.
- [CI 실행 40105581743](https://github.com/KGH1113/ADOFAIModManager/actions/runs/40105581743): 프런트엔드와 Windows/macOS/Linux 네이티브 검사 모두 성공.
- [Release 실행 40105680371](https://github.com/KGH1113/ADOFAIModManager/actions/runs/40105680371): 세 OS 빌드·서명, v0.2.0 초안 생성, 업로드 URL 검증 성공.
- macOS 실앱 E2E: 별도 식별자의 `0.1.99` 테스트 앱이 임시 GitHub 사전 릴리스에서 실제 CI 산출물을 받았다. E2E 전용 프런트엔드 빌드 모드만 확인 주기를 5초로 줄이며 일반 배포본은 30분을 유지한다.
- 업데이트 서버가 없는 상태에서 정상 화면 진입, 잘못된 서명의 설치 거부, 실행 중 다운로드 및 `Version 0.2.0 is ready` 표시, 버튼을 통한 실제 파일 교체를 확인했다.
- 시작 시 자동 업데이트도 실제 파일을 `0.2.0`으로 교체하고 정식 앱 식별자의 프로세스를 실행했다. 재시작 후 화면 검증은 아래 최종 산출물 테스트에서 완료했다.
- 초기 테스트 대상 실행 파일 SHA-256: `977c0c635dfdf898c1ca8b2d0b6f1b27d8ff8a726b9d1be8b6982498b27cd662`. 두 테스트 복사본 모두 설치 후 동일한 해시를 확인했다. 시작 전 구버전 해시는 `11f856507c6fd657b26a1753d74353e89500adad2f6b039a1b9205d4b6dbd8cf`였다.
- Windows/Linux는 실제 CI 빌드·테스트에 성공했지만, 해당 OS에서 설치된 앱을 교체하는 GUI E2E는 아직 수행하지 않았다.
- 최종 Release 산출물로 시작 자동 업데이트를 다시 검증했다. 테스트 앱의 PID가 `92742`에서 `93055`로 바뀌었고, 설치된 `0.2.0` 실행 파일의 SHA-256이 최종 CI 산출물의 `c9b3435779055812f4fe1552620d7024e3e8120c69d90ad3f1debb61899f5804`와 일치했다. `codesign --verify --deep --strict`도 통과했다.
- macOS 손쉬운 사용 권한 허용 후 AppleScript로 재시작된 PID `93055`의 실제 창과 설정 화면을 확인했다. 설정의 실행 버전은 `0.2.0`이었다.
- [v0.2.0 릴리스](https://github.com/KGH1113/ADOFAIModManager/releases/tag/v0.2.0)를 공개했다. 정식 최신 manifest는 `0.2.0`을 반환하고 세 플랫폼의 다운로드 URL은 모두 HTTP 200으로 응답했다. 실행 중인 앱에서 다시 확인한 결과도 `최신 버전을 사용 중이에요.`로 표시됐다.
- 임시 테스트 릴리스 `updater-e2e-20261024`와 해당 태그는 삭제했다.
