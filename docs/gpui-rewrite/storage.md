# v0.3.2 저장 데이터와 첫 실행 이관

기준은 `dev`의 `a700abd`다. 아래의 구버전 경로는 이 커밋 기준이며 프런트엔드 경로의 시작은 `frontend/src/`다. 삭제 후에도 `git show a700abd:frontend/src/state/preferences/preferences-store.ts`처럼 조회할 수 있다. 화면 번호는 [화면 목록](screens.md)과 같다.

## 새 앱이 가져올 데이터

`crates/amm-effects/src/storage/legacy`의 `read() -> Option<LegacyData>`가 현재 사용자의 앱 전용 저장소를 찾는다. 별도 입력, 웹뷰, GPUI가 필요 없다. 앱은 GPUI 초기화 전에 프로필 잠금을 잡은 상태에서 동기적으로 이관을 마치고 언어를 결정한다. 이 함수는 원본과 새 설정 모두에 쓰지 않는다.

1. 먼저 `amm-effects`의 `storage::settings_file`이 관리하는 새 `settings.json`을 확인한다. 파일이 없을 때만 이관한다. 손상되었거나 접근할 수 없는 기존 파일은 이관 대상으로 간주하지 않으며 기본값으로 시작한다. 첫 이관은 구버전 앱을 닫은 상태가 가장 안정적이다.
2. `Some(data)`이면 `preferences`와 `steam_account`를 독립적으로 적용한다. 한쪽의 JSON이 깨져도 다른 쪽은 살린다. [settings_file::load_or_import](../../crates/amm-effects/src/storage/settings_file.rs)가 새 형식으로 변환하고 같은 디렉터리의 임시 파일을 원자적으로 교체한다. 저장 실패 시에도 이관 결과를 현재 세션에 사용한다.
3. `None`은 미설치, 접근 불가, 손상, 두 키 모두 해독 불가를 포함한다. `preferences`만 없는 경우도 동일하게 기본값에서 시작한다. 이 경우 저장된 게임 경로가 없으므로 [기존 설치 확인](../../crates/amm-app/src/status.rs)에서 읽기 전용 `status`로 게임을 자동 감지한다. 이관 중에는 최대 3초만 기다리며 엔진 오류, 시간 초과, 유효하지 않은 응답은 모두 첫 방문으로 처리한다. 일반 화면의 상태 갱신은 독립적으로 진행한다. 유효한 UMM 설치가 확인되면 `welcome_seen = true`로 재방문 처리한다. 실제 완료 기록이 없으면 `completed`는 기본값으로 둔다. UMM도 없으면 첫 안내를 열 수 있도록 두 값 모두 거짓으로 둔다. 첫 안내 표시와 설정에서 다시 열기는 온보딩 화면에서 처리한다.
4. 경로는 선택 힌트로만 쓴다. 선택 경로가 유효하지 않으면 자동 감지나 폴더 선택으로 돌아간다. 저장된 계정은 **현재 게임 경로와 정확히 일치할 때만** 전달한다. 불일치하거나 다시 모호해지면 계정 선택을 다시 받는다. 이관 과정에서는 Steam 실행 옵션, 게임 파일, 모드, ElementNote에 쓰지 않는다.

| `LegacyData` 내부 | 새 `Settings`에 적용할 값 |
|---|---|
| `preferences: Option<Preferences>` | `completed`, `welcome_seen`, `game_path: Option<String>`, `auto_update`를 같은 이름으로 옮긴다. `language: Language`의 `as_str()`은 `system/ko/en/es/zh` 중 하나다. |
| `steam_account: Option<SteamAccount>` | `account = Some((path, id))` 순서다. ID는 문자열 그대로 유지한다. 이 값이 있어도 `game_path`를 채우지 않는다. 자동 감지한 게임에도 저장된 계정이 있을 수 있다. |

## 웹뷰의 두 키

### `adofai-mod-manager.preferences.v1`

`state/preferences/preferences-store.ts`의 `usePreferences`가 유일한 Zustand `persist` 저장소다. `createJSONStorage(() => localStorage)`가 `{"state":{…},"version":1}`을 한 문자열로 기록한다. `partialize` 대상은 아래 다섯 필드다. 버전이 명시되면 1만 읽는다. 버전 없는 구형 객체의 `state`도 읽는다.

