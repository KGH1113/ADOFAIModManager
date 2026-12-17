# GPUI 화면 개발 가이드

설치 탭은 게임 탐지와 UMM 작업, 모드 탭은 ZIP 가져오기·모드 관리·업데이트, 로그 탭은 게임과 UMM 조회를 담당한다. 카탈로그는 모드 탭과 다운로드 및 ZIP 확인창을 공유한다. 설정과 시작 업데이트는 `updates`에서 관리하는 상태를 표시한다. 온보딩은 설치 카드와 엔진 작업을 공유하고 단계별 임시 상태를 소유한다. [기능 대응표](parity.md), [이전 화면 목록](screens.md)과 [도메인 모델](models.md)을 함께 참고한다.

## 실행과 확인

저장소 루트에서 `bun run dev`를 실행하면 다음 두 단계가 이어진다. .NET 10 Native AOT로 엔진을 만든 뒤 Rust 실행 파일과 같은 디렉터리에 엔진과 페이로드를 준비한다. 엔진이나 페이로드가 바뀌면 첫 명령을 다시 실행한다.

```sh
rtk bun run prepare:desktop
rtk cargo run --locked -p adofai-mod-manager
```

`packaging/prepare-desktop.mjs`는 기본적으로 `target/debug/UMMInstallerEngine`과 `target/debug/UMMPayload`를 준비한다. Windows 실행 파일에는 `.exe`가 붙는다. `CARGO_TARGET_DIR`을 설정했다면 두 명령에서 같은 값을 사용한다. 배포 빌드에서는 준비 스크립트와 Cargo 모두에 `--release`를 전달한다. macOS 번들은 `Contents/MacOS`의 실행 파일과 `Contents/Resources/UMMPayload`를 사용한다. `bun run build`는 릴리스 앱과 엔진을 나란히 만들고, `bun run package:macos --out output/mac-test`는 빈 폴더에 앱·DMG·기존 설치본용 tar를 생성한다.

실제 게임에는 상태 조회 등 읽기만 수행한다. 설치, 복원, 모드 변경은 테스트용 복사본이나 임시 폴더에서 검증한다. 실제 Steam 실행 옵션 변경, 종료, 게임 실행은 자동화하지 않는다. 디버그 빌드의 `AMM_CONFIG_DIR`은 AMM의 설정만 분리하므로 게임 폴더까지 격리하려면 테스트용 경로도 지정해야 한다.

### macOS 스크린샷

잠긴 Mac에서 미리보기를 저장할 때는 [오프스크린 캡처](capture.md)를 사용한다. 창 크기는 논리 픽셀 단위다. 아래는 별도 프로필을 사용하는 디버그 빌드 예시다. 첫 번째 촬영 후 해당 창을 닫고 `size=900x560`으로 바꿔 다시 실행한다. 영어는 `lang=en`으로 설정한다.

```sh
rtk cargo build -p adofai-mod-manager
rtk mkdir -p output/gpui-screens
lang=ko
size=1120x780
profile=$(rtk mktemp -d "$PWD/output/amm-profile.XXXXXX")
rtk printf '{"language":"%s","welcomeSeen":true,"completed":true,"autoUpdate":false}\n' "$lang" > "$profile/settings.json"
AMM_CONFIG_DIR="$profile" AMM_SIZE="$size" AMM_PREVIEW=launch target/debug/adofai-mod-manager &
pid=$!
```

설치 상태가 표시된 뒤 창이 맨 앞에 있고 다른 창에 가려지지 않은 상태에서 캡처한다. Retina에서도 `--screenshot-scale 1`로 논리 크기 그대로 저장한다. Orca 응답의 `result.screenshot.path`가 원본 PNG 경로다.

```sh
rtk orca computer get-app-state --app "pid:$pid" --screenshot-format png --screenshot-scale 1 --json > "$profile/capture.json"
png=$(rtk python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["result"]["screenshot"]["path"])' "$profile/capture.json")
rtk cp "$png" "output/gpui-screens/$lang-$size-install.png"
rtk sips -g pixelWidth -g pixelHeight "output/gpui-screens/$lang-$size-install.png"
```

