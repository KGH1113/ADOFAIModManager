# amm-models

AMM 0.3.2의 설치, 카탈로그, 모드, 첫 실행 동작을 담은 Rust 라이브러리다. 엔진 응답과 사용자 입력을 받아 상태를 바꾸고 필요한 외부 작업을 값으로 반환한다. GPUI, 비동기 런타임, 파일 시스템, 네트워크, 시스템 시계에 의존하지 않는다.

## 앱에서 사용하는 방법

1. 앱에 `installation::Manager`, `mods::imports::Imports`, `mods::app_mods::AppMods`를 하나씩 둔다. 첫 실행을 진행하는 동안에는 `onboarding::recommendations::Flow`를 유지한다. 설치 경로별 설정 적용 기록은 이 객체가 소유한다.
2. 엔진이 반환한 `serde_json::Value`를 `engine::parse_for(action, value, at_ms)`에 전달한다. 실패 시 잘못된 JSON 형식, 엔진이 보고한 오류, 필수 결과 누락을 구분한다. `status`에서 게임이 탐지되지 않은 응답은 초기 설정에 사용한다. 상태 응답은 `installation::Installation::from`으로 변환한다. 형식만 검사하려면 `engine::parse`를 쓴다.
3. `Manager::load`로 조회 요청을 만든다. 자동 탐지 결과가 저장한 게임과 같고 계정이 다르면 `Account::reload_after_detection`이 두 번째 요청을 반환한다. 설정 저장은 앱이 맡는다. `Page`, `onboarding::State`, `installation::Account`는 직렬화 가능한 값이다.
4. 변경 요청은 같은 `Manager`를 통해 시작한다. `Operations::begin`은 요청 전 동기적으로 잠금을 획득한다. `Imports::locked`에는 파일 확인 대기도 포함된다. 일반 요청 실패는 `operations.finish(Some(error))`로 알린다. 취소 오류는 표시하지 않는다. 상태 전이 후 `take_changes()`로 진행 중인 상태 조회 취소, 상태 재조회, 로그 무효화 요청을 소비한다.
5. 표시에는 번역 키와 인자를 사용한다. 예를 들어 `Failure::guide(platform)`의 `reason_key`에 `values`를 넘기고, `actions`의 마지막 항목을 기본 동작으로 쓴다. 키캡 기호, 모드 고유명, 엔진 진단 문자열은 원본 데이터를 유지한다.

### 요청과 응답의 순서

| 시작점 | 호출자가 수행할 일 |
| --- | --- |
| `Manager::start_umm` | `umm::Effect::CheckSteam` → `steam_checked`, `Load` → `umm_loaded`, `Execute` → `umm_result` 순으로 반환된 요청만 수행한다. 대화 상자는 `update.dialog`로 구분한다. |
| `Manager::quit_steam` | 종료 요청 결과와 관계없이 `quit_sent`를 호출한다. `waiting_for_quit()`이 참인 동안 1초마다 `quit_poll`에 결과를 넘긴다. 취소 후 늦게 종료돼도 재시작한다. 개별 확인은 4초 후 `None`으로 처리한다. 종료와 재시작 대기 한도는 각각 30초다. |
| `umm::Effect::OpenSteam` | 요청 직후 `steam_open_sent`로 잠금을 해제하고, 별도로 `update.steam_returned`가 참이 될 때까지 확인한다. |
| `umm::Effect::LaunchGame` 또는 `Manager::press_launch` | `GameLaunch::start`에 경로와 Steam 실행 여부를 전달한다. 요청 결과를 `launch_sent`에 넘긴다. `timer`와 `checked`에는 같은 시계와 시도 시작 시각을 사용한다. Steam을 처음 켰다면 2초마다 확인하고, 실행 확인 10초 후 한 번만 재요청한다. 60초 시점에는 게임 실행 여부를 다시 확인한다. |
| `Imports::next_file`, `choose`, `from_catalog` | `chosen`, `downloaded`, `inspected`로 진행한다. 확인 후 `confirm` → `installed`, 취소 시 `cancel`, 실패 시 `failed`를 쓴다. `Discard` 요청은 토큰 폐기 후 `discarded`로 마친다. 경로와 토큰은 검사 시점의 값을 유지한다. |
| `Flow::begin` | `Load` → `loaded`, `Catalog` → `catalog`, `Download` → `downloaded`, `Inspect` → `inspected`, `Install` 또는 `Enable` → `changed`, `Configure` → `configured`로 응답한다. 순서를 지키고 각 요청에 한 번씩 응답한다. 실패 시 `fail`을 호출한다. `Cleanup`에서는 토큰을 모두 폐기한 뒤 `cleaned`로 다음 모드 또는 종료 상태를 받는다. 취소 후에도 진행 중인 요청의 응답과 정리를 마친다. |
| `catalog::parse_list`, `catalog::parse_detail` | 목록과 상세를 각각 검증한다. 상세는 요청한 slug까지 확인한다. `Browser`는 필터와 18개 단위의 표시 범위를 관리한다. 선택된 버전의 다운로드에는 `Detail::download`를 쓴다. |
| `onboarding::State::transition` | 알파와 JRP 설치 여부를 넘긴다. `KeyEditor`는 JRP와 ElementNote 두 형식을 지원한다. 초안은 같은 원본에만 재사용하고 저장 성공 시 버린다. `element::SavedKeys::seed`는 첫 실행에만 손 10K와 발 0K를 제안한다. |

