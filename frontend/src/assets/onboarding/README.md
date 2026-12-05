# 추천 모드 소개 영상

이 폴더에 다음 이름의 MP4 파일을 넣으면 해당 온보딩 화면에 자동으로 표시됩니다.

- tufLite.mp4 — TUFHelperLite
- tuf.mp4 — TUFHelper
- modSettings.mp4 — UMM 설치 후 Ctrl+F10 및 모드 개별 설정 가이드

## Element 소개 시안

`bun run frontend:dev`로 연 개발 주소에 아래 쿼리를 붙이면 같은 설치 단계에서 비교할 수 있습니다.

- `?preview=1&element=quick&lang=ko` — 짧은 소개와 게임 설정 단축키
- `?preview=1&element=tour&lang=ko` — 기본 화면. 원하는 기능을 고르고 실제 사진에서 게임의 버튼과 배치 동작을 연습합니다. `showcase`로 열어도 같은 화면이 나옵니다.
- `?preview=1&element=first-run&lang=ko` — 설치가 끝난 뒤의 화면. 얼불춤에서 설정을 열거나 ElementNote의 키 배치를 바꾸는 방법을 확인합니다. 설치 후 모드 목록에서도 가이드를 다시 열 수 있습니다.
- `?preview=1&element=studio&lang=ko` — 배경 효과 비교와 도형 너비를 포함한 상세 시안
- `?preview=1&element=explore&lang=ko` — 기능별 영상과 사용법
- `?preview=1&element=guide&lang=ko` — 게임 안에 키뷰어를 놓는 세 단계와 ElementNote 녹화

`element/`의 영상과 포스터는 Element의 `docs/media/showcase/`에 있는
`ElementNote.mp4`, `Overlay.mp4`, `Effects.mp4`에서 발췌했습니다.
채터 블로커 이미지는 Element의 한국어·영어 설정 화면 캡처입니다.

기본 화면의 `layout-intro.mp4`는 정확도를 추가하고 타일 위쪽으로 옮긴 뒤 실제 플레이에서 확인하는 8초 무음 영상입니다. `2026-11-29 00-46-31.mov`의 01:38.96–01:41.59, 01:48.84–01:51.50, 02:10.99–02:13.26에서 발췌했습니다.

`intro-deck/`과 `field-guide/`에는 실제 게임 설정, ElementNote 창과 키뷰어 화면을 담았습니다. 배치 연습은 원본 영상 01:49.55부터의 여덟 프레임을 사용하고, 사용자가 글자를 위로 끌면 그 위치에 해당하는 프레임을 보여 줍니다. 한국어와 영어 게임 화면을 제공하고 ElementNote의 출력 설정은 중국어 화면도 제공합니다.

상세 시안은 쇼케이스 편집본을 참고해 `2026-11-29 00-46-31.mov` 원본에서 발췌했습니다.

| 파일 | 원본 시각 | 내용 |
| --- | --- | --- |
| `effects-on.webp`, `effects-off.webp` | 04:01.45 / 03:48.60 | 같은 타일의 두 플레이. 원본 효과와 Remove All 적용 화면의 타일 위치를 맞춰 잘랐습니다. |
| `showcase.mp4` | 04:00.92–04:04.56 | 원래 배경 효과가 켜진 플레이 전체 화면 |
| `key-input.mp4` | 00:58.40–01:06.60 | 실제 키 입력과 길게 누른 시간 |
| `shape-story.mp4` | 01:57.00–02:01.00, 02:10.75–02:13.61 | 사각형 너비를 절대 정확도에 연결한 설정과 플레이 결과 |

## Steam 알파 버전 안내

`steam-properties.png`, `steam-versions.webp`, `steam-update.webp`는 UMM 설치 전 알파 버전
안내(선택 사항)에 사용하는 Steam 스크린샷입니다. 속성 열기 → 게임 버전 및 베타 → 코드 입력 →
alpha 선택 → 업데이트 순서로 표시합니다. 안내 화면은 스크린샷을 단계마다 확대·이동하고,
클릭할 위치만 남기고 나머지를 어둡게 처리합니다. 단계별 확대 영역과 강조 위치는
`src/models/onboarding/alpha-guide.ts`의 원본 픽셀 좌표로 관리하므로, 이미지를 바꾸면
좌표도 함께 맞춰야 합니다.

