# AMM 아키텍처: 한 방향 데이터 흐름

이 문서는 GPUI 버전 리팩터링의 목표 구조이자 모든 작업의 기준이다. 코드와 이 문서가 다르면 코드가 틀린 것이다. 규칙을 바꿔야 하면 먼저 이 문서를 고친다.

## 1. 흐름

```
 views ──Action──▶ store.dispatch ──▶ amm_domain::update(&mut AppState, Action, &Env) ──▶ Vec<Effect>
   ▲                                                                                     │
   │                                                                                     ▼
   └──────── cx.notify ◀── AppState                          amm_effects::run(Effect) ──▶ Action (결과)
                                                                                          │
                                                     store.dispatch ◀──────────────────────┘
```

- 화면(`views`)은 `&AppState`를 읽어 그리기만 한다. 사용자의 의도는 `Action`으로 보낸다.
- `amm_domain::update`는 순수 함수다. 상태를 바꾸고, 바깥에서 할 일을 `Effect` 값으로 돌려준다. 파일, 네트워크, 프로세스, 시계, GPUI를 직접 쓰지 않는다.
- `amm_effects`는 `Effect`를 실제로 실행하고 결과를 다시 `Action`으로 돌려준다.
- `amm-app/src/store.rs`만 이 셋을 잇는다. 상태가 바뀌는 곳은 `update` 하나뿐이다.

## 2. 크레이트와 의존 방향

| 크레이트 | 역할 | 의존해도 되는 것 | 의존하면 안 되는 것 |
|---|---|---|---|
| `amm-domain` | 상태, 규칙, Action/Effect 타입, i18n 문자열 표 | serde, serde_json, chrono(시간 계산만), regex, url, thiserror | gpui, gpui-updater, tokio, reqwest, rusqlite, std::fs, std::process, std::net, `Instant::now`/`SystemTime::now` |
| `amm-effects` | 엔진, TUF API, GitHub, 파일 저장, OS, 앱 업데이터 실행 | amm-domain, tokio, reqwest, rusqlite 등 | amm-app. gpui와 gpui-updater는 `updater/` 모듈에서만 |
| `amm-app` | GPUI 실행 파일: store, views, 공통 UI, 창 처리 | amm-domain, amm-effects, gpui | (없음) |
| `amm-dev` | 미리보기 장면과 캡처 도구. 배포 빌드에 포함하지 않음 | amm-app, amm-domain | 배포 코드가 `amm-dev`에 의존하는 것 |

`cargo tree`로 확인할 수 있어야 한다. `amm-domain`의 의존 목록에 금지 항목이 나오면 실패다.

## 3. 폴더 구조