위의 `AMM_PREVIEW=launch`는 Steam 실행 옵션이 없는 상태를 재현한다. 이 모드에서 상태 조회는 고정 응답을 사용하고 실행 요청과 `operate`를 차단한다. 경고 제목을 눌러 팝오버를 확인할 수 있다. 설치 장면은 `AMM_PREVIEW=installation:26-accounts`, 모드와 로그는 `AMM_PREVIEW=40-import`, `AMM_PREVIEW=43-offer`, `AMM_PREVIEW=60-umm`처럼 지정한다. 카탈로그 목록·설정·업데이트에는 각각 `50-list`·`61-settings`·`62-ready`를 쓴다. 온보딩은 `AMM_PREVIEW=launch AMM_ONBOARDING=12-jrp-16k`처럼 두 값을 지정한다. `AMM_TRACE_WINDOW=1`은 뷰포트, 작업 영역, 배율을 표준 오류에 출력한다. 같은 프로필로 다시 실행하면 기존 창에 파일을 전달하고 두 번째 프로세스는 종료된다.

## 모듈과 상태

- `crates/amm-effects`는 프로토콜 1 엔진 호출, 다운로드, Element Note, 설정 파일, 기존 설정 가져오기, 링크 정책과 앱 업데이트 설치를 담당한다. GPUI와 `gpui-updater`는 `updater/` 모듈에서만 쓴다.
- `crates/amm-app/src/lib.rs`의 `run`이 단일 인스턴스 잠금 → Tokio 준비 → 설정 읽기 또는 이관 → 언어 결정 → GPUI 초기화 → 창 생성 순으로 실행한다. `updates::State::new`가 이때 결정한 언어를 시작 업데이트 검사와 대화상자에 전달한다.
- `amm-domain`은 [도메인 모델과 요청 순서](models.md)와 설정 값, 번역, 창 크기 계산을 담당한다. `amm-effects`의 `storage/legacy`는 [기존 설정 읽기](storage.md), `updater`는 [업데이트 정책과 설치](distribution.md)를 담당한다. `crates/amm-dev`는 화면 캡처 도구를 담는다. 모든 크레이트가 루트 워크스페이스와 잠금 파일을 사용한다.
- `shell.rs`의 `Entity<Shell>`이 최상위 상태를 소유한다. `status.rs`는 게임 상태와 주기적 확인을, `sidebar.rs`는 탐색과 게임 실행 상태를 담당한다.
- 화면별 코드는 `crates/amm-app/src/pages/<page>/mod.rs`에 둔다. 복잡한 대화상자나 동작은 같은 디렉터리의 하위 모듈로 나눈다. 각 화면에는 `#[derive(Default)] pub struct State`가 있고 `s.installation`, `s.mods`, `s.catalog`, `s.logs`, `s.settings`, `s.onboarding`으로 접근한다. 화면을 전환해도 상태는 유지된다.
- 화면 진입점은 `pub fn render(s: &mut Shell, window: &mut Window, cx: &mut Context<Shell>) -> AnyElement`다. 이벤트 처리기는 `cx.listener(|s, _, window, cx| { … })`로 만들고 상태를 바꾼 뒤 `cx.notify()`를 호출한다. 앱 컨텍스트만 받는 콜백에서는 `cx.weak_entity()`를 캡처하고 `weak.update`를 사용한다. `pages/settings/mod.rs`에 예제가 있다.
- `s.navigate(Page::Mods, cx)`처럼 전환한다. ⌘ 또는 Ctrl과 1~4는 설치, 모드 찾기, 모드, 로그 순이다. `s.settings_open`은 설정 대화상자, `s.onboarding_open`은 셸 전체를 대체하는 시작 화면이다. ⌘ 또는 Ctrl과 쉼표로 설정을 열고 Esc로 설정 또는 실행 팝오버와 확인창을 닫는다. 새 모달은 공통 `s.modal_open()`과 최상위 키 처리에 연결한다. 이 잠금은 이동 단축키와 ZIP 대기열 처리를 막는다. 작업 중복을 막는 `s.locked()`는 별도로 확인한다.
- 렌더링 직전 `s.installation_tick(window, cx)`가 완료 타이머와 게임 상태를 갱신한다. ZIP 처리는 `views::mods::gate::sync`가 셸의 잠금과 모달 변화를 `Action::Mods(Gate)`로 알려 주는 것을 기다리며, 업데이트가 화면을 차단하는 동안에는 보류된다. `updates::sync_busy`는 작업·다운로드·가져오기 잠금을 업데이트 엔티티와 공유한다. 모드 확인창이 열려 있으면 루트의 `views::mods::overlay`를 표시하고 Esc는 `views::mods::escape`로 먼저 보낸다. 모드 확인창이 없을 때 설정과 설치 확인창 순으로 처리한다.
- 새 엔진 상태 전체를 받으면 `s.installation_status(data)`로 설치 모델과 원본을 함께 갱신한다. 모드 응답은 Steam 정보가 없으므로 `flow::after`가 `game::State::set_mod_list`로 모드 관련 필드만 바꾸고 `revision`을 올려 `s.sync_installation()`이 불리게 한다. 카탈로그는 선택한 버전으로 `views::mods::from_catalog(s, &item, cx)`(= `Action::Mods(Download)`)를 호출하고 목록 조회 결과는 `s.app.mods.set_catalog(items)`로 공유한다.

