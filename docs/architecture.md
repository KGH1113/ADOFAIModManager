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
│  │  ├─ ui/             UiState: 현재 페이지, 열린 모달, 토스트, 창 크기 구분(compact)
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
│     ├─ lib.rs          run(effect, &Deps, sink) — Effect 종류별로 아래 모듈에 보내는 match 하나
│     ├─ engine/         C# 엔진: protocol.rs(타입 있는 요청·응답), process.rs(실행)
│     ├─ tuf_api/        카탈로그 조회, 모드 다운로드
│     ├─ github/         릴리스 조회
│     ├─ storage/        설정 파일, legacy/(Tauri 시절 데이터 가져오기), element_note.rs
│     ├─ os/             Steam, Flatpak, 리눅스 패키지 판별, 외부 링크, 파일 선택 창 제외 OS 기능
│     └─ updater/        gpui-updater 드라이버, 캐시, windows.rs(NSIS), linux.rs(sudo)
├─ amm-app/
│  └─ src/
│     ├─ main.rs         시작: 설정 읽기 → Store 생성 → 창 열기
│     ├─ store.rs        Store 엔티티: dispatch, Effect 실행, 타이머
│     ├─ views/
│     │  ├─ root.rs      페이지·모달·토스트 배치
│     │  ├─ sidebar.rs   toast.rs   title_strip.rs
│     │  └─ game/ mods/ catalog/ logs/ onboarding/ settings/ app_update/
│     ├─ ui/             버튼, 체크박스, 다이얼로그, 테마, 모션, sliding_text
│     └─ window/         창 크기 제약, 단일 실행, 파일 선택 창, 플랫폼 창 처리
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
- 결과를 받을 Action을 Effect 안에 정하지 않는다. 어떤 결과 Action이 돌아오는지는 `amm-effects/src/lib.rs`의 match에서 한눈에 보인다.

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

- `Store`는 GPUI 엔티티 하나이고 `AppState`와 `Deps`(tokio 핸들, 엔진 경로 등)를 가진다.
- `dispatch(&mut self, action, cx)`: `Env`를 만들고 `amm_domain::update`를 부른 뒤, 돌려받은 Effect마다 `amm_effects::run`을 tokio에서 실행한다. 결과 Action은 메인 스레드에서 다시 `dispatch`한다. 끝으로 `cx.notify()`를 부른다.
- `Effect::After`는 GPUI 타이머로 처리한다.
- 디버그 빌드에서는 `AMM_TRACE_ACTIONS=1`일 때 Action과 Effect의 이름을 stderr에 한 줄씩 남긴다.
- 취소가 필요한 작업(다운로드 등)은 `Deps` 안의 작업 표에 키로 보관하고, 취소도 Effect(`Cancel { key }`)로 한다.

## 7. Views

- 모양: `pub fn render(state: &AppState, view: &mut ViewState, window: &mut Window, cx: &mut Context<Store>) -> impl IntoElement`.
- 클릭 등의 이벤트는 `cx.listener(|store, _, _, cx| store.dispatch(Action::…, cx))`만 한다.
- `ViewState`에는 GPUI가 필요로 하는 화면 전용 값만 둔다: 스크롤 핸들, 포커스 핸들, 입력창 엔티티, 호버, 펼침 여부처럼 다른 기능과 상관없고 저장하지 않는 값. 이런 값은 `views/<기능>/view_state.rs`에 둔다. 판단이나 규칙이 들어가면 domain으로 옮긴다.
- 화면 문자열은 `state.ui.locale` 등을 통해 i18n 키로 가져온다. 화면에서 직접 엔진을 부르거나 파일을 읽지 않는다.

## 8. Effects

- `amm-effects/src/lib.rs`에는 `pub async fn run(effect: Effect, deps: &Deps, sink: &dyn Fn(Action))` 하나와, 그 안의 Effect → 모듈 함수 match 하나가 있다. 이 match가 앱이 바깥과 주고받는 모든 일의 목록이다.
- 진행 상황이 있는 일은 `sink`로 여러 번 Action을 보낸다.
- 엔진 응답은 `engine/protocol.rs`의 타입으로 바로 바꾼다. `serde_json::Value`를 크레이트 밖으로 내보내지 않는다.
- 오류는 domain에 정의된 오류 타입(`EngineError`, `NetError` 등)으로 바꿔서 돌려준다.

## 9. 테스트

- 규칙과 시나리오는 `amm-domain/tests/<기능>.rs`에서 `update`를 부르는 방식으로 시험한다. GPUI 없이 돈다.
- 바깥 시스템 시험(엔진 프로토콜, 업데이터, 저장)은 `amm-effects`의 테스트에 둔다.
- 화면 시험은 최소로 둔다. 화면은 미리보기 장면을 캡처해서 확인한다.

## 10. 미리보기

- 미리보기 장면은 `amm-dev/src/scenes/<기능>.rs`에 `pub fn <장면이름>() -> AppState` 형태로 둔다.
- 배포 코드에는 `#[cfg(debug_assertions)]` 미리보기 분기가 없어야 한다. `amm-app`은 `pub fn run(initial: Option<AppState>, effects: EffectsMode)`만 제공하고, `amm-dev`가 장면을 넣어 실행한다. `EffectsMode::Offline`은 Effect를 실행하지 않고 기록만 한다.
- 기존 `AMM_PREVIEW` 장면 이름과 캡처 명령은 그대로 동작하게 유지한다.

## 11. 이전 작업 원칙

- 동작을 바꾸지 않는다. 모든 기존 테스트는 옮겨서 계속 통과해야 한다. 엔진 검사, 릴리스 스크립트 시험도 마찬가지다.
- 커밋마다 `cargo fmt --all --check`, `cargo clippy --locked --workspace --all-targets -- -D warnings`, `cargo test --locked --workspace`가 통과한다.
- 화면이 바뀌면 안 된다. 미리보기 캡처를 이전과 비교해 확인한다.