| JSON 속성 | 초기값과 복원 규칙 | 기록 시점과 사용자 |
|---|---|---|
| `completed` | `false`, 정확히 `true`일 때 완료 | `pages/onboarding/onboarding-page.tsx`의 마지막 버튼 → `complete(installed)`. 첫 화면 표시 판단과 재실행 시 `welcomeSeen` 복원에 사용한다. |
| `welcomeSeen` | `false`, 저장값이나 `completed` 중 하나가 `true`이면 참 | `initialize`에서 이전 두 값이 모두 거짓이어야 안내를 열고 곧바로 `true`로 바꾼다. 도중에 창을 닫아도 다음 실행은 관리 화면이다. `replay`는 두 플래그를 지우지 않는다. |
| `gamePath` | `null`이면 자동 감지, 문자열만 복원 | `hooks/installation/use-installation.ts`의 선택 결과가 유효할 때 정규화된 `result.gamePath` 저장. 자동 감지 결과만으로는 쓰지 않는다. `installation-queries`, `use-umm-update`, `use-app-mods`가 상태 조회와 캐시 키에 사용한다. |
| `language` | `"system"`, 허용값은 `system`, `ko`, `en`, `es`, `zh` | `components/settings/{language-menu,settings-dialog}.tsx`에서 선택. `app/app-root.tsx`와 `i18n/i18n.ts`가 언어를 반영한다. 시스템 언어가 ko, zh, es로 시작하면 각각 해당 언어를 쓰고 나머지는 en이다. |
| `autoUpdate` | `true`, 명시적인 `false`만 끈다 | 설정 체크박스 → `components/updates/update-provider.tsx` 및 `state/updates/update-controller.ts`. 시작 및 주기적 확인과 자동 다운로드를 제어한다. 설치는 사용자 동의를 받는다. |

`page`는 시작할 때 `install`이며 마지막 단계의 `complete` 호출에서만 설치 여부에 따라 `mods` 또는 `install`로 바뀐다. `settingsOpen`, `welcomeOpen`, `hydrated`, `onboarding`의 단계·분기·복귀점은 저장하지 않는다. 초기 단계는 `welcome`, 복귀점은 `experience`다.

### `adofai-mod-manager.steam-account.v1`

`state/installation/umm-update-store.ts`의 `savedAccount`와 구독 함수가 직접 JSON 문자열 `{"id":"…","path":"…"}`을 읽고 쓴다. 바깥 `state`나 `version`은 없다. `id`는 계정 식별 문자열, `path`는 선택 당시의 게임 경로다. 기본은 둘 다 `null`이다. `hooks/installation/use-umm-update.ts`의 `pickAccount`가 선택을 저장한 뒤 그 계정으로 상태를 다시 조회한다. 둘 중 하나라도 비면 키를 제거한다. 저장 실패 시 세션 동안만 유지한다. 이관기는 두 필드가 모두 비어 있지 않은 문자열일 때만 채택한다.

`state/installation/installation-queries.ts`의 `loadInstallation`은 경로가 같으면 즉시 계정을 넘긴다. 자동 감지 시에는 먼저 계정 없이 조회하고, 감지한 경로가 저장 경로와 같으면서 선택 계정이 다를 때만 재조회한다. `use-installation`과 `use-umm-update`의 작업도 같은 경로 조건을 적용한다. 계정 이름, 아바타, 현재 실행 옵션은 보관하지 않는다.

`sessionStorage`, IndexedDB, 앱이 직접 쓰는 쿠키, 추가 `persist` 저장소는 없다. React Query 캐시, 검색·정렬·선택 버전, `key-layout-editor.tsx`의 `drafts`, 추천 설치 세션, 게임 실행 및 UMM 진행 상태, 모드 이동, 오류·알림, 이번 실행에서 미룬 항목은 메모리에만 있다. `components/updates/appimage-migration.tsx`의 닫기 상태도 매번 초기화한다.

## 운영체제별 위치와 인코딩

