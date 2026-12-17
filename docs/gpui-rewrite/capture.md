# macOS에서 GPUI 미리보기를 PNG로 저장하기

Mac이 잠겼거나 다른 앱이 창을 가려도 미리보기를 저장할 수 있다. 숨긴 GPUI 창에서 평소와 같은 `Store`를 오프라인으로 구성하고(장면은 `crates/amm-dev/src/scenes/`가 만든 `AppState`로 시작한다), 앱이 그린 장면만 별도 Metal 텍스처로 렌더링한다. 화면을 읽거나 창을 활성화하지 않는다. 창 제어 버튼까지 비교하려면 [일반 창 캡처 절차](architecture.md#macos-스크린샷)를 사용한다.

## 한 장 저장하기

저장소 루트에서 실행한다. macOS 로그인 세션, Metal, 프로젝트의 Rust 도구 체인과 Python 3.9 이상이 필요하다. 처음에는 일반 빌드로 Cargo 의존성을 준비한다. 캡처 스크립트 자체는 오프라인으로 빌드한다.

```sh
rtk cargo build --locked -p adofai-mod-manager
out="$PWD/output/gpui-screens"
rtk mkdir -p "$out"
profile=$(rtk mktemp -d "$out/profile.XXXXXX")
rtk printf '%s\n' '{"language":"en","welcomeSeen":true,"completed":true,"autoUpdate":false}' > "$profile/settings.json"

AMM_CONFIG_DIR="$profile" AMM_SIZE=1120x780 AMM_PREVIEW=mods:41-list \
  rtk python3 scripts/capture-gpui.py "$out/en/1120x780/41-list.png"

AMM_CONFIG_DIR="$profile" AMM_SIZE=900x560 AMM_PREVIEW=mods:60-umm \
  rtk python3 scripts/capture-gpui.py --lang ko "$out/ko/900x560/60-umm.png"

AMM_SIZE=900x560 AMM_PREVIEW=launch AMM_ONBOARDING=12-jrp-16k \
  rtk bun run capture --lang ko "$out/ko/900x560/12-jrp-16k.png"

rtk sips -g pixelWidth -g pixelHeight "$out/en/1120x780/41-list.png" "$out/ko/900x560/60-umm.png"
```

- `AMM_CONFIG_DIR`의 `settings.json`을 읽고 장면별 임시 프로필에 설정을 복사한다. 자동 업데이트를 끄며 원래 설정은 그대로 둔다. 프로필을 생략하면 온보딩을 마친 임시 프로필과 시스템 언어를 쓴다. `--lang ko`, `en`, `es`, `zh`, `system`으로 언어만 덮어쓸 수 있다.
- `AMM_PREVIEW`를 셸에 그대로 전달한다. 예를 들어 `installation:26-accounts`, `mods:41-list`, `mods:60-umm`, `50-list`, `61-settings`, `62-ready`를 쓴다. 현재 로그 장면은 모드 미리보기에서 준비하므로 `60-umm`도 된다. `amm-dev`가 장면으로 인식하지 않는 값은 창을 만들기 전에 거부한다. 이름은 `amm_dev::resolve`가 해석하고 `AMM_ONBOARDING`과 `AMM_UPDATE_PREVIEW`는 그 위에 얹는다. 각 페이지가 접두사만 검사하는 경우 장면 이름에 오타가 있으면 그 페이지의 기본 상태가 나올 수 있다.
- `AMM_SIZE`는 기본값 `1120x780` 또는 `900x560`이다. 화면 배율이 2배이면 논리 픽셀 크기로 축소한다. 실제 뷰포트가 요청한 크기와 다르면 오류로 종료한다.
- `AMM_CAPTURE_HOVER=x,y`로 첫 레이아웃 직후 창 왼쪽 위에서 논리 픽셀 단위로 마우스 이동을 한 번 보낸다. 시스템 포인터는 움직이지 않는다. 긴 경로의 끝을 보려면 `AMM_PREVIEW=installation:long-path AMM_SIZE=900x560 AMM_CAPTURE_HOVER=356,324 rtk bun run capture --delay-ms 6800 --lang ko "$out/path.png"`를 실행한다. 1120×780에서는 `356,400`을 쓴다.
- 이미지가 늦게 나타나면 `--delay-ms 700`처럼 대기 시간을 늘린다. 기본값은 300밀리초다. PNG 형식과 크기를 확인한 뒤 같은 이름의 결과 파일을 교체한다.

## 업데이트 알림과 페이지 조작 확인

디버그 미리보기에서 `AMM_UPDATE_PREVIEW`로 페이지를 유지한 채 앱 업데이트 상태를 겹쳐 볼 수 있다. `63-ready`는 나중에 업데이트를 선택한 뒤, `63-retry`는 설치 실패 뒤, `63-downloading`은 다운로드 중이다. 미리보기에는 실제 설치 파일이 없다.

```sh
rtk printf '%s\n' installation:22-installed 50-list mods:41-list mods:60-umm 61-settings > "$out/pages.txt"
for size in 1120x780 900x560; do
  AMM_SIZE="$size" AMM_UPDATE_PREVIEW=63-ready \
    rtk bun run capture --lang ko --batch "$out/pages.txt" "$out/ready/$size"
  AMM_SIZE="$size" AMM_UPDATE_PREVIEW=63-retry AMM_PREVIEW=mods:41-list \
    rtk bun run capture --lang ko "$out/ready/$size/41-error.png"
  AMM_SIZE="$size" AMM_UPDATE_PREVIEW=63-ready AMM_PREVIEW=launch AMM_ONBOARDING=01-welcome \
    rtk bun run capture --lang ko "$out/ready/$size/01-welcome.png"
done
```

알림은 오른쪽 위 제목 표시줄 28픽셀 안에 있어야 한다. `AMM_UPDATE_PREVIEW`를 빼고 캡처한 결과와 비교해 아래쪽 모드 도구 모음의 세 버튼과 온보딩 언어 버튼이 같은 자리에 보이는지 확인한다. 설정 대화 상자에서는 자체 업데이트 행에만 표시한다.

## 여러 장면을 한 번에 저장하기

위 예제의 `profile`과 `out` 변수를 그대로 사용한다. UTF-8 텍스트 파일 한 줄마다 미리보기 하나를 적는다. 빈 줄과 `#`으로 시작하는 줄은 건너뛴다.

```sh
rtk printf '%s\n' 'mods:40-import' 'mods:41-list' 'mods:42-updates' \
  'mods:43-guide' 'mods:60-game' 'mods:60-umm' 'installation:26-accounts' > "$out/scenes.txt"

AMM_CONFIG_DIR="$profile" AMM_SIZE=1120x780 \
  rtk python3 scripts/capture-gpui.py --batch "$out/scenes.txt" --lang en "$out/en/1120x780"
```

한 번 빌드하고 장면마다 새 프로세스를 실행한다. 출력 폴더에는 `40-import.png`, `41-list.png`, `60-umm.png`처럼 콜론 뒤의 이름으로 저장한다. 같은 목록에 출력 이름이 중복되면 시작 전에 중단한다. 도중에 오류가 나면 앞서 저장한 PNG는 남는다. [화면 목록](screens.md)의 원본과 같은 크기와 언어로 비교한다.

## 구현과 한계

- GPUI 0.2.2의 Metal 렌더러는 비공개다. `scripts/capture-gpui.py`가 Cargo 메타데이터에서 해당 버전을 찾고 `target/gpui-capture/`에 GPUI와 워크스페이스 매니페스트, 잠금 파일을 복사한다. 현재 작업 트리의 `crates/`와 `vendor/`가 있으면 연결한다. 루트의 업데이트 패치를 유지하고 캡처 빌드의 `cargo --config`로 GPUI만 복사본으로 바꾼다. 복사본에만 렌더 대상 변경을 적용하고 `scripts/gpui-capture/metal.rs`를 포함한다. 버전이나 적용 지점이 바뀌면 패치를 검토해야 한다.
- 창에서 장면을 직접 보려면 `AMM_PREVIEW=mods:41-list AMM_SIZE=900x560 cargo run -p amm-dev --bin preview`를 쓴다. 같은 장면 이름과 환경 변수를 받고 오프라인으로 실행한다(Effect를 실행하지 않고 게임 엔진·Steam 응답은 `amm-dev`가 흉내 낸다). 장면 없이 실행하면 일반 앱이 열린다. 일반 앱(`bun run dev`)은 `AMM_PREVIEW`를 읽지 않는다.
- 스크립트로 빌드한 macOS 디버그 도구 `crates/amm-dev/src/bin/capture.rs`(`cargo build -p amm-dev --bin capture`)만 사용한다. 저장소의 Cargo 설정과 레지스트리 원본은 바뀌지 않는다. `cargo build -p adofai-mod-manager --release`는 `amm-dev`를 빌드하지 않고(의존 목록에 없다) 원래 GPUI를 사용하며, 바이너리에 장면 코드가 들어가지 않는다. 일반 `cargo run -p amm-dev --bin capture`에는 텍스처 저장 경로가 없으므로 반드시 위 스크립트를 사용한다.
- Apple Silicon에서 검증했다. AppKit 창을 만들 수 있는 세션이 필요하다. macOS 창 제어 버튼, 창 그림자, 시스템 파일 선택기와 포인터는 PNG에 포함되지 않는다. 작은 글자와 아이콘의 선명도, 줄바꿈, 애니메이션 시점은 실제 창이나 브라우저 원본과 조금 다를 수 있다. 클릭, 키보드 포커스와 OS 대화상자는 별도로 확인한다.
