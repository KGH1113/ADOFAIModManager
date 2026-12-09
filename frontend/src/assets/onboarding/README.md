# 추천 모드 소개 영상

이 폴더에 다음 이름의 MP4 파일을 넣으면 해당 온보딩 화면에 자동으로 표시됩니다.

- jrp.mp4 — JipperResourcePack
- chatter.mp4 — Keyboard Chatter Blocker
- tufLite.mp4 — TUFHelperLite
- tuf.mp4 — TUFHelper
- modSettings.mp4 — UMM 설치 후 Ctrl+F10 및 모드 개별 설정 가이드

## 설치 방식 선택과 Element 소개

UMM 설치와 모드 메뉴 안내가 끝나면 추천 모드를 올인원(Element)과 JipperResourcePack 기반 중 어느 방식으로 설치할지 고릅니다. 이 화면에서는 설치하지 않습니다. 올인원은 Element 소개의 ‘설치하고 계속하기’로 설치하고, JipperResourcePack 기반은 JRP, Keyboard Chatter Blocker, Enhanced Effect Remover 화면마다 설치하거나 건너뜁니다.
`bun run frontend:dev`로 연 개발 주소에 `?preview=1&step=<단계>&lang=ko`를 붙이면 UMM이 설치된 mock 게임으로 그 단계를 바로 엽니다.
예: `step=route`, `step=element&route=element`, `step=effects&route=jrp`.

`element/`의 영상은 Element 소개의 각 항목에서 음소거로 자동 반복 재생합니다. 모두 오디오 없는 H.264 1280×720입니다.

| 파일 | 원본 | 내용 |
| --- | --- | --- |
| `overlay.mp4` | `~/Videos/A Dance of Fire and Ice/TUFReplay/_color=#00A2FF_R__color_/TUFReplay_2026-12-06_02-37-16.mp4` | 정확도와 진행 정보를 띄운 실제 플레이. 60fps, CRF 26 |
| `keys.mp4` | `~/Movies/2026-12-06 02-43-23.mov`(게임), `~/Movies/Recording 2026-12-06 at 02.46.37.mp4`(ElementNote) | 게임 화면 오른쪽에 ElementNote 창을 원본 크기(1080p 기준 1142×718, 폭의 약 60%)로 얹은 합성. 게임 시각 = ElementNote 시각 + 365F(6.083초). 필터 그래프는 `keyviewer/sync/composite-large.ffgraph` |
| `chatter.mp4` | `~/Movies/adofai-mod-manager-showcase/element-onboarding/chatter/chatter.mp4` | 한 번 누른 P가 41ms 뒤 한 번 더 들어올 때(매크로 `bounce.swift`), 채터 블로커를 끈 왼쪽에만 Early!! 판정이 더 나옵니다. 손 영상은 `kcb.mov`에서 가져왔고, 꺼짐·켜짐 표시는 앱이 언어별로 얹습니다. P 키와 노트 효과는 ElementNote를 처음 설치했을 때의 16K 기본 모양을 ElementNote의 키 컴포넌트와 노트 렌더러로 그려 넣었습니다. ElementNote의 P 카운터는 두 쪽 모두 2 → 4로 올라갑니다. |
| `settings.mp4` | `~/Movies/Recording 2026-12-06 at 02.57.47.mp4` | 왼쪽 Ctrl + F9로 Element 설정을 여는 화면. 창 제목 표시줄 28px을 잘라내고 2배속(약 9초)으로 만들었습니다. |
| `note-icon.png` | ElementNote 앱 아이콘 | ElementNote 항목의 설명 옆 아이콘 |
| `route-hero.webp` | `settings.mp4`의 원본 녹화 1.15초(창 제목 표시줄 28px 제외) | 설치 방식 화면의 올인원 카드 사진. 플레이 중 Element 설정이 막 열린 순간을 960×540으로 줄였습니다. |

`effects/before.webp`, `effects/after.webp`는 키뷰어·오버레이 모드를 모두 끈 얼불춤에서 `tuf-52`(MAXIMUM BLASTER)를 에디터 자동 플레이로 돌려 15번 타일을 지나는 같은 순간을 찍은 두 장입니다. after에는 Enhanced Effect Remover 1.7.0을 적용했습니다. JipperResourcePack 중심의 Enhanced Effect Remover 화면과 Element 소개의 ‘타일이 잘 보이게 하기’가 같은 비교 화면을 씁니다. 원본 PNG, EER 설정, 맞춤 방법은 `~/Movies/adofai-mod-manager-showcase/element-onboarding/eer/README.md`에 있습니다.

합성과 캡처의 과정과 증거 프레임은 `~/Movies/adofai-mod-manager-showcase/element-onboarding/`의 각 폴더에 있습니다.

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
원본 파일 대응은 `jrp.mov → jrp.mp4`, `kcb.mov → chatter.mp4`,
`tufhelperlite.mov → tufLite.mp4`, `tufhelper.mov → tuf.mp4`입니다.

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