```
crates/
├─ amm-domain/
│  ├─ locales/{ko,en,es,zh}/*.json
│  ├─ src/
│  │  ├─ lib.rs          모듈 선언과 재수출만
│  │  ├─ app.rs          AppState, Action, Effect 합본과 최상위 update()
│  │  ├─ flow.rs         기능 사이의 연결("X가 끝나면 Y") — 전부 이 파일 한 곳에
│  │  ├─ env.rs          Env: update가 읽는 바깥 값(현재 시각, 플랫폼, 미리보기 여부)
│  │  ├─ i18n.rs         Locale, 문자열 조회와 {{변수}} 치환
│  │  ├─ ui/             UiState: 현재 페이지, 설정 창, 토스트(타이머 포함), 창 크기 구분(compact), 미리보기가 거는 잠금
│  │  ├─ game/           게임 폴더, UMM 설치·업데이트·복구·제거, 게임 실행, Steam 상태
│  │  ├─ mods/           설치된 모드 목록, 켜기/끄기, 가져오기(ZIP), 제거, 앱 번들 밖으로 옮기기
│  │  ├─ catalog/        TUF 모드 목록, 검색, 상세, 다운로드
│  │  ├─ logs/           게임 로그, UMM 로그
│  │  ├─ onboarding/     첫 실행 안내, 추천 모드, 키 설정, 손 안내, Element 투어
│  │  ├─ settings/       저장되는 설정 값과 예전 형식 변환
│  │  └─ app_update/     앱 자체 업데이트 상태 기계
│  └─ tests/<기능>.rs    기능별 update 시나리오 테스트
├─ amm-effects/
│  └─ src/
│     ├─ lib.rs          Deps, Sink, run(effect, &Deps, sink) — 기능별 route로 보내는 match 하나
│     ├─ route/<기능>.rs 그 기능의 Effect → 아래 시스템 모듈 함수. 결과 Action은 sink로
│     ├─ engine/         C# 엔진: protocol.rs(타입 있는 요청·응답), process.rs(실행)
│     ├─ tuf_api/        카탈로그 조회, 모드 다운로드
│     ├─ github/         릴리스 조회
│     ├─ storage/        설정 파일, legacy/(Tauri 시절 데이터 가져오기), element_note.rs
│     ├─ os/             Steam, Flatpak, 리눅스 패키지 판별, 외부 링크, 파일 선택 창 제외 OS 기능
│     └─ updater/        gpui-updater 드라이버, 캐시, windows.rs(NSIS), linux.rs(sudo)
├─ amm-app/
│  └─ src/
│     ├─ main.rs         시작: 설정 읽기 → Store 생성 → 창 열기
│     ├─ lib.rs          run(): 설정·로케일을 읽고 창을 연다
│     ├─ store.rs        Store 엔티티: AppState, dispatch, Effect 실행, 타이머, 외부 파일 열기
│     ├─ views/
│     │  ├─ root.rs      페이지·모달·토스트·제목 줄·상태 줄 배치, 키 단축키
│     │  ├─ sidebar.rs   쪽 이동과 게임 실행 단추
│     │  └─ game/ mods/ catalog/ logs/ onboarding/ settings/ app_update/
│     ├─ ui/             버튼, 체크박스, 다이얼로그, 테마, 모션, sliding_text
│     └─ platform/       창 크기 제약, 단일 실행, 파일 선택 창, 플랫폼 창 처리
└─ amm-dev/
   ├─ src/scenes/<기능>.rs   미리보기 장면 = AppState 값을 만드는 함수
   └─ src/bin/capture.rs     화면 캡처 도구
engine/        C# NativeUmm (예전 Engine/)
packaging/     패키징 스크립트와 NSIS 스크립트
resources/     아이콘, UMMPayload, 서드파티 고지 (예전 Resources/)
scripts/       개발 보조 스크립트
docs/
```

같은 기능은 모든 층에서 같은 이름을 쓴다. `mods`는 `amm-domain/src/mods`, `amm-app/src/views/mods`, `amm-domain/tests/mods.rs`, `amm-dev/src/scenes/mods.rs`에 있다.

## 4. 기능 모듈의 모양 (`amm-domain/src/<기능>/`)

```
<기능>/
├─ mod.rs       pub use state::State; pub use action::Action; pub use effect::Effect; pub use update::update;
├─ state.rs     pub struct State { … }  (Default 구현, 화면이 읽는 값만)
├─ action.rs    pub enum Action { … }
├─ effect.rs    pub enum Effect { … }
└─ update.rs    pub fn update(state: &mut State, action: Action, env: &Env) -> Vec<Effect>
```

필요하면 규칙을 나눈 하위 파일(`keys.rs`, `failure.rs` 등)을 더 둔다. 하위 파일도 순수해야 한다.

### Action 이름

- 사용자의 의도는 명령형이다: `Toggle(ModId)`, `Search(String)`, `OpenDetail(Slug)`.
- Effect의 결과는 과거형이고 `Result`를 담는다: `Toggled(ModId, Result<ModList, EngineError>)`, `Loaded(Result<Catalog, NetError>)`.
- 진행 상황은 `…Progress`로 끝난다: `DownloadProgress { id, done, total }`.
- 타이머가 다시 부르는 값은 `Tick`으로 끝난다: `StatusTick`.

### Effect

- 데이터만 담는다. 클로저, 채널, 핸들을 담지 않는다.
- 이름은 바깥에 시킬 일이다: `Engine(EngineRequest)`, `FetchCatalog`, `Download { url, dest }`, `SaveSettings(Settings)`, `OpenUrl(String)`, `After { delay_ms, then: Box<Action> }`(타이머), `Quit`.
- 결과를 받을 Action을 Effect 안에 정하지 않는다. 어떤 결과 Action이 돌아오는지는 `amm-effects/src/route/<기능>.rs`의 match에서 한눈에 보인다.

### Env

`update`가 바깥 값을 읽어야 하면 `Env`에 넣어서 받는다: `now_ms: u64`, `platform: Platform`, `preview: bool`. `update` 안에서 시계를 직접 읽지 않는다. 그래야 테스트에서 시간을 정할 수 있다.

## 5. 최상위 (`amm-domain/src/app.rs`, `flow.rs`)