### 온보딩과 모달 순서

- 단계 전환과 안내의 모든 판단은 `amm-domain/src/onboarding/`(`state.rs`, `update.rs`)에 있고, 화면은 `amm-app/src/views/onboarding/`이다. 설정의 안내 다시 보기는 `Settings(Replay)`를 `flow.rs`가 `Onboarding(Replay)`로 바꾸어 처음부터 다시 연다. 설치 수동 진행 콜백은 `views::onboarding::sync`가 단계에 맞게 맞추고, 동작 줄이기 설정은 창이 다시 활성화될 때와 환영 화면에서 다시 읽으며 기존 완료 기록을 유지한다.
- `amm_domain::onboarding`이 단계와 추천 경로를 정한다. `batch.rs`에서 추천 설치와 실패 후 재시도, `keys.rs`에서 단축키와 물리 키 입력, `media.rs`와 `motion.rs`에서 미리보기 수명과 애니메이션을 관리한다.
- 업데이트 차단 창과 AppImage 안내가 키 입력을 먼저 처리한다. 모달이 없을 때만 온보딩으로 키를 전달한다. 모드 확인창이 열려 있으면 Esc를 해당 창에 보낸다. 표시 순서와 키 입력 순서를 함께 수정한다.

### 설정과 번역

최초 실행에서는 `Settings::load_or_import`가 기존 설정을 먼저 확인하고 파일이 없으면 웹뷰 설정과 계정을 복원한다. 웹뷰 설정도 없으면 읽기 전용 상태를 확인해 유효한 UMM 설치가 있는 경우에만 `welcome_seen`을 설정한다. 화면에서 첫 안내를 열지 여부는 `!s.prefs.welcome_seen && !s.prefs.completed`로 판단한다. 첫 안내를 표시할 때 `welcome_seen`을 저장하고 마지막 단계에서만 `completed`를 기록한다. `AMM_CONFIG_DIR`을 사용하는 미리보기에서는 설정 파일을 미리 준비해야 실제 웹뷰 설정을 가져오지 않는다.

기본 파일은 `dirs::config_dir()/com.kgh.ADOFAIModManager/settings.json`이다. `amm_domain::settings::Settings`는 `language`, `welcomeSeen`, `completed`, `gamePath`, `autoUpdate`, `account`를 JSON으로 저장한다. 자동 업데이트 기본값은 켬이다. 언어 기본값은 `system`이고 지원하지 않는 OS 언어는 영어로 표시한다. Steam 계정은 게임 경로와 ID의 쌍으로 저장한다. `account_for`는 해당 경로가 일치할 때만 ID를 반환한다.

`s.prefs`를 바꾼 뒤 `s.save_preferences(cx)`를 호출한다. 이 함수가 언어 사전을 다시 구성하고 같은 디렉터리의 임시 파일을 원자적으로 교체한다. UI 문자열은 렌더링 시점에 조회한다. 상태에 저장할 때는 번역 키와 원본 값을 보관한다.

```rust
let title = s.t("manager.install.title");
let count = s.locale.format("mods.count", &[("count", &n.to_string())]);
let ready = s.locale.format("updates.ready", &[("version", version)]);
```

`crates/amm-domain/locales/{en,es,ko,zh}/{common,element-tour}.json`은 기존 파일 그대로다. 점이 포함된 키도 전체 문자열로 조회한다. 영어 사전에 선택 언어를 덮어쓰고 없는 키는 키 자체를 반환한다. `locale.has(key)`로 존재 여부, `locale.language()`로 실제 언어를 확인한다. `count`가 1인 영어와 스페인어는 `_one`, 나머지는 `_other`를 먼저 조회하며 해당 키가 없으면 기본 키를 쓴다. 보간은 `{{name}}` 형식이다.

## 엔진과 비동기 작업

`s.status`는 현재 엔진의 JSON 응답 전체다. 게임 정보는 `s.status["status"]`, Steam 정보는 `s.status["launch"]`에서 읽는다. `s.game_path()`, `s.installed()`를 먼저 사용한다. 새 동작의 응답은 `amm_domain::engine::parse_for(action, value, at_ms)`로 검증한다. `s.choose_game(cx)`는 선택한 경로의 탐지 결과가 유효할 때만 설정을 저장한다. `s.refresh(cx)`로 상태를 다시 읽으면 해당 경로에 저장한 계정도 반영한다.

