# AMM v0.3.2 화면 대조표

기준은 `dev`의 `a700abd`다. 아래 경로는 해당 커밋의 `frontend/src/` 기준이다. 소스가 지워진 뒤에는 `git show a700abd:frontend/src/pages/onboarding/onboarding-page.tsx`처럼 조회한다. 공통 문구는 `i18n/locales/{ko,en,es,zh}/{common,element-tour}.json`의 키를 사용한다. 설정의 초기값과 복원은 [저장 데이터](storage.md)를 따른다.

## 참조 이미지 찾기

원본은 저장소 밖의 `~/amm-gpui/reference/<언어>/<크기>/<번호>-<상태>.png`에 있다. **각 표의 번호와 상태를 하이픈으로 잇는다.** 예를 들어 26번 `selected`의 최소 창은 `~/amm-gpui/reference/ko/900x560/26-selected.png`다. 쉼표로 구분한 각 상태가 파일 하나다. 같은 파일명으로 아래 네 조합을 모두 비교할 수 있다.

| 언어 | 기본 창 | 최소 창 |
|---|---|---|
| 한국어 | `ko/1120x780/` 241장 | `ko/900x560/` 241장 |
| 영어 | `en/1120x780/` 241장 | `en/900x560/` 241장 |

- `bun install --frozen-lockfile` 후 `bun --bun run frontend:dev --port 16437`로 실행했다. macOS의 Playwright Chromium, 배율 1, 해당 언어 로캘에서 폰트와 전환이 준비된 뒤 뷰포트만 찍었다. 앱 아이콘 요청은 `scripts/prepare-desktop.mjs`가 복사하는 `Resources/AppIconMaster.png`로 응답했다. 앱·게임·Steam은 실행하지 않았다.
- `main.tsx`가 개발 모드의 `?preview=1`에서 `mocks/create-mock-api.ts`를 선택한다. `step=effects&route=jrp&lang=ko` 같은 바로가기는 먼저 모의 UMM을 설치한다. `umm=old`, `ummError=<코드>`, `restore=inexact`, `appMods=empty|mixed`, `moveError=app_management`, `launch=windows`, `steamAccounts=2`, `steamStuck=1`, `launchReason=steam_option_conflict` 등을 조합할 수 있다. 기본은 Steam이 실행 중인 macOS다.
- Playwright `page.route`에서 개발 서버가 반환한 `/src/main.tsx`의 `if (preview)` 시작점에만 초기화를 넣었다. 먼저 `usePreferences.setState`로 언어·페이지·단계·분기·자동 업데이트를 지정했다. 안내를 열 때는 `hydrated=true`, `welcomeOpen=true`, `onboarding={step,route,readyBack:"installation"}`을 사용했다. 설치 여부는 모의 `execute` 또는 `installation.load` 결과로 구분했다. 이후 실제 버튼, 키, 메뉴를 조작했다. 소스와 번역 파일은 변경하지 않았다.
- 모의 `load`에 미감지, 실행 중, alpha 감지, 설치 방식·경고·옵션, 오래된 모드와 비활성 모드를 주입했다. `desktop.runtime`에서 OS·패키지를 바꿨다. `catalog`·`mods`·`logs`·`elementNote`·`updates` 응답의 보류, 지연, 거부, 빈 목록을 사용했다. 27의 재실행 순간, 28의 타임아웃, 수동 안내의 일부 이유, 실행 실패, 공통 오류와 알림은 해당 Zustand 상태를 고정했다. 32는 오류를 즉시 내기 위해 Windows의 옵션 불필요 경로에 해당 OS의 런타임을 적용한 경우도 있다. 오류 본문과 버튼을 대조한다.
- 미리보기 배지, `/Preview` 경로, 모의 버전·시각·계정·릴리스 노트·로그, 카탈로그 대체 이니셜은 샘플이다. GPUI 출시판에는 미리보기 배지를 넣지 않는다. OS 제목 막대와 파일 선택기, UAC·시스템 설정·Steam·외부 웹페이지, 실제 배포 서버·업데이터의 설치/재시작 화면은 브라우저 캡처 범위 밖이다. 동영상과 연속 애니메이션은 대표 프레임을 담았다.

## 공통 창과 테스트 읽는 법

`main.tsx` → `app/manager-provider.tsx`, `components/updates/update-provider.tsx` → `app/app-root.tsx` 순이다. `usePreferences.hydrated` 전에는 비어 있고 앱 업데이트가 시작을 막으면 62가 먼저 보인다. 그 외에는 안내(01~17) 또는 `sections/manager/manager-workspace.tsx`(20~61)를 표시한다. 설정, 앱 이미지 전환, UMM·번들 모드 대화상자, 앱 업데이트 배너, 피드백은 페이지 바깥에 유지한다.

- `src-tauri/tauri.conf.json`과 `src-tauri/src/window_sizing.rs`의 논리 크기는 최소 900×560, 기본 1120×780, 최대 1240×860이다. 작업 영역에서 창 테두리와 사방 12px을 빼고, 최소 크기보다 작을 때만 가로·세로 중 작은 비율로 전체를 축소한다. 위 32px은 창 드래그 영역이다. 최대화는 꺼져 있다.
- `index.css` 기준 본문은 Figtree Variable과 OS 글꼴, 14px/1.5다. Linux는 Noto Emoji를 먼저 로드한다(최장 3초). 배경·사이드바·카드·팝오버의 OKLCH 밝기는 0.18/0.205/0.225/0.245, 기본 동작과 선택은 `oklch(0.768 0.233 130.85)`다. 컨트롤 반경 10px, 일반 반경 14px, 키보드 포커스 외곽선 2px과 간격 3px을 유지한다. 아래 실측은 한국어 화면을 반올림한 CSS px이며 기본 창 → 최소 창 순이다.
- `shared/ui/{dialog,dropdown-menu,popover,select,scroll-area,button,icon}.tsx`가 공통이다. 중앙 대화상자는 너비 480 이하, 좌우 여백 최소 20, 최대 높이 H−50, 안쪽 24, 우상단 닫기와 우측 정렬 버튼을 둔다. 기본은 전체 스크롤, 별도 footer가 있으면 제목과 버튼을 고정하고 본문만 스크롤한다. 배경은 `#0009`다. Esc·바깥 클릭·닫기는 잠금 중 차단한다. 메뉴 최소 너비 190, 선택 목록 간격 6, 일반 팝오버 간격 10과 충돌 여백 16을 둔다.
- `state/operations/operations-store.ts`의 `runOperation`은 IPC 전에 작업 하나를 예약하고 이전 오류와 알림을 지운다. `busy`는 작업 중, `locked`는 작업 중이거나 ZIP 확인 대기 중이다. `api/engine/engine-gateway.ts`의 엔진 작업은 기본 `engine_request`, Windows 권한 상승 시 `engine_request_elevated`로 전달된다. 나머지 명령은 `api/create-production-api.ts`, `shared/clients/tauri-client.ts`, `src-tauri/src/lib.rs`에 대응한다.
- 표의 **여정**은 `app/app-root.test.tsx`, **단계**는 `models/onboarding/onboarding-model.test.ts`, **API**는 `api/create-production-api.test.ts`, **언어**는 `i18n/i18n.test.ts`다. 나머지 테스트명은 같은 기능의 소스와 같은 디렉터리의 `*.test.ts(x)` 파일이다. 테스트 설명은 검증 대상이며 픽셀 일치 보장은 없다. 전용 테스트가 없는 부분은 PNG로 대조한다.

| 번호 | 상태 | 소스와 동작 | 배치와 테스트 |
|---|---|---|---|
| 00 | `desktop-required` | `main.tsx`에서 Tauri 외부이고 미리보기가 꺼져 있을 때 표시한다. 개발 모드 링크는 `?preview=1`로 이동한다. | 64px 앱 아이콘과 제목, `desktop.required` 안내를 중앙에 둔다. 전용 테스트 없음. |