```rust
pub struct AppState { pub ui: ui::State, pub settings: settings::State, pub game: game::State,
                      pub mods: mods::State, pub catalog: catalog::State, pub logs: logs::State,
                      pub onboarding: onboarding::State, pub app_update: app_update::State }
pub enum Action { Ui(ui::Action), Settings(settings::Action), Game(game::Action), Mods(mods::Action),
                  Catalog(catalog::Action), Logs(logs::Action), Onboarding(onboarding::Action),
                  AppUpdate(app_update::Action) }
pub enum Effect { /* 기능별 Effect를 감싼 변형들과 공통 Effect(After, OpenUrl, Quit) */ }
pub fn update(state: &mut AppState, action: Action, env: &Env) -> Vec<Effect>
```

`update`는 해당 기능의 `update`를 부른 다음 `flow::after(state, &action, env)`를 부른다. 한 기능이 다른 기능의 상태를 바꿔야 하는 경우는 모두 `flow.rs`에만 쓴다. 예를 들어 "UMM 설치가 끝나면 모드 목록을 새로 읽는다", "모드 작업 중에는 앱 업데이트 설치를 막는다", "온보딩에서 추천 모드를 받으면 카탈로그 다운로드를 쓴다"가 여기에 있다. 기능의 `update`는 자기 `State`만 받는다.

## 6. Store (`amm-app/src/store.rs`)

- `Store`는 GPUI 엔티티 하나이고 `AppState`, 화면 전용 `ViewState`, `Deps`(tokio 핸들, 엔진 경로 등)를 가진다. 페이지, 토스트, 창 크기 구분, 무엇이 창을 잡고 있는지는 모두 `app.ui`와 각 기능의 상태에 있고 `Store`에는 없다.
- `dispatch(&mut self, action, cx)`: `Env`를 만들고 `amm_domain::update`를 부른 뒤, 돌려받은 Effect마다 `amm_effects::run`을 tokio에서 실행한다. 결과 Action은 메인 스레드에서 다시 `dispatch`한다. 끝으로 `cx.notify()`를 부른다.
- `Effect::After`는 GPUI 타이머로 처리한다. 기능이 타이머를 원하면 상태에 `(지연, Action)`을 쌓아 두고(`take_timers`) `flow`가 `After`로 바꾼다. 토스트의 6초도 이렇게 한다. 새 토스트가 헌 토스트의 타이머를 이기도록 Action에 `seq`를 담는다.
- 창 크기가 바뀌면 `Action::Ui(SetCompact)`를, 쪽을 옮길 때는 `Action::Ui(Navigate(Page))`를 보낸다. 떠나는 쪽의 `Close`와 새 쪽의 `Open`은 `flow`가 보낸다.
- 창을 잡는 일(`AppState::busy()`)은 게임 작업(`game.hold()`), 환영 안내의 작업(`onboarding.hold()`), 미리보기 장면이 거는 잠금(`ui.busy`)에서 읽어 낸다. 따로 거울 값을 두지 않는다.
- `Env.preview`는 `EffectsMode::Offline`을 따르는 실행 환경 값이고 상태가 아니다. 오프라인에서는 바깥으로 나가는 Effect를 실행하지 않는다. 스토어가 미리보기에 대해 아는 것은 이것뿐이다(섹션 10).
- 디버그 빌드에서는 `AMM_TRACE_ACTIONS=1`일 때 Action과 Effect의 이름을 stderr에 한 줄씩 남긴다. `Ui::Navigate`처럼 `flow`가 기능 Action을 대신 적용하는 경우에는 그 이름을 `  flow Logs::Open`처럼 들여 써서 이어 남긴다(`ui.applied`).
- 취소가 필요한 작업(다운로드 등)은 `Deps` 안의 작업 표에 키로 보관하고, 취소도 Effect(`Cancel { key }`)로 한다.

## 7. Views

- 모양: `pub fn render(s: &mut Store, window: &mut Window, cx: &mut Context<Store>) -> impl IntoElement`. 화면은 `s.app`(읽기 전용)과 `s.view`(`ViewState`)를 본다. 루트 화면은 `views::root::render`이고 `impl Render for Store`가 그것을 부른다.
- 클릭 등의 이벤트는 `cx.listener(|store, _, _, cx| store.dispatch(Action::…, cx))`만 한다.
- `ViewState`에는 GPUI가 필요로 하는 화면 전용 값만 둔다: 스크롤 핸들, 포커스 핸들, 입력창 엔티티, 호버, 펼침 여부처럼 다른 기능과 상관없고 저장하지 않는 값. 이런 값은 `views/<기능>/view_state.rs`에 둔다. 판단이나 규칙이 들어가면 domain으로 옮긴다.
- 화면 문자열은 `s.app.settings.locale`(또는 `s.t(key)`)로 i18n 키에서 가져온다. 화면에서 직접 엔진을 부르거나 파일을 읽지 않는다.