GPUI 이벤트 루프에서 파일 또는 네트워크 처리를 기다리지 않는다. `s.read_async`는 공유 Tokio 런타임에서 작업하고 완료 시 GPUI 스레드로 결과를 돌려준 뒤 화면 갱신을 요청한다. [로그 화면](../../crates/amm-app/src/pages/logs/mod.rs)의 `load`는 게임 경로와 로그 종류에 따른 조회 요청과 재시도 횟수를 결정한다. 다음은 재시도 처리를 생략한 예제다.

```rust
let backend = s.backend.clone();
s.logs.task = Some(s.read_async(
    cx,
    async move { read(&backend, query).await },
    |s, result, _| {
        s.logs.task = None;
        s.logs.copied = None;
        s.logs.result = Some(result);
    },
));
```

- 렌더링마다 작업을 생성하지 않는다. 최초 진입, 새로고침, 입력 변경 시 시작한다. 읽기 작업을 교체하거나 `take()` 후 버리면 `AbortOnDropHandle`이 Tokio 작업도 중단한다. 페이지 상태는 탐색 시에도 남으므로 취소가 필요하면 명시적으로 해제한다. 결과에 의존하지 않는 백그라운드 작업에만 `detach()`를 사용한다.
- 쓰기는 `s.operate(label, cx, future, done)`으로 시작한다. `s.busy`, `s.pending_import` 또는 미리보기 상태면 `false`를 반환한다. 작업을 시작하면 탐색 중에도 계속되고 종료 시 잠금을 해제한 후 콜백을 호출한다. 가져오기 승인 시에는 확인 대기 상태를 해제하고 같은 이벤트 안에서 쓰기 잠금을 얻는다. 변경 후 `s.refresh(cx)`를 호출한다.
- `s.backend`는 `Arc<amm_effects::Runtime>`이다. 엔진 요청은 직렬화되며 다운로드와 엔진 작업은 업데이트 설치와 동시에 실행할 수 없다. 업데이트 설치 직전 `s.locked()`를 검사하고 `s.backend.try_update()`의 가드를 설치가 끝날 때까지 유지한다. `engine_request_elevated`는 Windows에서 UMM 설치에만 사용한다.
- `amm_effects::download_mod`는 요청 ID와 URL을 받아 임시 ZIP의 토큰을 반환한다. 중단은 `cancel_download`에 요청 ID를, 정리는 `discard_download`에 토큰을 넘긴다. `EngineRequest.download_token`으로 검사하고 확인 후 설치한다. 취소, 실패, 완료 경로에서 토큰을 정리한다. `payloadDir`은 엔진 브리지가 결정한다.
- `amm_effects::engine::running`은 별도 경량 조회다. 감지된 게임이 있으면 활성 창 또는 실행 대기 중 2초마다 확인하며 포커스가 돌아올 때도 확인한다. 게임 종료 후에는 잠겨 있지 않을 때 상태를 갱신한다.

### 실패 안내

전송 실패는 `Err("engine_timeout: …")`처럼 첫 `:` 앞의 코드로 분기한다. 전송이 성공해도 `ok: false`일 수 있으므로 `errorCode`, `errorPath`, `errorDetail`, `rolledBack`을 보존한다. 상태 조회에서 `detected: false`는 게임을 선택할 수 있는 정상 상태다. 예시는 `amm-domain/src/game/update.rs`와 `amm-effects/src/engine/mods.rs`의 응답 분기를 참고한다.

| 코드 | 안내 키 |
| --- | --- |
| `invalid_game` | `error.invalid_game` |
| `engine_missing`, `engine_start_failed` | `umm.failure.app_files_missing.reason` |
| `engine_timeout` | `umm.failure.engine_timeout.reason` |
| `game_running` | `error.game_running` |
| 분류되지 않은 실패 | `operation.failed`와 `operation.retry` |

공통 알림은 `s.notify_user(title_key, message_key, cx)`로 표시한다. 알림 하나를 6초간 유지하며 새 알림은 기존 알림을 교체한다. 복구 동작이 있는 안내는 해당 화면의 설명 줄 또는 대화상자에서 처리한다. 공통 알림이 없는 동안 하단 행은 `views::game::status_bar`를 먼저 사용하고 비어 있을 때만 `views::mods::workspace_status`를 표시한다.

## 공통 UI