## 처음 실행하는 사용자의 안내

공통 페이지는 `pages/onboarding/onboarding-page.tsx`, 순서는 `models/onboarding/onboarding-model.ts`의 `setupSteps/transition`, 장면 전환은 `components/onboarding/cinematic-scene.tsx`다. 다음 두 표의 구성 요소는 기본적으로 `components/onboarding/`, 구역 파일은 `sections/onboarding/` 아래에 있다.

헤더·무대·푸터 높이는 56/616/44 → 36/450/38이다. 최소 창은 바깥 여백 위 22, 좌우 28, 아래 14, 무대 844×450이다. 헤더 오른쪽 언어 메뉴와 하단 탐색은 계속 남긴다. 진행 표시는 단계마다 18×3, 간격 5이고 현재 단계만 강조한다. 단계가 바뀌면 제목으로 포커스를 옮긴다. 처음 두 장면은 뒤로가기가 없다. 이후 뒤로가기는 현재 분기의 직전 단계, 마지막은 `readyBack`으로 이동한다. 설치 중 버튼을 잠근다.

| 번호 | 상태 | 구성 요소, 선택과 결과 | 배치와 테스트 |
|---|---|---|---|
| 01 | `welcome` | `welcome-scene.tsx`의 계속 버튼 → 03. 설정의 다시 보기로도 진입한다. | 중앙 최대 너비 680 안에서 왼쪽 정렬. 제목, 설명, 36 높이 버튼. 여정의 최초 실행·다시 보기와 단계. |
| 02 | `language` | `components/settings/language-menu.tsx`. 시스템, 한국어, 영어, 중남미 스페인어, 간체 중국어. 선택 즉시 전체 번역과 저장값 변경. | 우상단 지구본 아래 메뉴, 선택 항목에 체크. 언어와 여정의 설정 언어 변경. 이 메뉴의 개폐 전용 테스트 없음. |
| 03 | `experience` | `experience-scene.tsx`, `experience-card.tsx`. 기존 사용자는 06으로 간다. 신규는 04, 이미 alpha면 05로 간다. | 카드 전체가 버튼이다. 두 열 392×218 → 392×186, 간격 16. 여정의 기존 사용자・alpha 생략과 단계. |
| 04 | `1-alpha-properties`, `2-alpha-betas`, `3-alpha-code`, `4-alpha-select`, `5-alpha-update` | `alpha-guide.tsx`, `models/onboarding/alpha-guide.ts`. 5개 항목을 누르면 Steam 속성 → 버전 → 코드 → 선택 → 업데이트 위치를 강조한다. 세 번째에서 코드 복사, 포커스를 잃으면 복사 표시를 지운다. | 왼쪽 너비 360 목록만 스크롤하고 펼친 뒤 260ms에 보정한다. 오른쪽 16:10 프레임 656×410 → 449×281. `alpha-guide.test.ts`의 단계·초점·대상 좌표 검사. |
| 04 | `missing`, `ready` | `hooks/installation/use-installation.ts`. 미감지는 선택·다시 조회, 감지 후에는 대기 중에도 다음으로 건너뛸 수 있다. 진입·포커스 복귀와 3초마다 `status`를 조회한다. 완료가 감지되어도 다음 버튼을 눌러야 05로 이동한다. | 하단 36 높이의 고정 상태/탐색 행. 여정의 alpha 대기·자동 감지·생략, 단계. |
| 05 | `missing`, `install`, `windows`, `windows-installed`, `installed`, `proton` | 구역 `installation-step.tsx/.css`, `staged-scene.tsx`, 20~24의 `GameSetupCard` 축소형. 게임 선택·새로 고침·설치는 관리 화면과 동일하다. Windows는 Steam 행을 생략한다. 설치 후 다음은 07, 나중에는 06이다. | 너비 690, 위 설명 최소 2줄, 별도 버튼 행 36. 최소 창 카드 여백 12×16, 내용이 길면 무대 세로 스크롤. 여정의 macOS 설치와 `game-setup-card.test.tsx`. |
| 05 | `update`, `option`, `kept`, `accounts`, `quit`, `manual`, `manual-seen`, `steam-return` | `components/installation/{umm-update,launch-dialogs}.tsx`. 구버전은 계속과 업데이트 병렬 표시. 옵션이 없으면 설정을 요구한다. 구 패치 유지 또는 수동 안내를 본 뒤에는 계속할 수 있다. 수동 안내의 계속은 새로 조회하고 07로 간다. 종료 대기 취소와 Steam 복귀 실패 시 다시 열기를 제공한다. | 같은 카드 안에서 진행 행으로 교체한다. 하단 버튼 옆에 복귀 경고를 둔다. 26~29의 공통 대화상자. 여정의 구버전·옵션 누락·붙여넣기·Steam 종료. |
| 06 | `ready-returning`, `ready-installed`, `ready-option`, `ready-linux`, `ready-update` | `onboarding-page.tsx`, `ReadyLaunchNote`, `UmmUpdateButton`. 기존 사용자, 나중에, 추천 완료가 모인다. 구버전은 업데이트를 제안한다. 시작 버튼은 완료를 저장하고 설치됐으면 40/41, 아니면 20/21로 간다. | 최대 너비 680. macOS/Linux의 설치본만 Steam 안내를 추가한다. 옵션 유무가 달라도 같은 안내가 나올 수 있다. 여정의 기존 사용자 업데이트와 단계. |
| 07 | `shortcut`, `recording`, `saved`, `running`, `error` | `setup-guides.tsx`, `models/onboarding/umm-shortcut.ts`. `ummshortcut` 조회 후 키 상자를 누르고 조합을 입력하면 `saveummshortcut`에 즉시 저장한다. 기본 Ctrl+F10, 보조키만 누르면 대기, 미지원 키는 안내, Esc·포커스 이탈은 취소다. 게임 실행 중 편집 금지, 조회 실패 재시도. 계속 → 08. | 왼쪽 영상 633×356 → 505×280 아래 195×67 단축키와 상태. 오른쪽 안내와 계속 버튼. `umm-shortcut.test.ts`, `preview-video.test.tsx`, API와 여정. |
| 08 | `route`, `linux` | 구역 `route-step.tsx/.css`. Element → 09, JRP → 11, 건너뛰기 → 15. 이 화면에서는 설치하지 않는다. Linux에서 Element가 미설치면 해당 동작이 비활성이다. | 상단 대표 이미지와 추천 버튼 860×260 → 844×255, JRP 행 높이 71, 건너뛰기 높이 36. 단계와 여정의 양쪽 경로. |

### 추천 모드와 키 배치

`hooks/mods/use-recommendations.ts`, `models/onboarding/install-recommendation.ts`, `api/mods/create-mods-api.ts`가 09~17의 설치를 담당한다. `status`와 `catalog_fetch`로 의존성을 확인하고 `download_mod` → `inspectmod`로 전체 계획의 ID를 검사한다. 이후 순서대로 `installmod`를 호출하고 꺼진 의존성은 `setmodenabled`로 켠다. 이 세션에서 새로 설치한 대상에만 `onboardingsetup`을 적용한다. 일괄 실패는 그 지점에서 멈춘다. 취소는 `cancel_download`, 토큰 정리는 `discard_download`다. 재시도 시 완료한 설치는 유지한다. 공통 검증은 `install-recommendation.test.ts`와 여정의 일괄 실패·재시도다.