## 8. Effects

- `amm-effects/src/lib.rs`에는 `pub async fn run(effect: Effect, deps: &Deps, sink: Sink)` 하나가 있고, 기능마다 `route::<기능>::run(e, deps, sink)`로 보내는 match 한 줄씩만 둔다. `Sink`는 `Arc<dyn Fn(Action) + Send + Sync>`이고 `Deps`에는 GPUI 타입이 없다.
- `amm-effects/src/route/<기능>.rs`가 그 기능의 Effect를 시스템 모듈(`engine`, `net`, `storage`, `os`, `updater`)의 함수에 연결하고 결과 Action을 `sink`로 보낸다. 기능마다 파일이 하나이므로 그 파일 하나가 그 기능이 바깥과 주고받는 모든 일의 목록이다. 여러 기능을 옮기는 작업이 같은 파일을 고치지 않는다.
- 창이나 GPUI가 있어야 하는 Effect(클립보드, 파일 관리자, 타이머, 링크 열기)는 스토어가 직접 처리한다. route의 match에는 "스토어가 실행한다"는 주석과 함께 빈 팔로 적는다.
- 진행 상황이 있는 일은 `sink`로 여러 번 Action을 보낸다.
- 엔진 응답은 `engine/protocol.rs`의 타입으로 바로 바꾼다. `serde_json::Value`를 크레이트 밖으로 내보내지 않는다.
- 오류는 domain에 정의된 오류 타입(`EngineError`, `NetError` 등)으로 바꿔서 돌려준다.

## 9. 테스트

- 규칙과 시나리오는 `amm-domain/tests/<기능>.rs`에서 `update`를 부르는 방식으로 시험한다. GPUI 없이 돈다.
- 바깥 시스템 시험(엔진 프로토콜, 업데이터, 저장)은 `amm-effects`의 테스트에 둔다.
- 화면 시험은 최소로 둔다. 화면은 미리보기 장면을 캡처해서 확인한다.

## 10. 미리보기

- 미리보기 장면은 `amm-dev/src/scenes/<기능>.rs`에 있다. 장면은 이름(`AMM_PREVIEW`, 그 위에 얹는 `AMM_ONBOARDING`, `AMM_UPDATE_PREVIEW`)에서 `AppState`를 만드는 코드이고, 화면 전용 값(`ViewSeed`: 흉내 낼 플랫폼, 설정 탭, 포커스)과 창이 열린 뒤 보낼 Action(`then`)을 함께 돌려준다. 장면은 상태를 직접 채우거나 `update`를 불러 Effect를 버린다. 스토어 훅이 필요한 연출(다운로드 진행 줄 등)은 앱에 코드를 두지 않고 시작 상태로 표현한다.
- 배포 코드에는 미리보기 분기가 없다. `amm-app`은 `pub fn run(options: RunOptions)`만 제공한다. `RunOptions { initial: Option<AppState>, view_seed, effects: EffectsMode, responder, then, window }`이고 기본값이 일반 실행이다. `EffectsMode::Offline`이면 스토어가 바깥으로 나가는 Effect를 실행하지 않고 `Env.preview`를 켠다. `main.rs`는 기본값으로 `run`을 부른다.
- 오프라인 실행이 바깥 세상을 흉내 내야 하면(게임 엔진·Steam 응답, 업데이트 상태 단추 클릭, 온보딩의 설치) `amm-dev/src/offline.rs`가 `amm_app::Responder`를 구현한다. 앱은 이 트레이트만 안다.
- 장면 이름과 캡처 명령은 그대로 동작한다. 이름 해석은 `amm_dev::resolve`가 하고 캡처 도구(`--bin capture`)와 창 미리보기(`AMM_PREVIEW=… cargo run -p amm-dev --bin preview`)가 이를 부른다.
- 배포 확인: `cargo tree -p adofai-mod-manager -e normal`에 `amm-dev`가 없고, 릴리스 바이너리에 장면 문자열이 없다.

## 11. 이전 작업 원칙

- 동작을 바꾸지 않는다. 모든 기존 테스트는 옮겨서 계속 통과해야 한다. 엔진 검사, 릴리스 스크립트 시험도 마찬가지다.
- 커밋마다 `cargo fmt --all --check`, `cargo clippy --locked --workspace --all-targets -- -D warnings`, `cargo test --locked --workspace`가 통과한다.
- 화면이 바뀌면 안 된다. 미리보기 캡처를 이전과 비교해 확인한다.