식별자는 `src-tauri/tauri.conf.json`의 `com.kgh.ADOFAIModManager`다. 별도 웹뷰 데이터 디렉터리나 HTTPS 전환 설정이 없다. `src-tauri/Cargo.lock` 기준 [Tauri 2.11.6의 웹뷰 생성](https://docs.rs/crate/tauri/2.11.6/source/src/manager/webview.rs)에서 Windows와 Linux는 `LocalData/<identifier>`를 지정한다. [Wry 0.55.1의 GTK 설정](https://docs.rs/crate/wry/0.55.1/source/src/webkitgtk/web_context.rs)은 이를 데이터와 캐시의 기준으로 전달한다. 개발 서버, 일반 브라우저 프로필과 다른 앱의 공유 저장소는 찾지 않는다.

| OS | 앱 전용 후보 경로 | 검증한 범위 |
|---|---|---|
| macOS WKWebView | `~/Library/WebKit/com.kgh.ADOFAIModManager/WebsiteData/Default/<상위 해시>/<사이트 해시>/LocalStorage/localstorage.sqlite3`. 이전 배치는 같은 `WebsiteData` 아래 `LocalStorage/tauri_localhost_0.localstorage` | 현재 Mac에서 첫 위치와 WAL을 확인했다. 구형 경로는 합성 DB로 검사했다. |
| Windows WebView2 | `%LOCALAPPDATA%\com.kgh.ADOFAIModManager\EBWebView\Default\Local Storage\leveldb` | [WebView2 프로필 구조와 Tauri 2의 기본 HTTP 원점](https://github.com/orgs/tauri-apps/discussions/11231)을 기준으로 합성 SST와 WAL을 검사했다. 실기기 프로필은 미확인이다. |
| Linux WebKitGTK | `$XDG_DATA_HOME/com.kgh.ADOFAIModManager/localstorage/tauri_localhost_0.localstorage`. 절대 경로의 XDG 설정이 없으면 `~/.local/share`를 사용한다. `storage/<상위 해시>/<사이트 해시>/LocalStorage/localstorage.sqlite3`도 시도한다. | [WebKitGTK의 localstorage 디렉터리](https://github.com/WebKit/WebKit/blob/main/Source/WebKit/UIProcess/API/glib/WebKitWebsiteDataManager.cpp)를 기준으로 두 배치를 합성했다. 배포판별 실제 파일 배치는 미확인이다. |

### WebKit SQLite

[WebKit의 SQLiteStorageArea](https://github.com/WebKit/WebKit/blob/main/Source/WebKit/NetworkProcess/storage/SQLiteStorageArea.cpp)가 사용하는 `ItemTable`의 `key`는 TEXT, `value`는 BLOB이다. 키는 평문이고 현대 macOS에서 관찰한 값은 UTF-16LE 코드 단위로 저장한 JSON이다. `src/webkit.rs`는 리틀 엔디언 BOM을 허용하고 TEXT 값은 UTF-8로 읽는다. 홀수 바이트나 잘못된 서로게이트는 버린다.

- `Default`와 `storage` 바로 아래의 두 해시 디렉터리만 순회한다. 인접한 `origin` 메타데이터가 있으면 Tauri 스킴과 localhost 문자열을 확인한다. 예전 `LocalStorage`와 `localstorage`의 고정 파일명도 확인한다. 서로 다른 DB에서 가져온 계정과 설정은 합치지 않는다.
- 원본에 SQLite 연결을 만들지 않는다. DB 본체와 존재하는 `-wal`을 임시 디렉터리로 복사한다. Unix 디렉터리 권한은 `0700`이다. `-shm`은 복사본에서 SQLite가 재구성한다. `rusqlite`의 `bundled` 빌드로 복사본만 `SQLITE_OPEN_READ_ONLY`, `query_only=ON`, `trusted_schema=OFF` 상태에서 읽는다. 두 키만 매개변수로 조회한 뒤 임시 디렉터리를 정리한다.

### WebView2 LevelDB

[Chromium의 Local Storage 스키마](https://chromium.googlesource.com/chromium/src/+/00549647c677fa9bab69f9d6edcf070c257cbcda/components/services/storage/dom_storage/local_storage_impl.cc)에 따라 사용자 레코드의 키는 `_` + 직렬화한 원점 + NUL + 인코딩된 JS 키다. 대상 원점은 `http://tauri.localhost`다. JS 키와 값은 각각 첫 바이트가 `0x00`이면 나머지가 UTF-16LE, `0x01`이면 Latin-1이다. UTF-8로 일괄 해석하면 비 ASCII 경로가 깨진다. `VERSION`, `META:`, 다른 원점은 제외한다.

`src/webview2.rs`는 `.log`, `.ldb`, `.sst`를 파일별 메모리 복사본으로 읽는다. DB를 열거나 `LOCK`을 잡지 않는다. 키별 최대 시퀀스 번호로 최신 레코드를 결정한다. 최신 항목이 삭제 표시나 잘못된 JSON이면 이전 값을 되살리지 않는다.

`leveldb-core`와 `rusty-leveldb`는 Snappy 처리를 위해 BSD-3-Clause의 `snap`을 요구한다. MIT 또는 Apache-2.0 의존성만 사용하도록 `src/leveldb.rs`에 앱에 필요한 읽기 기능을 순수 Rust로 구현했다. [WAL](https://github.com/google/leveldb/blob/main/doc/log_format.md)의 분할 레코드와 일괄 변경, [SST](https://github.com/google/leveldb/blob/main/doc/table_format.md)의 인덱스와 접두사 공유 키, 비압축·[Snappy](https://github.com/google/snappy/blob/main/format_description.txt) 블록을 처리한다. CRC32C를 검사하고, 블록당 해제 크기 32 MiB, 테이블별 해제 데이터 합계 64 MiB로 제한한다. 테스트는 바이트를 직접 생성한다.

두 방식 모두 파일 하나당 32 MiB를 상한으로 두며 일반 파일만 복사한다. 라이브 쓰기와 복사가 겹치면 일관된 시점이 보장되지 않는다. LevelDB는 MANIFEST를 재생하지 않아 정리 대기 중인 파일도 검사할 수 있다. 부분 기록이나 체크섬 오류를 발견하면 이관을 포기한다. 브라우저의 저장소 형식 변경, 접근 거부, 손상 시 이관 실패를 앱 시작 오류로 취급하지 않는다.

### 이 Mac에서 확인한 결과

원본은 파일 복사에만 사용했다. 임시 폴더에 DB 본체, WAL, SHM을 복사한 뒤 복사본을 읽기 전용으로 검사했다. `origin`도 복사본에서 확인했다. `ItemTable`에는 `adofai-mod-manager.preferences.v1` 한 건이 있었다. `version`은 정수, `state.completed`·`state.welcomeSeen`·`state.autoUpdate`는 불리언, `state.language`는 문자열, `state.gamePath`는 null이었다. `adofai-mod-manager.steam-account.v1`은 없었다. 별도의 일회성 호출에서도 `legacy::read()`가 설정을 해독하고 계정은 없음으로 반환했다. 원본 값과 DB는 저장소나 테스트에 넣지 않았다.

`crates/amm-effects/src/storage/legacy/tests.rs`는 테스트마다 생성한 데이터로만 동작한다. 완료 플래그와 누락 필드, 다국어 경로·서로게이트, 열린 SQLite의 아직 반영되지 않은 WAL, GTK의 두 경로, 다른 원점, LevelDB 테이블과 로그 순서·삭제, 손상·부재, 읽기 전후 원본 바이트를 검사한다.

## 웹뷰 밖에서 쓰는 데이터

아래 데이터는 각 소유자가 제자리에서 읽는다. GPUI 설정 파일로 복제할 대상은 위 두 키뿐이다.

### 프런트엔드와 Tauri

| 소스와 작업 | 위치, 내용, 기본 동작과 사용처 |
|---|---|
| `src-tauri/src/element_note.rs`의 `element_note_keys`, `save_element_note_keys` | Tauri `data_dir()/io.github.kgh1113.elementnote/`. macOS는 `~/Library/Application Support`, Windows는 `%APPDATA%`(Roaming), Linux는 XDG 데이터 홈이다. ElementNote의 `store.json`은 읽기 전용이다. `selectedViewerTabs.hand`와 `keys[hand-*]`를 읽고 조합 객체는 빈 슬롯으로 다룬다. 파일이 없으면 `tab=null, layouts={}`다. |
| `models/onboarding/element-note-keys.ts`, `sections/onboarding/element-step.tsx`, `components/onboarding/element-note-keys-step.tsx` | 같은 폴더의 `pending-keys.json.tmp`에 쓴 뒤 `pending-keys.json`으로 바꾼다. `{tab,keys,foot?}`가 저장된 탭과 해당 배열만 덮는다. 손은 4/8/10/12/16K, 발은 0/2/4/6/8K, 키 이름은 1~32개다. 첫 실행에만 `hand-10k` 기본 키와 `foot-0k`를 준비한다. 손만 저장하면 대기 중인 발 선택은 유지한다. ElementNote가 다음 시작 때 적용 후 삭제한다. |
| `src-tauri/src/downloads.rs`, `lib.rs` | OS 임시 폴더 `adofai-mod-*.zip`에 TUF 다운로드를 저장한다. 메모리의 토큰 → `TempPath`로 `inspectmod`와 `installmod`가 같은 파일을 참조한다. 실패한 시도, `discard_download`, 정상 종료 시 정리한다. 취소·진행·파일 열기 큐와 카탈로그 자체는 영구 저장하지 않는다. |
| `src-tauri/src/engine.rs` | 일반 요청은 프로세스 파이프다. Windows 권한 상승만 `temp_dir()/amm-elevated-<uuid>/{request,response}.json`을 사용한다. 게임 경로 등 요청과 엔진 결과를 주고받고 실행 후 폴더 정리를 시도한다. 비정상 종료 시 임시 파일이 남을 수 있다. |
| `src-tauri/src/appimage_fonts.rs` | Linux AppImage에서만 `$XDG_CACHE_HOME/com.kgh.ADOFAIModManager/fontconfig-no-color.conf`를 만들 수 있다. 기본 캐시 홈은 `~/.cache`다. 기존 사용자 지정 설정을 존중하고 프로세스의 `FONTCONFIG_FILE`로 색상 글꼴을 제외한다. deb/rpm은 건드리지 않는다. |
| `src-tauri/src/updates.rs`, `window_sizing.rs` | 업데이트 객체와 서명을 검증한 바이트는 `PendingUpdate` 메모리에만 있다. 사용자가 설치를 승인하면 플러그인이 앱을 교체하고 재시작한다. 업데이트 보류, 창 위치·크기·확대율을 저장하지 않는다. 모니터에서 매번 다시 계산한다. |
| `components/onboarding/alpha-guide.tsx`, `components/installation/{launch-dialogs,failure-guide}.tsx` | 복사 버튼은 시스템 클립보드에 알파 코드, 실행 옵션, 오류 보고서를 쓴다. 성공 표시만 세션 상태로 둔다. 오류 보고서에 경로와 환경이 들어갈 수 있으므로 이관 로그에 남기지 않는다. |

웹뷰가 관리하는 캐시, 쿠키 DB, 프로필 메타데이터는 플랫폼의 부수 파일이다. AMM이 여기에 별도 설정을 정의하지 않는다. 파일 연결과 설치 프로그램의 등록 정보도 사용자 설정 이관 대상에서 제외한다.

### 엔진에 위임하는 변경

`api/engine/engine-gateway.ts`와 `src-tauri/src/engine.rs`를 거쳐 `engine/NativeUmm.Cli/Protocol/EngineRequestHandler.cs`가 처리한다. 아래 경로의 시작은 `engine/NativeUmm.Infrastructure/`다. 이 목록은 소스에서 확인했으며 실제 게임과 Steam에 쓰기 작업을 실행하지 않았다.

| 소유자와 동작 | 저장 내용과 읽는 쪽 |
|---|---|
| `Storage/AppDataPaths.cs` | `ADOFAI_MOD_MANAGER_DATA`가 우선이다. 기본 루트는 macOS `~/Library/Application Support/ADOFAI Mod Manager`, Windows `%LOCALAPPDATA%\ADOFAIModManager\Data`, Linux `$XDG_DATA_HOME/ADOFAIModManager`다. `cache`, `removed-mods`, `removed-umm`을 요청 시 생성한다. 이 중 `removed-umm`은 경로 정의만 있다. |
| `Installation/{Installer,DoorstopFiles,PayloadResolver}.cs` | `install`은 게임의 `Managed/UnityModManager`에 DLL 및 `Config.xml`을 배치하고 `Mods`를 만든다. 게임 루트는 Windows/Proton의 `winhttp.dll`·`doorstop_config.ini` 또는 macOS/Linux의 `libdoorstop.dylib`·`libdoorstop.so` 중 해당 파일과 `run.sh`, 공통 `.doorstop_version`을 쓴다. `status`와 로더가 읽는다. 구 패치 제거·복원에는 진입 어셈블리, 기존 `.original_`, `.nativeumm_backup_*`가 관여한다. `remove`와 `restore`는 별개다. 대체 페이로드 경로에는 `cache/payload/UnityModManager.zip`, 압축 해제 파일, `payload.sha256.txt`가 있다. |
| `Installation/SteamLaunchOptions.cs` | `install` 및 `setlaunchoption`이 필요 시 Steam의 `userdata/<account>/config/localconfig.vdf`에서 앱 977950의 `LaunchOptions`를 변경한다. `.amm_tmp_<pid>`를 거쳐 교체한다. 기본값은 미설정이며 기존 사용자 옵션은 보존한다. Steam과 상태 조회가 읽는다. 계정 선택 키와 구별한다. |
| `Mods/ModManager.cs` | `installmod`는 `Mods/.adofai-import-<guid>`를 거쳐 `Mods/<id>`로 옮긴다. 교체 시 `Settings.json`, `Setting.json`, `Setting.xml`, `UpdateSettings.json` 및 각 `.amm-backup`을 보존한다. 이전 폴더는 `removed-mods/*_replaced`, `moveappmods`의 번들 중복은 `*_app`에 둔다. `removemod`는 해당 폴더를 영구 삭제한다. 구 엔진의 URL 설치 경로는 `cache/recommended`를 쓰지만 Tauri 화면은 임시 ZIP 토큰을 쓴다. |
| `Mods/ModManager.cs`, `Presets/UmmShortcutService.cs` | `setmodenabled`는 UMM `Params.xml`의 모드별 `Id/Enabled`를 갱신한다. 기본은 활성이다. `ummshortcut/saveummshortcut`은 `Param/Hotkey/{keyCode,modifiers}`를 읽고 쓴다. 기본 `F10`, `1`은 Ctrl+F10이다. 기존 파일은 `.adofai-mod-manager.bak`으로 백업한다. UMM과 상태 조회에서 읽는다. |
| `Presets/{OnboardingSetupService,JsonSettingsFile}.cs` | `onboardingsetup`은 새로 설치한 모드에만 추천값을 적용한다. JRP `Settings.json`의 Status/BPM/Combo/TimingScale/Attempt/KeyViewer, ResourceChanger, 표시 항목·시간 형식·rain·자동 키 제한을 설정하고 기존 키는 보존한다. `jrpkeys/savejrpkeys`는 `key4/8/10/12/16`의 Unity 정수 키 배열과 `KeyViewerStyle` 값 4/5/3/0/1을 대응시킨다. 새 추천 기본은 10키와 발 스타일 0이다. |
| 같은 `OnboardingSetupService` | Chatter `Setting.json`은 기존 XML을 가져올 수 있고 `inputInterval=35`, 활성 JRP 연동 시 `keyLimiterProfiles`와 `enableKeyLimiter`를 갱신한다. TUFHelper `Settings.json`은 `ShowTUFHelperOverlayer`와 `IngameElementsSettings`의 순위·레벨·점수를 켜고 JRP/Element가 켜져 있으면 중복 표시를 숨긴다. EnhancedCountdown `UpdateSettings.json`의 `ReceiveBetaUpdates`는 참이다. 각 모드가 읽으며 초기 원본은 `.amm-backup`으로 보존한다. |
| `Presets/ModPresetService.cs` | `preset/savepreset`은 AdofaiTweaks `DisableEffectsSettings.xml`의 흔들림·플래시·블룸, JipperKeyViewer `config/settings.json`이 지정한 `config/profiles/<profile>.json`의 rain·누름 애니메이션·KPS 불리언을 다룬다. 파일 부재 기본 배열은 `[true,true,false]`다. API는 있으나 v0.3.2 화면에서 호출하지 않는다. |