`use crate::ui::{theme::*, *};`와 `use gpui::{prelude::*, *};`를 가져온다. 크기는 `u(16.)`처럼 표기한다. `u`는 16 기준 rem으로 변환하고 창의 작업 영역이 작으면 루트에서 배율을 조정한다. 화면 높이 700 이하에서는 `s.compact`가 켜진다. 위아래 여백을 함께 줄이고 행 간격은 유지하며 내용이 넘치면 스크롤한다. 카탈로그는 900 너비에서도 한 줄에 세 장을 유지한다.

| 용도 | 토큰 또는 함수 |
| --- | --- |
| 배경 | `BACKGROUND` #121212, `SIDEBAR` #171717, `CARD` #1c1c1c, `POPOVER` #202020 |
| 글자와 강조 | `FOREGROUND` #fafafa, `MUTED` #a1a1a1, `PRIMARY` #7ccf00, `PRIMARY_TEXT` #192e03 |
| 상태 | `SUCCESS`, `WARNING`, `DESTRUCTIVE`, `RING` |
| 테두리 | `rgba(BORDER)` 흰색 10%, `rgba(INPUT)` 흰색 15% |
| 크기 | `SIDEBAR_WIDTH` 208, `CONTROL_RADIUS` 10, `CARD_RADIUS` 18 |
| 배치 | `row`, `column`, `card`, `scroll_area`, `page_header`, `page_body` |
| 글자와 그림 | `heading`, `muted`, `icon(name, size, color)`, `sliding_text(id, text, window, cx)` |
| 버튼 | `button`, `icon_button`, `Variant::{Primary, Secondary, Ghost, Danger}`, `ButtonSize::{Normal, Small, Icon}` |
| 레이어와 선택 | `dialog`, `popover`, `tooltip`, `toast`, `select` |

같은 화면 안에서 컨트롤과 스크롤 영역의 ID는 안정적이고 고유해야 한다. 긴 경로는 한 줄에 말줄임표로 끝내고 호버 시 끝까지 이동하도록 `sliding_text`를 사용한다. 알림은 상태, 부제, 설명 자리에 넣어 제목과 카드가 움직이지 않게 한다. 보이지 않는 경고용 빈 줄을 두지 않는다. macOS 상단 28은 창 이동 영역이다.

## 파일과 외부 동작

`platform::choose_game`은 macOS에서 `.app`, 다른 OS에서 폴더를 선택한다. `s.pick_archive(cx)`, GPUI `ExternalPaths` 드롭, CLI 인자, macOS 파일 열기는 모두 `platform::archives`를 거친다. 실제 파일이며 대소문자와 관계없이 확장자가 ZIP인 경로만 `s.enqueue`에서 중복을 제거하고 `s.imports`에 넣어 모드 화면으로 전환한다. 최초 인스턴스는 프로필별 `app.lock`을 잡고 두 번째 프로세스는 `open-files`에 JSON을 원자적으로 기록한다. 폴링 간격은 400ms다. 파일이 없는 재실행은 기존 창을 활성화한다. 패키지의 파일 연결 등록은 배포 단계에서 별도로 확인한다.

외부 페이지는 `platform::open_external(cx, url)`로 HTTPS URL을 검증한다. 시스템 링크는 `platform::open_system(cx, target, s.game_path())`를 사용한다. `amm_effects::os::links::system_link`의 허용 목록과 Linux Flatpak Steam 경로 처리를 거친다. 파일 위치는 `platform::reveal(cx, path)`로 연다. 사이드바의 실행 버튼은 연결된 UMM과 Steam이 탐지되면 나타난다. 실행 옵션이 빠진 경우 확인창에서 모드 없이 실행하거나 옵션을 추가한 뒤 실행할 수 있다. 실제 Steam 동작 검증과 모의 검증 범위는 [기능 대응표](parity.md)에 구분했다.

## 제출 전 검사

```sh
rtk cargo fmt --all --check
rtk cargo clippy --workspace --all-targets -- -D warnings
rtk cargo test --workspace
rtk bun run check:engine
rtk bun run check:release
```

플랫폼별로 `platform/window.rs`의 처리 범위가 다르다. macOS에서는 작업 영역, 최소·최대 크기와 줌 버튼을 AppKit에서 제어한다. Windows는 작업 영역과 프레임을 계산하고 최대화 스타일을 제거한다. Linux는 현재 디스플레이 크기와 GPUI 리사이즈에 의존하므로 패널을 제외한 작업 영역, 최대화 제어, 첫 표시 시점은 실제 데스크톱에서 확인해야 한다. 자세한 설계 근거와 미해결 사항은 [결정 기록](decisions.md)에 정리했다.