조회 주기는 `Manager::poll`로 결정한다. 설치 상태는 15초, TUF는 5분 동안 유효하며 한 번 재시도한다. 게임 실행 확인은 2초마다 수행하고 실패 후 다음 주기를 기다린다. 알파 화면에서는 작업 중이 아닐 때 즉시 확인하고 3초마다 다시 조회한다. 로그는 경로가 있을 때만 조회하고 한 번 재시도한다. 실행 환경은 앱 세션 동안 재사용한다.

## 이식 범위와 테스트 수

기준 커밋은 `a700abd`다. 아래 경로는 이전 소스 트리의 `src` 기준이다. 같은 이름의 `.test.ts`는 구현과 같은 행에 넣었다. 숫자는 원본 테스트 정의 수이며 괄호 안은 `it.each`의 모든 입력을 별개로 센 수다. 0은 해당 파일 자체에 독립 테스트가 없다는 뜻이다. 훅과 저장소의 동작은 아래 통합 테스트 수에 포함했다.

| 이전 파일 | Rust 모듈 | 이식한 테스트 |
| --- | --- | ---: |
| `models/catalog/catalog-model.ts` | `catalog` | 7 |
| `models/installation/installation-model.ts` | `installation` | 7 |
| `models/installation/launch-option.ts` | `installation`, `engine::Launch` | 2 |
| `models/installation/umm-update-failure.ts` | `installation::failure` | 6 |
| `models/mods/mod-model.ts` | `mods`, `mods::imports`, `engine::Inspection` | 0 |
| `models/mods/mod-updates.ts` | `mods` | 7 |
| `models/onboarding/alpha-guide.ts` | `onboarding::alpha` | 5 |
| `models/onboarding/element-note-data.ts` | `onboarding::element`, `data/element-note.json` | 0 |
| `models/onboarding/element-note-keys.ts` | `onboarding::element` | 4 |
| `models/onboarding/hand-rig.ts` | `onboarding::hand` | 8 |
| `models/onboarding/install-recommendation.ts` | `onboarding::recommendations` | 11 |
| `models/onboarding/key-bindings.ts` | `onboarding::keys`, `engine::KeyLayouts` | 6 |
| `models/onboarding/key-viewer-layout.ts` | `onboarding::keys::layout` | 4 (8) |
| `models/onboarding/onboarding-model.ts` | `onboarding` | 7 |
| `models/onboarding/umm-shortcut.ts` | `onboarding::keys`, `engine::UmmShortcut` | 3 |
| `schemas/catalog/catalog-schema.ts` | `catalog::schema`, `schema` | 0 |
| `schemas/engine/engine-schema.ts` | `engine`, `schema` | 0 |
| `state/catalog/catalog-queries.ts` | `catalog::QUERY`, `catalog::Browser` | 0 |
| `state/installation/game-launch-store.ts` | `installation::launch` | 0 |
| `state/installation/installation-queries.ts` | `installation::Manager`, `installation::Account` | 0 |
| `state/installation/umm-update-store.ts` | `installation::umm`, `installation::Account` | 0 |
| `state/mods/app-mods-store.ts` | `mods::app_mods` | 0 |
| `state/operations/operations-store.ts` | `operations` | 0 |
| `hooks/catalog/use-catalog.ts` | `catalog::Filter`, `catalog::Browser`, `catalog::tags` | 0 |
| `hooks/installation/use-game-launch.ts` | `installation::launch` | 0 |
| `hooks/installation/use-installation.ts` | `installation::Manager`, `installation::Poll` | 0 |
| `hooks/installation/use-umm-update.ts` | `installation::umm` | 0 |
| `hooks/logs/use-logs.ts` | `mods::LogSource`, `mods::GameLog` | 0 |
| `hooks/mods/use-app-mods.ts` | `mods::app_mods` | 0 |
| `hooks/mods/use-mod-import.ts` | `mods::imports` | 0 |
| `hooks/mods/use-mod-updates.ts` | `mods::updates` | 0 |
| `hooks/mods/use-recommendations.ts` | `onboarding::recommendations::Flow` | 0 |
| `hooks/shared/use-page-active.ts` | `page_active` | 0 |
| 합계 | 모델 테스트 전체 | **77 (81)** |