## 12. 새 기능 추가 체크리스트

새 기능 하나를 더할 때 이 순서로 한다. 본보기는 `logs`(가장 작다), `game`(상태 읽기와 선택 도구), `ui`(페이지·토스트·창 크기 규칙과 `flow`의 `Navigate`)다.

1. **domain 상태와 규칙.** `<기능>/{state,action,effect,update}.rs`를 만들고 `AppState`, `Action`, `Effect`에 한 줄씩 더한다. 판단과 데이터는 모두 여기에 두고 `Value`, 시계, 파일, GPUI를 쓰지 않는다. Action 이름은 section 4를 따르고, 결과 Action에는 어떤 요청의 답인지 알 수 있는 값을 담아 낡은 답을 `update`가 버리게 한다. `names!("<기능>", Action, 변형…)`로 추적 이름을 만든다(`Effect`도 같다). 다른 기능과 이름이 부딪히면(`State`, `Action`) 재수출하지 말고 `<기능>::state::State`처럼 경로로 쓴다.
2. **기능 사이의 연결은 `flow.rs`에만.** 다른 기능의 값을 읽거나 바꾸는 규칙, 시간이 지난 뒤의 Action(`Effect::After`)은 `flow::after`에 규칙마다 한 줄 설명과 함께 쓴다. 기능의 `update`는 자기 `State`만 받는다. 페이지를 열고 닫을 때 부르는 일은 `Open`/`Close` Action을 만들고 `flow`의 `navigate` 규칙에 줄을 더한다. 창을 잡는 작업이면 `AppState::busy()`가 읽는 곳(`hold()`)을 노출한다.
3. **effects.** 엔진·네트워크·파일 함수는 시스템 모듈(`engine/<기능>.rs` 등)에 두고 그 옆에 시험을 둔다. `route/<기능>.rs`의 match가 Effect마다 그 함수를 부르고 결과를 `sink(Action::…)`로 돌려준다. `serde_json::Value`와 `EngineRequest`는 이 크레이트 밖으로 나가지 않는다. 재시도처럼 IO 순서에 붙은 정책은 이 함수 안에 둔다.
4. **GPUI가 필요한 Effect.** 클립보드, 파일 관리자, 창, GPUI 이미지 같은 것은 `store.rs`의 `run`에 팔을 하나 더하고, route에는 빈 팔과 주석을 둔다. 그 일의 결과도 Action으로 `dispatch`한다.
5. **화면.** `views/<기능>/mod.rs`가 `s.app.<기능>`만 읽어 그린다. 클릭은 `s.dispatch(Action::<기능>(…), cx)`만 한다. 스크롤 핸들 같은 창 전용 값은 `views/<기능>/view_state.rs`에 두고 `views::ViewState`에 필드를 하나 더한다(상태가 버려질 때 같이 초기화해야 하면 `epoch`를 비교한다). 루트에 얹을 화면이면 `views/root.rs`에 한 줄을 더한다. 렌더 중에 `dispatch`하거나 `s.app`을 바꾸지 않는다. 화면을 열거나 값이 바뀔 때 부르는 일은 Action(`Open`)과 `flow`가 한다.
6. **미리보기.** 장면은 `amm-dev/src/scenes/<기능>.rs`가 `AppState`의 `<기능>` 값을 직접 채운다. 오프라인 스토어는 바깥으로 나가는 Effect를 실행하지 않는다(`Env.preview`). 창이 잠긴 모습이 필요하면 `app.ui.busy`를 쓴다. 장면에 연출이 필요하면 앱에 분기를 더하지 말고 시작 상태(진행 중인 다운로드 값 등)나 `Responder`로 표현하고, `scenes/mod.rs`의 `resolve`에 이름 해석을 더한다.
7. **시험.** 규칙은 `amm-domain/tests/<기능>.rs`에서 `update`를 불러 시험한다. 다른 기능의 상태를 시험 안에서 바꿨다면 `flow`가 그것을 보도록 아무 Action(예: `Ui(SetCompact)`)을 한 번 보낸다. 시험 개수가 줄면 안 된다.
8. **검증.** fmt, clippy, test, 같은 장면의 캡처 전후 비교(바이트 단위로 같아야 한다), 그리고 `AMM_TRACE_ACTIONS=1`로 앱을 실행해 `action …` → `effect …` → 결과 `action …` 순서가 나오는지 확인한다.