`steam-versions.webp`는 기존 `steam-alpha.png`(854×608)에서 손으로 그린 빨간 강조 박스를
주변 픽셀로 메워 지우고, 창 테두리 안쪽(840×599)만 남겨 모서리를 둥글게 처리한 무손실
WebP입니다. 강조 표시는 이미지에 굽지 않고 앱에서 브랜드 색으로 그립니다.

`steam-update.webp`는 사용자가 제공한 macOS Steam 라이브러리 스크린샷(3204×2130)에서
UPDATE 버튼 주변(790×505)만 잘라낸 WebP입니다. 계정 이름, 지갑, 친구 목록, 플레이 시간과
라이브러리의 다른 게임은 포함하지 않습니다.

파일이 없으면 영상 영역은 공란이며 네트워크 요청이나 재생 버튼이 생기지 않습니다.
H.264 MP4, 16:9 비율을 권장합니다. 파일 추가 후 앱을 다시 빌드하세요.
화면이 열리면 음소거 상태로 자동 재생하고 반복 재생합니다. 페이지가 숨겨지면
잠시 멈추고 다시 보이면 이어서 재생합니다. 재생 버튼과 하단 오버레이 바는 표시하지 않습니다.

현재 영상은 `/Users/kgh/Movies/adofai-mod-manager-showcase`의 원본 MOV에서
H.264 영상 스트림을 그대로 MP4로 옮겼습니다. 1920×1080 해상도와 60fps를
유지하며 자동재생에 필요 없는 오디오와 데이터 트랙은 제외했습니다.
추천 모드 소개에 쓰이는 원본은 `tufhelperlite.mov → tufLite.mp4`, `tufhelper.mov → tuf.mp4`입니다.

`modSettings.mp4`는 `2026-10-04 20-58-26.mp4`에서 오디오를 제외하고 H.264로
변환했습니다. `PreviewVideo`의 `startTime`으로 앞 144F(2.400초)를 건너뛰며,
반복 재생할 때도 같은 위치부터 시작합니다. 원본의 60fps 재생 시각을 기준으로
키캡은 160F에 Ctrl, 실제 UMM 메뉴가 열리는 177F에 F10을 누르고 201F에
함께 놓습니다. 화면에 보이는 재생 구간에서는 각각 약 0.267초, 0.550초,
0.950초입니다. 키캡은 타이머 대신 영상 프레임 시각을 따라갑니다.

## TUF 소개 스크린샷

다음 이미지는 2026-10-24에 TUF 공개 웹사이트의 실제 화면을 Chromium으로
캡처한 WebP 이미지입니다. 로그인하지 않은 영어 UI를 사용했습니다.

- `tuf-home.webp` — <https://tuforums.com/>. 첫 방문 안내를 닫은 1440×900 홈페이지입니다.
- `tuf-levels.webp` — <https://tuforums.com/levels>. Likes 내림차순으로 정렬하고
  Q Slider를 활성화한 뒤 정렬 설정 패널을 접었습니다. 일반 난이도 P1–U20 및
  Qq–UQ4 전체 범위를 포함하며, 검색 입력창, 두 난이도 슬라이더, 다운로드 버튼이
  있는 실제 레벨 두 행을 함께 보여 주도록 원본 화면을 1160×660 영역으로 캡처했습니다.
- `tuf-leaderboard.webp` — <https://tuforums.com/leaderboard>. Ranked Score 순의
  1440×900 플레이어 랭킹이며, 소개 화면에는 `Oct 24, 2026` 기준임을 표시합니다.

사이트 UI, 로고, 레벨 및 플레이어 이미지는 TUF와 각 원저작자의 자료입니다.
이미지는 사이트 소개를 위한 정적 캡처이며 현재 랭킹이나 실시간 데이터가 아닙니다.

## 커뮤니티와 자료실 아이콘

- `adofai-community.png` — 사용자가 제공한 ADOFAI Community Server 아이콘 원본.
  중앙 별에서 두 공 쪽으로 퍼지는 그림자는 `tuf-intro.css`에서 적용합니다.
- `tuf-icon.png` — 사용자가 제공한 `logo.RzD9CQJq.png` 원본 TUF 아이콘.