| 추가로 확인한 테스트 파일 | 모델로 검증한 부분 | 이식한 테스트 |
| --- | --- | ---: |
| `api/create-production-api.test.ts` | 엔진 응답, 키 레이아웃, 요청 인자, 카탈로그와 다운로드 | 12 (16) |
| `app/app-root.test.tsx` | 설치 및 복구, 실행, 토스트 우선순위, 추천, 가져오기, 첫 실행 | 42 (45) |
| `pages/catalog/catalog-page.test.tsx` | 필터, 표시 범위, 상세 복원, 버전 선택, 취소 | 6 (7) |
| `components/installation/game-location.test.tsx` | macOS 및 Windows 원본 경로 보존 | 1 (2) |
| `components/installation/game-setup-card.test.tsx` | `installation::overview`의 설치 상태와 안내 우선순위 | 7 |
| `components/onboarding/jrp-keys-step.test.tsx` | 입력, 강조, 스타일별 초안, 재시도 | 9 (14) |
| `components/onboarding/preview-video.test.tsx` | 원본 시각 유지, 시작점 및 반복 정책 | 2 |
| `components/onboarding/tuf-intro.test.tsx` | `onboarding::intro`의 탐색, 링크, 잠금, 난이도 | 9 |
| `sections/onboarding/recommendation-step.test.tsx` | 설치와 탐색 버튼 상태 | 1 (3) |
| 합계 | 통합 테스트의 순수 동작 | **89 (105)** |

Rust 테스트는 **181개**다. TypeScript 테스트 정의 **166개**의 순수 동작을 같은 이름으로 옮겼다. 매개변수별로 세면 **186개**다. Rust에서 추가한 15개는 스키마 경계, 로캘, 잠금, 재시도, 감시 시간, 경로별 세션, 토큰 정리 등을 검증한다. 모든 테스트는 메모리에서 가짜 응답과 시각을 사용한다.

## 데이터와 차이점

- 손 메시와 MIT 라이선스는 `data/hand/hand-geometry.json`, `data/hand/LICENSE.md`에 보관한다. ElementNote의 물리 키 이름 102개와 손 배치 5개는 `data/element-note.json`에 있다. 두 JSON 파일은 컴파일 때 포함한다.
- `data/umm-common-keys.txt`는 기준 커밋의 한국어, 영어, 스페인어, 중국어에서 값이 있는 UMM 안내와 동작 키의 공통 목록 148개다. 네 언어의 키 집합이 일치함을 확인했다. 모델 테스트는 이 스냅샷으로 키와 단계 수를 검증한다. 실제 번역 문자열의 보간 결과와 이후 번역 변경 검증은 앱의 i18n 테스트 영역이다.
- `catalog::Locale`에 호스트의 문자열 비교, 소문자 변환, 날짜 파싱 함수를 지정할 수 있다. 기본값은 유니코드 소문자 기준 정렬과 ISO, RFC 3339, RFC 2822 날짜를 사용한다. 시간대가 없는 시각은 UTC로 본다. 운영체제 로캘에 따른 악센트 문자 순서와 WebView 전용 날짜 형식은 기본값에서 차이가 날 수 있다.
- `state/preferences/preferences-store.ts`의 설정 저장과 복원은 앱에서 처리한다. `app-root`의 기존 설정에 따른 시작 여부, 최초 표시와 다시 보기, 설정 창 다시 열기, 자동 업데이트 토글, 언어 선택 5개 정의(6개 입력)는 이 범위에서 제외했다.
- `state/updates/update-controller.ts`와 동명의 테스트 10개, `components/updates/appimage-migration.test.tsx` 3개, `components/updates/update-provider.test.tsx` 6개, API의 앱 자체 업데이트 테스트 1개는 업데이트 담당 범위다. `i18n/i18n.test.ts` 3개는 앱의 언어 선택 및 번역 리소스 담당 범위다.
- React 렌더링, DOM과 포커스 조작, 영상 재생기, 클립보드, IPC 실행, 파일 선택, 타이머 예약, UUID 생성과 캐시 저장은 호출자가 구현한다. 통합 테스트에서는 해당 작업의 결정, 요청 인자와 상태 전이를 검증한다.

## 검증

저장소 루트에서 다음 명령을 실행한다.

```sh
cargo fmt --manifest-path crates/amm-models/Cargo.toml --check
cargo clippy --manifest-path crates/amm-models/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path crates/amm-models/Cargo.toml
```