| 번호 | 상태 | 구성 요소, 선택과 결과 | 배치와 테스트 |
|---|---|---|---|
| 09 | `1-element-overlay`, `2-element-keys`, `3-element-effects`, `4-element-input`, `5-element-settings` | 구역 `element-step.tsx`, `element-intro.tsx/.css`, `element-tour-media.tsx`. 5개 선택지에서 오버레이·키·효과·중복 입력·설정을 미리 본다. 효과는 14와 같은 비교 슬라이더, 입력은 좌우 비교, 설정은 왼쪽 Ctrl+F9 표시다. | 왼쪽 미디어와 캡션, 오른쪽 5개 선택. 최소 창 프레임 506×266, 선택 열 296. 전체 투어만 스크롤. 여정의 Element, `preview-video.test.tsx`. |
| 09 | `installed`, `disabled`, `linux`, `progress`, `failed`, `retry` | 설치하고 계속은 Element만 설치한다. 기존 설치본은 재설치하지 않고 비활성 상태를 안내한다. Linux 미설치, 게임 실행, 작업 잠금을 구분한다. 실패하면 65와 재시도 표시. `seedElementNote`가 기존 탭이 없을 때만 10K 손과 발 0K를 준비한 뒤 10으로 간다. | 상단 동작 최소 너비 180, 상태 칸 최소 높이 32 유지. 여정의 단독 설치와 `element-note-keys.test.ts`. |
| 10 | `element-4k`, `element-8k`, `element-10k`, `element-12k`, `element-16k`, `listening`, `bound`, `loading`, `error` | `element-note-keys-step.tsx`, `models/onboarding/element-note-{keys,data}.ts`. `element_note_keys` → 선택한 탭과 키 이름 배열을 `save_element_note_keys`로 저장한 뒤 15로 간다. 읽기 실패는 재시도 또는 건너뛰기다. | 공통 키 편집기 사용. 16K 아랫줄은 JRP 슬롯 12,13,8,9,10,11,14,15에 대응한다. `element-note-keys.test.ts`와 여정. |
| 11 | `jrp`, `progress`, `installed` | 구역 `recommendation-step.tsx/.css`. JALib → JipperResourcePack, `jrp-defaults` 적용. 설치 전 건너뛰면 13, 기존 설치 포함 설치 후 다음은 12다. | 왼쪽 설명·JALib 안내·상태·동작, 오른쪽 영상. `recommendation-step.test.tsx`, 단계, 여정. |
| 12 | `jrp-4k`, `jrp-8k`, `jrp-10k`, `jrp-12k`, `jrp-16k`, `hover`, `listening`, `bound`, `unsupported`, `running`, `error`, `save-failed` | `jrp-keys-step.tsx`, `models/onboarding/{key-bindings,key-viewer-layout}.ts`. `jrpkeys` → `savejrpkeys`에 선택 스타일과 Unity 정수 배열을 넘긴다. 실패 시 초안을 유지해 다시 저장할 수 있다. 다음은 13이다. | 공통 키 편집기 사용. `jrp-keys-step.test.tsx`, `key-bindings.test.ts`, `key-viewer-layout.test.ts`, `hand-rig.test.ts`. |
| 13 | `chatter`, `installed` | `RecommendationStep`과 `preview-video.tsx`. KeyboardChatterBlocker 설치 시 `chatter-defaults`. 다음 또는 건너뛰기 → 14. | 11과 같은 두 동작 칸. `recommendation-step.test.tsx`와 여정. |
| 14 | `effects`, `before`, `after`, `installed` | `RecommendationStep`, `effect-comparison.tsx/.css`. 0~100, 간격 1, 초기 50의 범위 입력으로 같은 장면의 효과 유무를 비교한다. EnhancedEffectRemover 설치 또는 생략 → 15. | 같은 크기의 이미지 두 장을 겹치고 분리선을 이동한다. `recommendation-step.test.tsx`, 단계. |
| 15 | `1-tuf-home`, `2-levels`, `3-difficulty`, `4-scores`, `5-community` | `tuf-intro.tsx/.css`. 좌우 화살표와 방향키로 이동한다. 첫 장은 이전 비활성, 마지막 오른쪽 버튼과 푸터 건너뛰기는 16으로 간다. `open_external`로 [TUF](https://tuforums.com), [Discord](https://discord.gg/TKdpbUUfUa), [자료](https://tuforums.com/resources)를 연다. | 슬라이드 912×508 → 740×370, 양쪽 버튼 56×76 → 44×76. 전환 전 제목으로 포커스 복구. `tuf-intro.test.tsx`의 탐색·링크·잠금. |
| 15 | `3-quantum`, `3-other` | `tuf-difficulty.tsx`. 일반 P/G/U 1~20, Quantum GQ/UQ 0~4, 기타 P0/Qq/Unranked/Censored/Impossible. 초기 P10, Q2, P0. 탭 좌우·Home·End와 슬라이더 입력은 슬라이드로 전파하지 않는다. | 등급 아이콘과 설명을 교체한다. `tuf-intro.test.tsx`의 범위·아이콘·키보드. |
| 16 | `tuf`, `settings`, `progress`, `retry`, `all` | 구역 `recommendation-step.tsx`의 `TufStep`. TUFHelper의 정보 팝오버, `tuf-overlay` 설정, TUFHelperLite 독립 설치. 모두 설치는 이 순서다. 계속 → 17. | 두 영상 동시 표시. 최소 창 열 410, 영상 388×218, 헤더 36·설명 40, 간격 10. 일괄 설치와 계속을 하단에 유지. 여정의 TUF 양쪽 미리보기·실패·재시도. |
| 17 | `more-element`, `more-jrp`, `more-skip`, `more-installed`, `all`, `running` | 같은 구역의 `MoreModsStep`. Enhanced Countdown(`countdown-defaults`), Better Calibration(JALib 필요), YouTubeStream. JRP 경로가 아니고 활성 Element가 없을 때만 효과 제거를 추가한다. 개별·모두 설치, 계속은 남은 항목을 건너뛰고 06으로 간다. | 카드 목록만 스크롤한다. 아래에 2px 초과 남으면 힌트를 켠다. 하단 버튼 행은 고정한다. 단계, 여정의 Element 중복 제외와 추천 설정 적용. |

**고정 칸을 비교할 때** 11·13·14의 최소 창 왼쪽은 약 358px, 오른쪽 미디어는 466×262다. 진행·취소·오류 전용 칸은 최소 40px이다. 그 아래 같은 너비 두 칸에 설치와 다음/건너뛰기를 각각 둔다. 진행 중에도 위치가 바뀌지 않는다. `recommendation-step.test.tsx`의 세 경우가 이 구조를 검증한다.

**키 편집기** 10·12의 공통 소스는 `key-layout-editor.tsx`, `finger-hands.tsx`다. 왼쪽 스타일 라디오 너비 84 → 76, 최소 창 왼쪽 예약 88, 손 영역 140, 동작 행 36이다. 중앙은 스타일별 키 위치를 그대로 그린다. 호버는 해당 손가락만 강조하고 클릭은 키 입력을 기다린다. 중복 키 허용, 반복 무시, Esc·바깥 클릭·포커스 이탈·스타일 변경으로 취소한다. 스텝을 왕복해도 같은 원본에서 시작한 스타일별 초안은 남는다. 저장 성공 시 초안을 지우고, 게임 실행 중에는 편집을 잠근다.

## 관리 화면과 UMM 설치

`sections/manager/manager-workspace.tsx`가 `components/layout/{sidebar,page-title,game-launch-button}.tsx`와 페이지를 결합한다. Ctrl/Cmd+1~4(Alt·Shift 없이)는 설치, 카탈로그, 모드, 로그 순이다. Ctrl/Cmd+쉼표는 안내 중에도 61을 연다. 사이드바는 두 크기 모두 **208px**이다. 본문 너비 912 → 692, 하단 게임 버튼 183×59와 설정은 고정한다. 899px 이하에서만 사이드바를 줄이고 검색 도구를 접는다. 최소 창에서는 접지 않는다.

`workspace-status`는 본문과 분리된 하단 행이다. 비어 있으면 높이 0, UMM 제안 하나면 76 → 66이다. 알림과 토스트가 함께 있으면 6px 간격으로 쌓인다. 각 페이지의 스크롤 높이를 그만큼 줄이고 마지막 항목을 가리지 않는다. 토스트 영역의 우선순위는 UMM → 게임 실행 실패 → 앱 번들 모드 이동이다. 앱 자체 업데이트는 별도의 우상단 배너다.

### 설치 카드와 메뉴

`pages/installation/installation-page.tsx` → `sections/installation/installation-workspace.tsx` → `components/installation/{game-setup-card,umm-update}.tsx`다. `hooks/installation/{use-installation,use-umm-update}.ts`와 `api/installation/create-installation-api.ts`가 작업을 수행한다. 이 페이지는 제목까지 포함한 전체 세로 스크롤이다. 제목 높이 156 → 120, 본문 여백 위/좌우 24/28 → 16/24, 설치된 macOS 카드 856×380 → 644×330, 동작 행 36이다. 게임·UMM·Steam을 각 한 행으로 두고 긴 문구는 말줄임과 전체 툴팁을 쓴다.

| 번호 | 상태 | 사용자 동작과 결과 | 배치와 검증 |
|---|---|---|---|
| 20 | `no-game`, `load-error` | `status`는 `gamePath=null`이면 자동 감지한다. macOS는 앱 파일, 나머지는 디렉터리를 고른다. 선택 취소는 유지, 잘못된 선택은 65, 유효하면 반환 경로 저장. 조회 오류는 다시 시도한다. | 설치·더 보기 비활성, 오류는 카드 아래 인라인. `models/installation/installation-model.test.ts`, API. 선택기 자체의 UI 테스트 없음. |
| 21 | `uninstalled`, `windows` | 기본 동작은 `install`. macOS/Linux는 실행 옵션을 처리하고 Windows는 바로 설치한다. 우상단 새로 고침은 `status`를 다시 요청한다. | Steam이 필요한 경우에만 세 번째 행. `game-setup-card.test.tsx`와 여정의 Windows 설치 실패. |
| 22 | `installed`, `running`, `both`, `config`, `restore-note` | 정상 기본 동작은 다시 설치(`install`에 `forcePayload=true`). 실행 중에는 변경을 막는다. 주입 방식 중복, Config.xml 복구 필요, 불완전 복원 시 Steam 무결성 검사(`steam_verify`)를 구분한다. | 같은 UMM 행에서 복원 안내 → 중복 → 설정 경고 우선순위. `game-setup-card.test.tsx`와 여정의 게임 시작·종료. |
| 23 | `update`, `update-windows`, `patch-kept`, `linux-proton` | 구버전 버튼은 `install`로 번들 교체, 별도 강제 복사 없음. 기존 어셈블리 패치를 남기고 옵션이 없으면 `setlaunchoption`부터 제안한다. 설치 직후 macOS, Linux, Proton의 안내가 다르다. | 현재·번들 버전과 경고 아이콘은 카드에 표시한다. 설치 페이지에서는 33을 숨긴다. `game-setup-card.test.tsx`, 여정의 패치 유지·구버전. |
| 24 | `missing-option`, `closed`, `unknown`, `manual`, `steam-return` | 옵션 누락은 추가, 다중 계정은 선택, 읽기·쓰기 불가는 수동 안내다. 설치 후 Steam 재시작 확인 실패는 05에서 다시 열기를 제공한다. | 옵션 행과 아래 기본 동작의 의미를 맞춘다. `models/installation/launch-option.test.ts`, 여정의 옵션 확인 불가. |
| 25 | `more`, `remove`, `restore` | `setup-menu`에서 문제 해결은 강제 재설치, 제거는 `remove`, 원본 복원은 `restore`다. 후자 둘은 각각 확인 후 실행한다. 미설치 시 제거 불가, 백업이 없으면 복원 불가, 실행 중 모두 잠긴다. | 버튼 끝에 정렬한 메뉴(간격 8), 기본 대화상자에 취소와 위험 동작. 확인 중 잠금. API와 `src-tauri/src/engine.rs`의 허용 작업 검사. 메뉴별 전용 UI 테스트 없음. |

`state/installation/installation-queries.ts`에서 `status`는 선택 경로별 15초 동안 유효하고 오류 시 1회 재시도한다. 게임 감지 후에는 `game_running`만 2초마다 확인한다. 실행이 끝나면 상태를 다시 읽어 게임에서 바꾼 모드까지 반영한다. 저장된 계정을 적용하는 조건은 [저장 데이터](storage.md)에 있다.

### Steam 흐름과 사이드바

`components/installation/launch-dialogs.tsx`, `hooks/installation/use-umm-update.ts`, `state/installation/umm-update-store.ts`, `models/installation/launch-option.ts`가 안내와 관리 화면에 공통이다. 플랫폼 링크는 `open_system_link`의 정해진 대상만 쓴다. 아래 작업은 제품 동작을 기술한 것이며 캡처에서는 모의 API만 호출했다.

| 번호 | 상태 | 분기와 동작 | 배치와 검증 |
|---|---|---|---|
| 26 | `accounts`, `selected` | `AccountDialog`. 이전 선택 → 최근 계정 → 첫 항목 순으로 표시한다. 확인하면 경로와 ID 저장 후 `status(accountId)` 재조회. 이미 설정된 계정이면 불필요한 종료를 피한다. 취소 또는 직접 붙여넣기 가능. | 너비 560, 라디오 행 최소 56, 사진 36 또는 첫 글자, 로그인명과 최근·플레이 여부. 여정의 자동 감지 계정 유지·선택 직후 갱신. |
| 26 | `quit` | `SteamQuitDialog`. `steam_running` 확인이 4초를 넘거나 실패하면 실행 중으로 간주한다. 기존 값과 적용 값을 다시 읽어 비교하고 사용자 옵션 보존 여부를 표시한다. 취소 또는 종료 동의. | 너비 560, 다운로드·친구·게임 영향 3행, 옵션 비교와 작업별 확인 버튼. 여정의 Steam 종료·재시작, `launch-option.test.ts`. |
| 27 | `quit`, `install`, `relaunch`, `complete` | `GameSetupCard/LaunchSteps`. 동의 후 `steam_exit` → 1초마다 최대 30초 확인 → `install` 또는 `setlaunchoption` → `steam_open`. 앱이 종료시켰으면 실패해도 Steam을 다시 연다. 종료 대기 취소 뒤 늦게 닫혀도 복귀시킨다. 다시 시작 여부는 최대 30초간 비동기 확인한다. | 카드의 세 상태 행을 완료·현재·대기로 교체한다. 페이지 성공은 65 형식 알림. 여정의 정상·취소 후 복귀. |
| 28 | `still-open`, `skipped` | `SteamStillOpenDialog`. 종료 시간 초과 후 닫기, 붙여넣기, 재시도. 직접 진행은 설치 시 `launchOption=false`, 옵션만 처리할 때는 즉시 수동 안내다. | 단계와 변경 여부, 하단 3개 동작. 여정의 취소·수동 안내. 전체 타임아웃의 실기기 검증 없음. |
| 29 | `steam-account-ambiguous`, `steam-account-missing`, `steam-config-unreadable`, `steam-config-unwritable`, `steam-not-found`, `steam-option-conflict`, `kept` | `ManualOptionDialog`. 원인에 따라 안내를 바꾸고 기존 옵션 보존 또는 충돌·교체를 경고한다. 실행 문자열 복사, Steam 미발견 시 게임 재선택, 완료 시 `status` 다시 조회. 05에서는 계속과 닫기를 구분한다. | 너비 560의 단계 목록 안에 복사 칸, 아래에 적용 후 실행 안내. 여정의 다른 로더 충돌·수동 안내와 `launch-option.test.ts`. |
| 30 | `popover-missing`, `popover-unknown`, `dialog-missing`, `dialog-unknown` | `GameLaunchButton`, `NoOptionDialog`. UMM 설치와 Steam 감지 시 노출한다. 어셈블리 패치 없이 옵션이 없거나 미확인이면 경고 줄은 설명 팝오버, 실행 버튼은 별도 확인창을 연다. 그대로 실행 또는 옵션 추가 후 실행. | 팝오버는 오른쪽 18px, 끝 정렬, 너비 260. 사이드바가 움직이지 않는다. 여정의 누락·미확인·추가 후 실행. |
| 31 | `steam`, `starting`, `running`, `failed` | `hooks/installation/use-game-launch.ts`, `state/installation/game-launch-store.ts`. `steam_run` 요청 후 Steam 시작 중이면 2초마다 확인, 감지 10초 뒤 아직 게임 미실행이면 한 번 더 요청한다. 60초 경과 시 최종 확인 후 실패를 알린다. 실패는 닫기/재시도. | 버튼 상태 `ready/noOption/steam/starting/running/busy/locked`. 실행 중에는 막대 아이콘, 진행 중 회전 표시. 31-running과 22-running은 같은 화면이다. 여정의 사이드바 시작·실행 상태 추적. |

`src-tauri/src/lib.rs`의 `system_link`는 검증, 종료, 재시작, 게임 실행에 각각 `steam://validate/977950`, `steam://exit`, `steam://open/main`, `steam://rungameid/977950`을 매핑한다. Linux Flatpak은 게임 경로로 클라이언트를 결정한다. 옵션 추가 뒤 바로 실행할 때는 Steam 홈을 먼저 열지 않고 게임 요청만 보낸다. 네이티브 매핑은 `opens_only_the_named_system_links`와 `sends_steam_actions_for_flatpak_games_to_flatpak_steam`에서 검사한다.

### 32번 실패 안내

`components/installation/{umm-update,failure-guide}.tsx`, `models/installation/umm-update-failure.ts`의 `guideFor`가 공통이다. 페이지에서 실패하면 즉시 대화상자를 열고, 토스트에서 실패하면 33의 해결 버튼을 기다린다. 설치·복구의 `install` 문맥과 앱 번들 이동의 `move` 문맥은 각 번역이 없으면 업데이트 문구를 사용한다. 아래 상태는 모두 `32-<상태>.png`다.

상단 제목·원인과 하단 닫기·동작 버튼은 고정한다. 가운데 단계·복원 상태·접이식 상세만 스크롤한다. 기본 창 너비 560, 최소 창 너비 680, 최대 높이 528, 위아래 안쪽 여백 18이다. 공통 닫기 다음으로 아래 순서의 버튼을 배치하고 마지막을 기본 동작으로 한다.

| 상태 | 원인·단계 수 | 추가 동작과 결과 |
|---|---|---|
| `controlled-folder-access-windows` | 제어된 폴더 접근 4단계 | 재시도, `windows_security`로 Windows 보안의 허용 앱 화면 열기 |
| `access-denied-windows`, `install-guide` | Windows 접근 거부 2단계, 업데이트와 최초 설치 | 재시도, 관리자 권한 재시도. 권한 상승 상태를 유지한다. |
| `access-denied-macos`, `access-denied-linux` | OS별 접근 거부 2단계 | 재시도, `reveal_path`로 게임 루트 또는 실패 경로 표시 |
| `app-management-macos` | 앱 관리 권한 3단계 | `app_management`로 macOS 개인정보 보호의 앱 관리 화면 열기 |
| `file-in-use-windows`, `disk-full-windows` | 파일 사용 중 또는 디스크 부족 각 2단계 | 재시도. 드라이브·여유·필요량이 모두 있으면 KB/MB/GB 단위로 표시한다. |
| `game-not-found-windows` | 게임 미발견 2단계 | 재시도, 실패 초기화 후 게임 재선택 |
| `game-files-invalid-windows` | 게임 파일 이상 3단계 | 재시도, `steam_verify` |
| `app-files-missing-windows` | 앱/엔진 파일 누락 2단계 | [최신 릴리스](https://github.com/KGH1113/ADOFAIModManager/releases/latest) 열기 |
| `launch-unverified-windows` | 실행 확인 불가 3단계 | 재시도 |
| `steam-running-windows`, `steam-running-linux` | Steam 실행 중 2단계, 기본과 Linux 문구 | 재시도. 28의 종료 대기 시간 초과와 별도 오류다. |
| `loader-conflict-windows` | 다른 로더 충돌 3단계 | 충돌 파일명 표시, 재시도, 게임 폴더 열기 |
| `engine-timeout-windows` | 엔진 시간 초과 2단계 | 재시도, 실패 초기화 후 `status` 새로 고침 |
| `elevation-cancelled-windows` | 관리자 승인 취소 1단계 | 재시도, 권한 상승 재시도 |
| `unknown-windows` | 기타 2단계 | 상세 복사, [문제 신고 페이지](https://github.com/KGH1113/ADOFAIModManager/issues/new) 열기, 재시도 |
| `game-running-windows` | 엔진이 뒤늦게 게임 실행을 감지 | 안내창 없이 실행 상태로 바꾸고 종료까지 변경 버튼을 잠근다. 자동 재시도하지 않는다. |
| `details` | 상세 펼침 | 코드·작업·파일·메시지·환경·시각을 복사하거나 닫고 로그로 이동한다. 복사 실패 시 상세를 펼친다. |

`rolledBack`의 참/거짓/미지정은 각각 복원됨/일부 변경/변경 없음이다. 응답하지 않은 엔진은 상태 불명이다. 실패 상태에 따라 체크 또는 경고 아이콘을 쓴다. `umm-update-failure.test.ts`에서 코드·OS별 마지막 동작·용량·번역을 검사한다. 여정은 즉시 안내, 오류 상세, Windows 권한 상승, 실행 중 잠금, 이동 실패를 검증한다.

### 33번 UMM 토스트

`components/installation/umm-update.tsx`의 `UmmUpdateHost/UmmUpdateToast`는 설치 페이지와 안내에서는 제안을 숨긴다. 그 밖의 페이지에서 설치본이 있을 때만 표시한다. `state/installation/umm-update-store.ts`와 여정의 제안·탭 이동·시작·실행 중 잠금·실패 상세가 기준이다.

| 상태 | 표시와 선택 |
|---|---|
| `offer`, `running` | 구버전, 새 버전, 이번 실행에서 미루기와 업데이트. 게임 실행 중에는 종료 안내와 비활성 버튼. |
| `option`, `kept` | 옵션만 누락되었거나 구 패치를 유지한 상태다. 나중에 또는 추가/수동 안내. 패치 유지 시 전체 업데이트 제안보다 우선한다. |
| `updating`, `done` | 진행 중 동작을 잠그고 완료 시 버전 또는 Steam 안내를 표시한다. 완료 시점에 포커스가 없으면 복귀 후 4.5초 동안 유지한다. |
| `failed` | 해결은 32를 열고 닫기는 이번 실행의 제안을 숨긴다. 토스트에서 연 상세만 닫으면 실패 토스트가 남는다. |

## 모드와 ZIP 가져오기

`pages/mods/mods-page.tsx`, `components/mods/{mod-row,app-mods}.tsx`, `hooks/mods/{use-mod-import,use-mod-updates,use-app-mods}.ts`, `api/mods/create-mods-api.ts`가 담당한다. `components/feedback/global-feedback.tsx`의 ZIP 확인은 다른 탭에서도 같은 대화상자를 쓴다. 헤더와 아래 드롭 안내(높이 48)는 고정이다. 목록 영역 912×577 → 692×387만 스크롤한다. 행은 최소 76, 아이콘 38, 간격 14다.

| 번호 | 상태 | 사용자 동작과 결과 | 배치와 검증 |
|---|---|---|---|
| 40 | `empty` | 빈 화면에서 모드 찾기 → 50. 게임이 감지되고 실행 중이 아니면 추가 버튼으로 ZIP 하나를 선택한다. | 중앙 `shared/ui/empty-state.tsx`와 상단 동작. 여정의 빈 모드·가져오기. |
| 40 | `import`, `replace`, `success` | `inspectmod`가 새 설치/교체를 판정한다. 확인은 검사 시점의 게임과 ZIP 경로 또는 다운로드 토큰으로 `installmod`를 실행해 설치 상태를 갱신한다. 취소·성공·검사 실패 시 토큰을 폐기한다. | 너비 480에 이름·ID·버전·대상 경로를 묶고 취소와 설치를 표시한다. 성공은 하단 알림. API와 여정의 취소·경로 변경. |
| 41 | `list`, `running`, `more`, `remove` | 체크박스 → `setmodenabled(modId,enabled)`. 메뉴 → 새로 고침 또는 `reveal_path(modsPath)`. 휴지통은 확인 뒤 `removemod(path)`로 영구 삭제한다. 실행 중에는 변경할 수 없다. | 활성/비활성 색상, 의존성 누락, 우측 삭제 자리 유지. 목록 관리 메뉴와 위험 동작 확인창은 공통 규칙. `models/mods/mod-updates.test.ts`는 비활성 감지 검증, 삭제 확인 전용 테스트 없음. |
| 42 | `updates`, `unknown`, `failure` | 업데이트 확인은 수동 `catalog_fetch`다. 기존 캐시가 있으면 바로 비교한다. 설치 ID 별칭 → 유일한 프로젝트 URL → 정규화된 ID/이름 순으로 매칭한다. 최신·업데이트 가능·비교 불가·미등록을 구분한다. 실패 시 다시 확인 가능하다. | 제목 아래 수량과 행별 상태, 조회 실패는 목록 위 경고. `mod-updates.test.ts`의 별칭·중복·유니코드·버전 순서, 여정의 재시도. |
| 42 | `download`, `confirm` | 업데이트 버튼 → `download_mod` → `inspectmod`. ID가 다르거나 버전이 엄격히 증가하지 않으면 폐기하고 오류를 표시한다. 통과하면 40의 확인창을 연다. | 진행 중 취소 버튼은 헤더에 있다. 여정의 업데이트 확인·불일치 취소. 모의 목록에 주입한 항목은 검사 내부 목록과 달라 42에서는 신규 설치 설명이 나올 수 있다. 교체 문구는 40-replace를 기준으로 한다. |
| 43 | `offer`, `running`, `empty`, `mixed` | `AppModsToast`와 `ModsPage`. macOS 앱 안에 모드가 있으면 다른 페이지는 하단 이동 제안, 모드 페이지는 빈 목록의 이동 버튼 또는 설치 수 옆 링크로 안내한다. 제안 미루기는 이번 실행만 적용한다. | 상위 토스트가 끝날 때까지 대기한다. 여정의 빈 목록·혼합·UMM 우선순위. |
| 43 | `confirm`, `running-confirm` | `AppModsDialog`에서 이동 목록과 기존 항목 유지 여부를 확인한다. 실행 중에는 확인을 막는다. `moveappmods`는 앱 안의 Mods에서 게임 Mods로 옮기고 중복은 게임 쪽을 유지한다. | 너비 560, 본문 독립 스크롤, 28px 이니셜·버전·상태, 출발/목적 폴더 마지막 두 경로, 하단 동작 고정. 여정의 이동 확인. |
| 43 | `moving`, `done`, `failed`, `guide` | `state/mods/app-mods-store.ts`. 이동 중 잠금, 완료 수와 기존 유지 수를 구분한다. 전부 중복일 때는 유지 전용 문구다. 부분 실패는 이동한 항목을 되돌리지 않고 상태를 재조회한다. 해결은 32의 이동 문맥으로 연결한다. | 완료 토스트는 포커스 후 4.5초. 실패는 해결과 닫기. 여정의 macOS 이동 차단과 남은 수. |

파일 연결은 `take_open_files`로 대기열을 꺼내고 `open-mod-files` 이벤트마다 다시 읽는다. 드롭에서는 대소문자 구분 없이 ZIP만 받는다. 여러 파일은 한 건씩 검사·확인하며 게임 경로가 없으면 설치 탭으로 이동하고 대기한다. `shared/clients/tauri-client.ts`와 `use-mod-import.ts`가 기준이다. 별도 드롭 화면은 없다.

## TUF 카탈로그

`pages/catalog/catalog-page.tsx`는 관리 화면에서 지연 로드한다. 공통 소스는 `components/catalog/{catalog-card,catalog-detail,mod-description}.tsx`, `hooks/catalog/use-catalog.ts`, `state/catalog/catalog-queries.ts`, `models/catalog/catalog-model.ts`, `api/catalog/create-catalog-api.ts`다. 목록과 상세는 각각 5분간 캐시하고 조회 실패 시 한 번 더 요청한다.

| 번호 | 상태 | 사용자 동작과 결과 | 배치와 검증 |
|---|---|---|---|
| 50 | `list`, `scroll`, `search`, `empty` | `catalog_fetch` 결과의 이름·제작자·설명을 검색한다. 숨김 항목 제외, 검색 지우기 또는 필터 초기화. 카드 제목과 자세히 → 51. 목록 새로 고침은 재조회한다. | 제목 아래 도구부터 결과·카드까지 함께 스크롤한다. 스크롤 영역 912×625 → 692×421. `catalog-model.test.ts`, `catalog-page.test.tsx`의 검색과 표시 범위. |
| 50 | `sort`, `tags` | 최신순·오래된순·다운로드·좋아요·이름 순과 단일 태그를 조합한다. 고정 항목은 항상 먼저 표시하고 태그는 ID 중복 제거 후 이름순이다. | 최소 창에서도 검색 가변 열, 정렬 164, 태그 150, 간격 12 한 행. 선택 목록은 공통 `Select`. `catalog-page.test.tsx`의 필터 유지와 정렬. |
| 50 | `progress` | 카드 설치 → 최신 버전 `download_mod`. 이미 같은 버전이면 설치 완료로 잠근다. `cancel_download(requestId)`로 취소한다. | 버튼 회전 표시와 하단 독립 진행 행에 이름·취소 표시. 백분율은 없다. `catalog-page.test.tsx`, API. |
| 51 | `detail`, `versions`, `historical` | `catalog_details(slug)` 후 선택 ID → 최신 버전 → 첫 버전 순으로 선택한다. 버전별 날짜와 릴리스 노트를 바꾼다. 프로젝트·출처·설명 링크는 `open_external`이다. 뒤로 가면 목록 위치, 필터와 표시 개수를 유지하고 해당 제목에 포커스를 돌린다. | 상단 뒤로 영역 높이 91 → 79, 아이콘 64. 설명 스크롤 548×415 → 396×259, 우측 패널 너비 280 → 240. 최소 창은 열 간격 16, 패널도 독립 스크롤. `catalog-page.test.tsx`, `catalog-model.test.ts`. |
| 51 | `progress`, `confirm` | 선택한 과거 버전의 URL로 다운로드 → 40의 검사·확인. 취소는 해당 요청만 중단한다. | 하단 진행 행은 설명과 별개다. `catalog-page.test.tsx`의 과거 버전 확인과 API의 버전별 다운로드. |
| 52 | `list-hold`, `list-error` | 로딩 중에는 카드 골격 6개, 실패는 재시도 버튼을 표시한다. 검색 결과가 없으면 50-empty다. | 같은 3열 그리드 또는 중앙 빈 상태. API의 TUF 조회 실패와 `catalog-model.test.ts`의 메타데이터 검사. |
| 52 | `detail-hold`, `detail-error`, `detail-empty` | 상세 조회 전에는 목록 요약을 먼저 보여준다. 버전 이력 실패 시 해당 상세만 재시도한다. 버전이 비어 있으면 설치 동작 대신 안내한다. | 버전 영역만 변경. `catalog-page.test.tsx`의 이력 재시도, `catalog-model.test.ts`의 최신 버전 대체. |
| 52 | `detail-installed`, `detail-missing`, `detail-running` | 같은 버전, 게임 미감지, 실행 중, 다운로드 URL 부재, 잠금 상태는 설치 불가다. 다른 과거 버전 선택은 가능하다. | 설치 버튼 바로 아래 차단 이유. `catalog-page.test.tsx`의 기존 설치 감지와 버전별 잠금. |

**목록 크기와 상세 본문** 두 창 모두 3열, 간격 14, 카드 안쪽 16이다. 카드 너비 약 276 → 203이다. 컨테이너 너비 210 이하에서 이름을 아이콘 아래로 옮기고 짧은 버튼 문구를 쓴다. 처음 18개, 끝에서 400px 이내 접근 시 18개씩 더 그린다. 필터·새로 고침은 첫 묶음과 스크롤 최상단으로 돌아간다. 샘플은 11개라 추가 묶음은 테스트로 확인한다. 이미지 오류 시 이니셜을 쓴다. 상세 설명은 GFM, HTML 생략, 이미지 대체 텍스트, Discord 표기 정리, `secureUrl`을 거친 링크만 허용한다.

## 로그, 설정, 앱 업데이트와 공통 피드백

| 번호 | 상태 | 소스, 사용자 동작과 결과 | 배치와 검증 |
|---|---|---|---|
| 60 | `game`, `umm` | `pages/logs/logs-page.tsx`, `hooks/logs/use-logs.ts`. 게임 로그는 `gamelog` 30줄, UMM은 `logtail` 400줄이다. 종류별 조회, 새로 고침, `reveal_path`로 로그 경로 표시. | 제목 우측 분할 버튼과 도구 행 고정, `pre`만 양방향 스크롤. 856×529 → 644×355, 안쪽 20, 고정폭 12px/1.8. 전용 UI 테스트 없음. |
| 60 | `hold`, `empty`, `error` | 경로가 있을 때만 조회한다. 조회 중·파일 없음·실패를 구분한다. 실패 재시도 1회. 파일 부재 시 폴더 버튼을 끈다. | `shared/ui/empty-state.tsx`의 아이콘·제목·게임 안내. 전용 테스트 없음. |
| 61 | `settings`, `language` | `components/settings/settings-dialog.tsx`. 설정 버튼 또는 단축키로 열고 제목에 포커스한다. 언어 선택은 즉시 반영한다. 안내 다시 보기는 설정을 닫고 01로 초기화한다. | 중앙 520×532 → 520×456, 최소 창 안쪽 22, 행 여백 14. 하단 앱 버전과 업데이트 제어. 여정의 열기·키보드 선택·재실행, 언어. |
| 61 | `auto-off`, `unchecked`, `checking` | 자동 업데이트 끄기, 끈 상태에서 재실행해 확인 전 표시, 수동 확인 진행. 다시 켜면 최근 확인이 없을 때 즉시 확인한다. | 토글은 두 번째 행. 하단 상태와 수동 버튼은 같은 위치다. 여정과 `update-provider.test.tsx`. |
| 62 | `hold`, `download`, `installing` | `components/updates/update-provider.tsx`. `check_app_update` → `download_app_update` → 동의 후 `install_app_update`. 확인·다운로드 동안 나중에를 누르면 앱을 열고 진행 중인 결과를 배너에 넘긴다. 설치 중은 차단을 유지한다. | 전체 화면 가운데 64px 아이콘·앱명·상태. 설치할 때만 미루기 버튼을 숨긴다. `state/updates/update-controller.test.ts`, `update-provider.test.tsx`, API. |
| 62 | `ready`, `notes`, `linux` | 시작 시 다운로드가 끝나면 동의창을 띄운다. 릴리스 노트 펼침, deb/rpm 관리자 안내, 나중에 또는 설치 후 재시작. 닫기는 미루기와 같다. | 차단 화면 위 기본 대화상자. 노트가 없으면 접이식 영역도 생략한다. `update-provider.test.tsx`의 패키지 승인과 미루기. |
| 62 | `error` | 업데이트가 발견됐으나 다운로드·검증 실패 시 앱을 열고 재시도를 제공한다. | 우상단 배너. `update-controller.test.ts`의 실패 후 재시도. |
| 63 | `downloading`, `ready`, `settings` | 미룬 다운로드나 백그라운드 업데이트는 받은 뒤에도 승인 전까지 설치하지 않는다. 설정에서도 노트와 재시작 버튼을 제공한다. | 배너 위 44, 오른쪽 24, 최대 너비 W−48. `update-provider.test.tsx`의 보류·잠금. |
| 63 | `check-error`, `retry` | 확인 자체의 실패는 설정에서만 표시한다. 설치 실패 시 작업 잠금을 풀고 내려받은 파일로 다시 시도한다. | 설정 아래쪽의 상태/버튼 또는 재시작 배너. `update-controller.test.ts`의 시작 실패·재다운로드 방지. |
| 64 | `appimage`, `settings` | `components/updates/appimage-migration.tsx`. AppImage에서만 마지막 버전 0.2.6과 재설치를 알린다. `runtime_info.linuxPackage`에 따라 deb/rpm 또는 둘 다 안내하고 [최신 릴리스](https://github.com/KGH1113/ADOFAIModManager/releases/latest)를 연다. | 실행마다 대화상자, 닫은 뒤에도 설정에 안내. `appimage-migration.test.tsx`. |
| 65 | `choose-game`, `invalid-game`, `game-running`, `download-unavailable`, `details` | `components/feedback/global-feedback.tsx`. 알려진 네 오류는 각각 `error.choose_game`, `error.invalid_game`, `error.game_running`, `error.download_unavailable`로 안내한다. 그 외는 원문 상세가 열린 상태다. 닫으면 오류를 지운다. 취소 오류는 무시한다. | 너비 480의 공통 대화상자. 여정의 잘못된 업데이트 ZIP과 API의 검사 자료 부재. 모든 문구의 개별 UI 테스트는 없다. |
| 65 | `notice` | `OperationNotice`와 `state/operations/operations-store.ts`. 작업 완료 알림은 4.5초 뒤 사라지며 새 작업은 이전 알림을 지운다. | 안내에서는 화면 중앙 하단 22px 위에 고정, 관리 화면은 40-success처럼 상태 행에 둔다. 여정의 설치 완료. |

앱 업데이트 상태 머신은 `state/updates/update-controller.ts`에 있다. 자동 확인 간격은 30분, 전용 E2E 모드만 5초다. 포커스·온라인·다시 보임 이벤트도 같은 제한을 받는다. 확인 중 중복 요청을 막고 ZIP 가져오기, 대기열, 다운로드 또는 모드 작업이 있으면 설치를 보류한다. `src-tauri/src/updates.rs`는 디버그 빌드에서 실제 업데이트를 반환하지 않는다. 62~63은 모의 응답으로 재현했다.

## 전환, 동작과 미디어

`shared/motion/transitions.ts`의 스프링은 질량 1, 각주파수 ω=2π/응답시간, 강성 ω², 감쇠 2×감쇠비×ω다. `page`는 0.62초/0.9, `hover`는 0.44초/0.86, `pointer`는 0.45초/1, `welcome`은 1.1초/0.85다. 이는 스프링 계수이며 고정 재생 시간이 아니다. 별도 `opacity` 토큰은 220ms easeOut이다. 화면에서 실제로 연결된 전환을 먼저 비교한다.

| 위치와 정의 파일 | 재생 기준 |
|---|---|
| `app/app-root.tsx`, `components/layout/sidebar.tsx` | 기본 스프링과 선택 배경의 공유 레이아웃 이동은 350ms, bounce 0이다. `AnimatePresence initial=false`로 첫 마운트 전환을 생략한다. |
| `shared/motion/route-surface.tsx` | `page` 스프링, y 8→0→−6px. 불투명도 0→1→0, 큰 화면 교체 280ms, 관리 탭 교체 180ms. 나가는 화면은 inert 및 접근성 트리 제외. |
| `components/onboarding/cinematic-scene.tsx`, `index.css` | 진행 방향을 곱해 x 12→0→−8px와 불투명도를 220ms easeOut으로 전환한다. 동작 줄이기는 이동 없이 100ms. 진행 막대 배경은 180ms다. |
| 04의 `alpha-guide.tsx`, `index.css` | 단계 펼침 240ms ease, 화면 교차 페이드 280ms ease. 이미지 이동·확대와 강조 테두리의 좌표·크기 모두 620ms cubic-bezier(0.22,1,0.36,1)이다. 비표시 이미지도 다음에 가까운 초점에 미리 둔다. |
| 07·08의 `index.css`, `route-step.css` | 영상에 맞춘 단축키 색은 100ms ease. 경로 행 배경 150ms, 화살표 이동 150ms ease-out. |
| 10·12의 `finger-hands.tsx`, `index.css` | 손가락 누름 600ms, 복귀 800ms, cubic-bezier(0.16,1,0.3,1). 중간에 선택이 바뀌면 현재 자세에서 다시 시작한다. 강조는 강성 600, 감쇠 44, 질량 0.8. 키 호버 y−2, 대기 y+2, 150ms. 대기 점은 불투명도 0.45↔1을 950ms ease-in-out으로 왕복 반복한다. |
| 15·16의 `tuf-intro.tsx/.css`, `tuf-difficulty.tsx`, `recommendation-step.tsx` | 슬라이드는 앞 장이 나간 뒤 진입한다. 방향별 x 24→0→−16px와 페이드를 각각 180ms easeOut. 난이도 도장은 배율 0.95→1, 불투명도 0.5→1, 160ms. 컨트롤 호버 160~180ms. 두 추천 열은 x 8→0과 페이드 200ms easeOut. |
| 20~24의 `game-setup-card.tsx`, `index.css` | 긴 단일 행 호버 250ms 뒤 초과 폭만큼 왼쪽으로 이동한다. 시간은 초과 px/70초, 최소 1.2초·최대 6초, ease-in-out. 마우스가 나가면 원복한다. |
| 30·31의 `game-launch-button.tsx`, `index.css` | 배경·테두리 160ms ease. 활성 호버 때 아이콘 후광이 1.2초 ease-out 반복으로 70% 시점에 배율 1→1.7, 불투명도 0.6→0이 된다. 실행 중 막대 세 개는 고정 SVG다. |
| 31·33·43의 `umm-update.tsx`, `app-mods.tsx` | 토스트는 y 24→0과 불투명도 0→1, 320ms cubic-bezier(0.16,1,0.3,1). 퇴장은 불투명도만 240ms다. |
| 공통 `index.css` | 버튼·경험 카드 150ms, 카탈로그 카드 160ms ease, 메뉴 페이드 120ms ease-out, 모달·배경·일반 알림 페이드 150ms. 진행 아이콘은 Tailwind `animate-spin`이다. |
| `hooks/shared/use-page-active.ts`, `index.css` | 보임·포커스를 추적한다. 시스템 동작 줄이기에서는 CSS 애니메이션·전환 0.001ms, 반복 1회, 부드러운 스크롤 해제. Motion은 이동량 제거, TUF 전환 즉시 완료, 손가락은 즉시 목표값으로 이동한다. |

**손 렌더링**에 쓰는 파일은 `assets/hand/{hand-geometry.json,LICENSE.md}`, `models/onboarding/{hand-rig,key-bindings}.ts`, `components/onboarding/{hand-renderer.ts,finger-hands.tsx}`다. 양손 각각 손가락 5개와 측면을 포함한 강조 6개를 구분한다. `deformHand`로 변형한 위치·법선과 강조색 버퍼를 WebGL에서 원근 투영하고 깊이 검사와 음영을 적용한다. DPR은 최대 2다. 변경 시 한 프레임에 한 번 다시 그린다. WebGL 부재·컨텍스트 손실 시 같은 자세의 SVG 면(250×280)을 쓰고 복구되면 캔버스로 돌아간다. `hand-rig.test.ts`와 `jrp-keys-step.test.tsx`가 기하와 상호작용을 검증한다.

### 영상과 정지 자료

`components/onboarding/preview-video.tsx`가 `assets/onboarding/` 아래의 MP4를 음소거·인라인·자동 반복 재생한다. 창이 숨겨지면 일시정지하고 다시 보이면 재개한다. 단순 포커스 상실만으로 영상을 멈추지 않는다. 로드 실패 시 대체 안내를 보인다. `preview-video.test.tsx`가 재생과 동기화를 다룬다. 원본 스트림은 H.264 60fps이며 길이는 `ffprobe` 실측이다.

| 화면 | 파일 | 해상도 | 길이(초) |
|---|---|---|---|
| 07 | `modSettings.mp4` | 1920×1080 | 6.233 |
| 09 | `element/overlay.mp4`, `element/keys.mp4` | 1280×720 | 21.550, 40.800 |
| 09 | `element/chatter.mp4`, `element/settings.mp4` | 1280×720 | 2.400, 8.983 |
| 11·13 | `jrp.mp4`, `chatter.mp4` | 1920×1080 | 11.467, 2.050 |
| 16 | `tuf.mp4`, `tufLite.mp4` | 1920×1080 | 14.633, 15.083 |

- 07은 `setup-guides.tsx`에서 144프레임(2.4초)부터 재생·반복한다. 160프레임에 보조키, 177프레임에 기본 키도 함께 누르고 201프레임부터 해제한다. `requestVideoFrameCallback` 우선, 대체 수단은 `requestAnimationFrame`이다.
- 04는 `steam-properties.png`, `steam-versions.webp`, `steam-update.webp`를 `models/onboarding/alpha-guide.ts`의 초점·대상 사각형으로 자른다. 08은 `element/route-hero.webp`, 09·10은 `element/note-icon.png`, 09·14는 `effects/{before,after}.webp`와 `effect-comparison.css`를 공유한다.
- 15는 `tuf-{home,levels,leaderboard}.webp`, `tuf-icon.svg`, `adofai-community.png`, `tuf-difficulties/*.svg`를 쓴다. TUF 로고와 난이도 아이콘은 [원본 PNG](tuf-originals/)를 바탕으로 다시 그렸다. 등급별 원본 출처는 [sources.json](tuf-originals/tuf-difficulties/sources.json)에 있다.
- 00·62의 `/assets/app-icon.png` 원본은 저장소 루트의 `resources/AppIconMaster.png`다. 아이콘 매핑은 `shared/ui/icon.tsx`를 사용한다.

### 코드에는 있으나 0.3.2 경로에서 사용하지 않는 요소

- `shared/motion/use-scene-timeline.ts`는 GSAP 타임라인을 만들고 이전 것을 취소하며 비활성 시 중단한다. 이 훅을 호출하는 장면이 없고 구체적인 타임라인 길이나 이징을 지정하지 않는다. `staged-scene.tsx`도 부모 전환을 그대로 사용한다.
- `components/brand/orbital-artwork.tsx`는 SVG 200×200, 궤도 반경 49/66/83, 눈금 12, 궤적 18점, pair/ice/fire 변형이다. 초당 34.3774677° → 강조 시 60°, 강성 70·감쇠 18, 프레임 간격 상한 40ms다. 강조 시 바깥 레이어는 `hover` 스프링으로 18°·1.08배가 된다. 비활성·동작 줄이기에서는 위상 진행을 멈춘다. 실제 01과 03에는 이 그림이 없다.
- `components/brand/app-brand.tsx`, `components/onboarding/install-celebration.tsx`와 `components/installation/game-location.tsx`도 현재 페이지에서 렌더링하지 않는다. `game-location.test.tsx`는 독립 구성 요소 검사다. 설치 경로는 `GameSetupCard`의 `SlidingText`를 기준으로 본다. `preset/savepreset` API용 독립 화면도 없다.
