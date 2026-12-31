# GPUI 전환 결정 기록

네이티브 셸과 여섯 화면 모듈을 Rust 워크스페이스로 통합했다. 이전 웹뷰 소스는 `git show a700abd:<경로>`로 확인한다. 화면별 개발 방법은 [화면 개발 가이드](architecture.md)에 있다.

## 앱과 의존성

제품명은 ADOFAI Mod Manager, 실행 파일과 패키지 이름은 `adofai-mod-manager`, 앱 식별자는 `com.kgh.ADOFAIModManager`, 현재 버전은 0.3.2로 유지한다. Rust 2024 에디션, 최소 Rust 1.98, Cargo resolver 3을 사용한다. 루트 워크스페이스는 `crates/*`를 포함한다. 엔진 프로토콜 1과 .NET 10 프로젝트는 유지한다.

GPUI는 crates.io의 `gpui = "=0.2.2"`, 업데이트는 `gpui-updater = "=0.4.4"`로 고정했다. 이 조합은 프리릴리스 패키지 별칭 없이 앱과 업데이트 엔티티가 같은 `App`, `Context`, `Entity`를 사용한다. macOS에서 빌드 시 Metal 컴파일러를 실행할 수 없는 환경에서도 빌드할 수 있게 GPUI의 `runtime_shaders` 기능을 사용한다. 첫 실행 시 셰이더 컴파일 비용이 있으므로 릴리스 빌드에서도 시작 시간을 확인한다.

`rtk cargo tree -i gpui`에서 앱과 `amm-effects`, `gpui-updater`가 모두 `gpui v0.2.2`를 가리켰다. `rtk cargo tree -d`에 GPUI 중복이 없으며 루트 `Cargo.lock`에 `gpui` 항목이 하나다. 버전과 기능은 루트 워크스페이스의 공통 의존성에서 관리한다. Linux의 `xattr 0.2.3` 호환성을 위해 `rtk cargo update -p libc --precise 0.2.189`를 적용했고 잠금 파일을 함께 커밋했다.

별도 컴포넌트 크레이트 도입은 보류한다. 기존 CSS와 공통 컴포넌트를 옮기는 데 필요한 버튼, 카드, 대화상자, 선택 목록, 팝오버, 툴팁, 토스트, 스크롤 영역, 아이콘을 `amm-app/src/ui`에서 GPUI 기본 요소로 구성했다. `gpui-component`를 추후 검토할 때도 동일한 GPUI로 해석되는지와 라이선스를 먼저 확인한다.

직접 추가하는 Rust 의존성은 MIT 또는 Apache-2.0을 선택할 수 있는 패키지로 제한한다. Zed의 GPL `ui`, `theme`, `markdown`은 사용하지 않는다. `rtk cargo tree -p amm-effects --depth 1 --format '{p} {l}'` 및 `adofai-mod-manager`의 같은 명령으로 확인한다. 전이 의존성에는 `cbindgen`, `option-ext` 등 다른 라이선스도 포함된다. 따라서 전체 의존성에 두 라이선스만 존재한다는 보장은 할 수 없다. 배포 전 각 대상의 전이 의존성과 포함 자산의 고지 조건을 검토해야 한다.

### Linux 창과 입력 처리

2026-12-15에 [GPUI 0.2.2](../../vendor/gpui)를 루트 `[patch.crates-io]`로 연결했다. crates.io 원본 SHA-256은 `979b45cfa6ec723b6f42330915a1b3769b930d02b2d505f9697f8ca602bee707`이다. 원본의 Apache-2.0 라이선스, README, 빌드 스크립트, 리소스와 라이브러리 소스를 유지하고 배포에 쓰지 않는 예제와 별도 테스트 대상은 제외했다. 앱과 업데이터에서 같은 GPUI를 사용한다.

- **0.2.2 유지**. 로컬 소스 관리 비용이 생기지만 기존 플랫폼 API와 macOS 오프스크린 캡처를 유지할 수 있다. Wayland에서 키맵을 받기 전에 오는 보조 키·일반 키 이벤트만 건너뛴다. 키맵을 받은 뒤에는 기존 코드로 처리한다. 가상 키보드가 사라진 뒤에도 이 순서가 가능하다. [Zed 이슈 64660](https://github.com/zed-industries/zed/issues/64660)
- **0.3 계열 전환 보류**. [gpui-pre 0.3.16](https://crates.io/crates/gpui-pre/0.3.16)과 [gpui-updater-pre 0.4.4](https://crates.io/crates/gpui-updater-pre/0.4.4)를 비교했다. 플랫폼이 별도 패키지로 분리돼 창 생성과 캡처 도구를 함께 이식해야 한다. [gpui-pre-linux 0.3.16](https://crates.io/crates/gpui-pre-linux/0.3.16)에도 `Modifiers`와 `Key`에서 키맵을 곧바로 꺼내는 문제가 남아 있다.
- **마지막 창 닫기**. [Zed의 수정](https://github.com/zed-industries/zed/commit/d9ad6aff67e47de43abb270d22de75dd950f1b48)은 X11 상태를 빌린 범위 밖에서 닫기 콜백을 호출한다. AMM은 Linux에서 다음 이벤트 루프 차례에 열린 창이 없는지 다시 확인한 뒤 종료한다. 같은 이벤트 안에 실행될 수 있는 `App::defer`는 피한다.
- **X11 파일 드롭**. 외부 파일도 GPUI가 마우스 이동·버튼 해제 이벤트로 바꾼 뒤 좌표로 드롭 대상을 찾는다. 루트 요소의 `on_drop`도 이 판정을 거친다. [Zed의 좌표 수정](https://github.com/zed-industries/zed/commit/46375fbf64574f01dc08fd2d2998aa7bbb7f0377)을 반영해 Xdnd의 창 기준 물리 좌표를 배율로 나눈다. 모달이나 일반 마우스 이벤트를 가로채지 않는다.
- **X11 첫 화면**. Linux는 창을 바로 매핑하고 루트 뷰 생성 후 활성화한다. i3가 타일 크기를 그대로 돌려주면 같은 크기 조정을 반복하지 않는다. 첫 프레임에서 크기가 바뀌면 다음 프레임에서 한 번 더 그린다. 이 동작으로 격리된 i3에서는 10회 모두 정상 표시됐으나, Ubuntu의 X11 데스크톱에서는 AppImage가 첫 프레임 자체를 받지 못했다.
  - 앱 시작 중 XCB가 동기 요청의 응답을 읽으면서 `MapNotify`와 `Expose`도 내부 큐에 넣을 수 있다. 이때 소켓만 기다리면 포인터 입력 같은 다음 이벤트가 올 때까지 매핑 처리와 화면 갱신 타이머 시작이 지연된다. 진단 빌드에서 같은 2배 배율로 deb는 초기화 직후 매핑 이벤트를 처리했지만, AppImage는 약 6.7초 뒤 포인터 진입과 함께 처리했다. AppRun은 두 패키지에 공통인 실행 파일을 호출하며 별도 그래픽 라이브러리를 포함하지 않는다.
  - `vendor/gpui`의 `X11Client::run`에서 이벤트 루프가 처음 대기하기 직전에 XCB 큐를 한 번 처리한다. 진단 빌드에서 이 호출 안에 노출·매핑·포커스가 모두 처리됐고, 초기화 시점부터 약 24 ms 뒤 화면을 제출했다. 첫 프레임 요청을 기다릴 필요도, 별도 폴링 타이머를 유지할 필요도 없다.

수정판으로 옮길 때는 루트의 GPUI 패치 줄과 `vendor/gpui/`를 제거하고 잠금 파일을 갱신한다. `cargo tree -i gpui`로 버전이 하나인지 확인하고 X11 닫기·첫 화면·2배 드롭, Wayland 가상 키보드 분리, macOS 오프스크린 캡처를 다시 확인한다. 업데이터 본문 읽기 제한 패치는 별도로 관리한다.

### 이미지와 메모리 관리

게임 실행 여부는 활성 창에서 2초마다 확인한다. `StatusTick`과 `RunningChecked`는 매번 처리하되, 실행 요청이 없고 게임과 Steam의 실행 상태, 실행 실패 표시, 안내창이 그대로면 `Store`가 `cx.notify()`를 생략한다. 게임 시작 요청을 처리하는 동안에는 Steam 준비 단계와 시간 초과도 표시해야 하므로 갱신을 유지한다. Apple Silicon에서 설치 화면을 2초마다 다시 그리면 물리 메모리 사용량이 약 90 MiB씩 오르내렸다. 유휴 상태를 측정할 때는 같은 창 크기와 배율에서 입력 없이 여러 조회 주기 동안 프레임 수와 물리 메모리를 함께 확인한다.

GPUI의 `Window::drop_image`가 이미지 한 장을 해제할 때 Metal, DirectX, Blade 모두 해당 키를 삭제하고 `etagere`에 타일을 반납한다. 다른 이미지가 같은 텍스처를 쓰고 있으면 텍스처는 유지한다. 기존 Metal 구현은 마지막 타일을 지울 때만 키를 삭제해 먼저 해제한 이미지의 키가 계속 쌓였다. GPUI를 교체할 때는 같은 텍스처를 공유하는 두 이미지 중 하나를 지우고 다시 추가한 뒤 나머지 이미지도 정상적으로 표시되는지 확인한다.

카탈로그는 GPUI `ListState`로 행 높이를 재고 화면 주변의 카드만 만든다. 썸네일은 보이는 카드 주변 한 묶음(기본 18개)과 열린 상세 화면에 필요한 것만 보관한다. 다운로드부터 디코딩까지 진행 중인 요청은 최대 4개이고 원본을 동시에 디코딩하는 작업은 최대 2개다. 스크롤 범위를 벗어난 요청은 취소하고 같은 주소를 다시 요청해도 예전 결과가 들어오지 않도록 요청 번호를 확인한다.

가이드의 정지 이미지는 각 단계의 전환 효과가 끝날 때 해제한다. 영상은 GPU가 직전 장면을 읽는 동안 한 프레임 더 타일을 유지한다. 이때 CPU 쪽 픽셀은 놓아주고 이미지 ID만 보관했다가 `Window::drop_image_frame`으로 타일을 반납한다. 새 컬러 텍스처에 같은 크기의 타일 두 장을 넣을 수 없을 때(가로와 세로가 모두 512픽셀 초과) Metal, DirectX, Blade 모두 타일 크기에 맞춰 할당한다. 1280×720 영상 한 장에 1280×1024 텍스처를 만들던 여백이 사라진다.

가이드가 닫히면 마지막 영상의 수신 채널과 화면에 그린 프레임도 정리한다. Windows에서는 이때 한 번 힙의 빈 페이지 반환을 요청한다.

Apple Silicon에서 가이드 영상을 닫은 뒤 Rust가 보유한 메모리가 약 3 MiB로 줄어도 `vmmap -summary`의 빈 malloc 영역에 약 98 MiB가 남았다. macOS 실행 파일은 512 KiB 이상이고 정렬이 4 KiB 이하인 Rust 할당에 익명 매핑을 사용해 해제 시 즉시 페이지를 반환한다. 이 정책은 영상 외의 큰 버퍼에도 적용된다. 변경 시에는 영상 두 개가 동시에 재생되는 TUF 단계와 설치 화면을 반복해서 오가며 재생 속도와 설치 화면 복귀 후 물리 메모리 사용량을 함께 비교한다.

## 온보딩 영상

안내의 영상은 v0.3.2의 60 fps H.264 원본에서 다시 인코딩한 AV1(IVF)이다. 8 fps WebP로는 끊겨 보였다. 인코딩 명령은 `packaging/encode-onboarding-clips.sh`(ffmpeg `libsvtav1`, 1280×720, 60 fps, CRF 25, preset 4)이고 `<이름>.ivf`와 `<이름>.still.webp`(대체 정지 이미지)를 `assets/onboarding/`에 쓴다.

- **디코더**: `rav1d = "=1.1.0"`(BSD-2-Clause, dav1d의 Rust 포트)과 YUV→BGRA 변환용 `yuv`(BSD-3-Clause OR Apache-2.0). 위의 "MIT 또는 Apache-2.0을 고를 수 있는 패키지" 규칙의 예외는 rav1d(BSD-2-Clause)와 그 의존성 `to_method`(CC0-1.0)이다. 라이선스 전문은 `resources/ThirdPartyNotices/`에 있다. crates.io의 rav1d 1.1.0 패키지는 `*.h`를 빼서 aarch64 어셈블리가 포함하는 `src/arm/asm-offsets.h`가 없다. v1.1.0 태그의 그 파일을 `vendor/rav1d-arm-header/`에 두고 `.cargo/config.toml`의 `[env] CPATH`로 C 컴파일러가 찾게 했다. 그 결과 Apple Silicon에서 720p60 한 프레임이 Rust 구현 약 6.6 ms에서 NEON 어셈블리 1.6 ms(코어 하나)로 줄었다. x86_64는 같은 크레이트의 x86 어셈블리를 쓰며 `nasm`이 필요하고 CI가 설치한다.
- **재생**은 `views/onboarding/stream.rs`의 배경 스레드가 맡는다. rav1d는 한 프레임 안에서 스레드 두 개까지 쓰고 동시에 여러 프레임을 풀지 않는다. 디코더는 `sync_channel(0)`에서 프레임을 넘길 때까지 기다리고, UI는 `try_recv`로 준비된 프레임만 받는다. 1280×720 BGRA 프레임은 한 장에 약 3.5 MiB다. 재생 중에는 영상마다 화면에 표시한 프레임, 다음 프레임, 디코더가 준비한 프레임까지 세 장을 유지한다. `modSettings`는 루프 지점(2.4 s)에 키프레임을 두고 거기서 디코딩을 시작한다.
- **프레임 속도 단계**: 인코더가 6단계 계층 예측 구조(`pred-struct=2:hierarchical-levels=5`)를 쓰므로 둘 중 하나씩의 프레임은 어디서도 참조하지 않는다. `av1::Thinner`가 프레임 헤더에서 `refresh_frame_flags == 0`인 보이는 인터 프레임을 읽어 그 OBU를 빼고 디코더에 넘기면 30 fps로 재생된다. 테스트가 세 가지를 확인한다: 건너뛴 프레임이 정말 참조되지 않았는지(나머지 프레임의 픽셀이 전체 디코딩과 같다), 대략 절반만 남는지, 건너뛴 뒤에도 디코딩이 이어지는지. `governor.rs`가 프레임당 비용(디코딩+변환+업로드)을 보고 60 → 30 fps → 정지 이미지로 내린다. 단계를 올리는 데는 3초 이상 여유가 필요하고 되풀이하면 올리지 않는다.
- **정지 이미지**: 디코딩 실패, 가장 낮은 단계도 못 따라갈 때, 동작 줄이기 설정일 때 보인다. 창이 가려지면 GPUI가 그리지 않으므로 디코딩이 채널에서 멈춘다(렌더 중에만 다음 프레임 요청과 깨우기를 건다).
- **측정과 시험**: `--features clip-stats`는 단계, 프레임당 디코딩·업로드 시간, 표시된 fps를 2초마다 stderr에 쓴다. `AMM_CLIP_LEVEL=full|half`로 단계를 고정하고 `AMM_CLIP_SLEEP_MS=n`으로 느린 디코더를 흉내 내며 `AMM_CLIP_LIVE=1`이면 오프라인 미리보기에서도 재생한다. 기능을 끄면 이 코드는 아무것도 하지 않는다. 오프라인 미리보기와 캡처는 영상 0.3초 지점(`modSettings`는 2.7초)의 한 프레임을 바로 디코딩해 보여 항상 같다.

## 데이터와 운영체제 경계

`amm-effects`는 UI에서 독립적으로 테스트할 수 있게 엔진 실행, TUF API, 모드 다운로드, Element Note, 설정 파일, 링크 정책과 앱 업데이트 설치를 담당하고, `amm-domain`은 설정 값, 번역과 창 크기 계산 같은 순수 규칙을 담당한다. `amm-app`은 네이티브 창, 파일 대화상자, 파일 열기 이벤트, 렌더링과 사용자 동작을 담당한다. Tokio는 프로세스 및 네트워크 I/O에 사용하며 GPUI의 엔티티 변경은 주 스레드에서 처리한다.

- `UMMInstallerEngine`을 앱 실행 파일 옆에 둔다. 개발 빌드에서는 `UMMPayload`도 옆에 두고 macOS 패키지에서는 `Contents/Resources`도 탐색한다. `packaging/prepare-desktop.mjs`와 `packaging/package-macos.mjs`가 공유하는 [엔진 빌드 모듈](../../packaging/desktop-engine.mjs)에서 엔진의 최소 macOS 버전이 Apple Silicon 14 또는 Intel 12를 초과하는지와 Harmony 페이로드를 검사한다.
- TUF 목록, 상세, 이미지 요청에는 `reqwest 0.12`와 rustls를 사용한다. `amm_effects::net::downloads::image`는 HTTPS를 검증하고 본문 크기를 8 MiB로 제한한다. 요청 제한 시간은 15초이고 일시적 오류는 최대 3회 시도한다. 카탈로그 화면은 받은 바이트를 GPUI 이미지로 디코딩하고 캐시한다. 압축 파일의 크기 제한과 별도로 이미지의 디코딩 크기와 캐시 용량도 화면 구현 시 제한한다. 마크다운 링크는 공통 HTTPS 검증을 거친다.
- ZIP 다운로드는 임시 파일을 소유하는 토큰으로 관리한다. 확인 대기와 엔진 실행은 서로 다른 상태다. 앱 교체 전에는 확인 대기를 검사하고 `Runtime::try_update`로 실행 중인 엔진 요청과 다운로드가 없는지도 확인한다.
- Linux에서 게임 실행을 요청하기 직전에 선택한 Steam 클라이언트의 `logs/console_log.txt` 끝 위치를 기록한다. 엔진이 Steam 실행 중·게임 미실행으로 응답할 때만 새로 추가된 마지막 64 KiB 이내에서 앱 ID 977950의 최신 `LaunchApp` 작업을 확인한다. 준비·다운로드 작업을 확인하면 URI를 다시 보내지 않고 마지막 확인 후 10초까지 기다린다. 기본 대기는 60초, 준비 작업의 상한은 5분이다. `DownloadingDepots` 동안에는 실행 버튼의 기존 ‘업데이트 중’ 부제목을 쓴다. `waiting for user response to …`가 보이면 실행 버튼 부제목에 Steam 확인 창 안내를 즉시 표시한다. 사용자가 응답할 때까지 기다린 시간은 제한 시간에서 제외하고, Steam이 다음 작업으로 넘어가면 남은 시간을 다시 센다. 로그가 없거나 형식을 모르면 기본 대기 규칙을 적용하며, 실행 성공은 계속 엔진 프로세스 검사로만 판단한다.
- 설정은 운영체제 설정 디렉터리 아래 앱 식별자별 JSON 한 파일로 저장한다. 첫 창 이전에 동기적으로 읽어 사용자 언어가 시작 업데이트 창에도 적용되게 한다. 새 파일이 없을 때만 `amm-effects`의 `storage::legacy`로 기존 설정과 Steam 계정을 읽는다. 설정을 복구하지 못하면 기존 UMM 설치 여부로 첫 안내 표시를 결정한다. [저장소별 이관 규칙](storage.md)을 따른다.
- 파일 대화상자는 `rfd`, 파일 전달은 프로필별 파일 잠금 및 임시 JSON의 원자적 교체를 사용한다. CLI 인자, macOS 파일 URL, 창 드롭과 선택 창은 같은 ZIP 대기열에 들어간다. 설치 확인 수락 전에는 게임 파일을 바꾸지 않는다. OS의 연결 프로그램 등록은 패키지에 포함해야 한다.

## 창과 시각 자산

[기존 창 크기 정책](../window-sizing.md)을 따라 기본 1120×780, 최소 900×560, 최대 1240×860으로 설정한다. 프레임을 제외한 작업 영역에서 사방 12를 남기고 최소 크기보다 작을 때만 전체 rem 배율을 낮춘다. macOS는 창을 표시하기 전에 `NSScreen.visibleFrame`을 사용해 조정하고 투명 제목 표시줄, 기본 배경 #090d16, 줌 비활성화를 적용한다. 홀수 크기 모니터에서도 한 픽셀 오차가 없도록 최초 위치를 정수로 맞춘다. Linux는 현재 GPUI 디스플레이 경계를 사용하며 작업 영역과 최대화 제어에 추가 검증이 필요하다.

Windows는 모니터 작업 영역을 기준으로 창 크기를 정한다. 시스템 테마와 관계없이 앱 배경이 이어지도록 제목 표시줄을 투명하게 설정한다. 왼쪽은 창을 드래그할 수 있도록 비워 두고 오른쪽에 최소화·닫기 버튼을 그린다. GPUI의 `WindowControlArea`로 창 이동·최소화·닫기를 처리하며, 업데이트 알림과 첫 실행 언어 버튼은 드래그 영역에서 제외한다.

색상은 `a700abd`의 `frontend/src/index.css`의 역할별 값을 sRGB로 옮겼다. `rust-embed`로 디버그와 배포 빌드 모두에 자산을 포함한다. 기존 Fontsource WOFF2에서 Figtree 400·500·600·700과 Noto Emoji의 TTF를 만들어 GPUI 텍스트 시스템에 등록한다. 시스템 글꼴로 CJK 문자를 보완한다. OFL 고지와 원본 손 모델의 MIT 고지를 자산에 포함한다. 단색 아이콘은 기존 Hugeicons에서 추출한 SVG를 `icon`으로 그린다.

| 항목 | 구현 | 검증 범위 |
| --- | --- | --- |
| 온보딩 영상 | MP4에서 ffmpeg와 img2webp로 최대 10초·480px·8fps의 WebP를 만들었다. `media.rs`에서 프레임 시각을 읽고 단계를 떠나면 이미지를 해제한다. | 단축키 영상은 60Hz 원본의 144프레임부터 반복한다. 원본 전체 길이와 프레임 단위 일치는 남은 차이다. |
| 손과 키 강조 | `hands.rs`에서 키 입력에 따라 관절 각도와 강조색을 보간한다. `amm_domain::onboarding::hand::raster`가 0.3.2 WebGL 셰이더와 같은 원근 보정 법선·색 보간, 깊이 검사, 2×2 슈퍼샘플링으로 기기 픽셀 크기의 RGBA를 CPU에서 그리고, GPUI `canvas`가 `RenderImage`로 표시한다. 바뀐 이미지는 다음 그리기에서 아틀라스에서 내린다. 350×392 한 장은 release에서 약 5ms다. | 4·8·10·12·16키와 대기·중복·취소를 확인했다. Windows·Linux 물리 키는 별도 검증이 필요하다. |
| GSAP 및 Motion | GPUI 애니메이션과 시간 보간으로 실행 버튼, 경로 호버, 온보딩 전환과 키 동작을 구현했다. 긴 경로는 잘린 너비만큼 이동한다. | 단계 전환은 220ms, 동작 줄이기는 100ms다. 운영체제별 설정과 탭 전환은 추가 비교한다. |
| 궤도 그림 | `orbital.rs`에서 위상과 속도로 원과 궤적을 그린다. | v0.3.2의 첫 화면과 경험 선택에는 이 그림이 없어 독립 컴포넌트로 보존했다. |

디버그 미리보기와 [오프스크린 캡처](capture.md)는 제품 빌드에서 제외한다. 별도 예제의 macOS 디버그 빌드만 `target/gpui-capture` 아래의 GPUI 사본에 Metal 저장 경로를 추가한다. 일반 앱은 잠긴 레지스트리 의존성을 유지한다.

## 앱 업데이트 통합 기준

로컬 Cargo 레지스트리의 `gpui-updater` 및 `gpui-updater-core` 0.4.4 소스에서 기본 `Updater::download_and_install`이 다운로드와 설치를 연속으로 수행하는 것을 확인했다. [기존 업데이트 동작](../app-updates.md)을 유지하려면 설치 동의를 적용할 지점과 잠금 확인 지점을 분리해야 한다. [업데이트 모듈](../../crates/amm-effects/src/updater/mod.rs)는 워크스페이스에 포함했다. 셸은 설정 로드 후 `AppUpdates`를 만들고 시작 대화상자, 설정과 실행 중 알림에서 같은 상태를 사용한다. 패키지별 동작은 [배포 및 통합 가이드](distribution.md)에 정리했다.

1. `StaticManifestSource`의 스키마 v1을 사용한다. 기존 Tauri가 받는 `latest.json`을 보존하고 GPUI용 `gpui.json`과 서명 `gpui.json.minisig`를 별도 자산으로 사용한다. 일반 배포는 HTTPS, 로컬 검증은 루프백과 일회용 키로 제한한다. 디버그 빌드 기본값은 검사 끔이다.
2. 기존 minisign 공개 키로 `Verification::Strict`를 적용하고 배포 자산에 크기, SHA-256, 서명을 포함한다. GPUI용 자산은 신뢰된 주석에 `version:X.Y.Z`를 넣고 `VersionBinding::Required`로 버전이 빠지거나 일치하지 않으면 거부한다. 매니페스트 서명은 필수다. 정기 재서명 운영이 정해지기 전까지 만료 시각은 생략한다. macOS ad-hoc 빌드에서는 `CodeSigning::Off`를 사용한다.
3. 사용자 동의 전 다운로드가 필요한 흐름에서는 `UpdateEngine::download_cancellable`이 반환하는 검증된 `Artifact`를 보관하고 동의 및 잠금 확인 후 설치한다. 사용자 정의 절차는 `UpdateDriver`로 분리한다. 재시작 시 새 경로를 GPUI에 전달한다. 시작 검사 10초, 다운로드 5분, 실행 중 30분 주기와 포커스·네트워크 복구 검사는 앱이 관리한다.

## 2026-12-14 배포 결정

1. 구버전 사용자가 첫 전환 릴리스를 건너뛸 수 있도록 매 릴리스에 Tauri 형식의 `latest.json`과 Apple Silicon·Intel용 `.app.tar.gz` 두 개를 유지한다. macOS의 GPUI 설치본은 DMG를 사용한다.
2. Windows는 NSIS를 유지한다. 전용 `.nsi`와 NSIS 업데이트 드라이버로 엔진·페이로드까지 함께 교체한다.
3. Linux는 deb와 rpm을 유지하고 AppImage를 추가한다. AppImage는 `gpui-updater`의 기본 업데이트 기능을 사용한다.
4. 기존 minisign 키를 재사용한다. macOS는 당분간 ad-hoc 코드 서명을 유지한다.
5. 이번 범위는 실제 기기에서의 설치와 업데이트 시험까지다. 공개 배포는 하지 않는다.

### Native AOT 빌드

`global.json`의 `10.0.100`과 `latestFeature` 규칙으로 선택한 SDK 10.0.203의 `Microsoft.NETCoreSdk.BundledVersions.props`가 ILCompiler 10.0.7을 지정했다. `v0.3.2`에서도 같은 NU1903을 재현했다. [보안 공지](https://github.com/advisories/GHSA-p3jp-9v83-76w9)의 .NET 10 최초 수정판은 10.0.14다. [12월 서비스 릴리스](https://dotnet.microsoft.com/en-us/download/dotnet/10.0)인 10.0.16보다 낮은 SDK 번들에서는 [엔진 프로젝트](../../engine/NativeUmm.Cli/NativeUmm.Cli.csproj)의 `RuntimeFrameworkVersion`으로 컴파일러와 런타임 팩을 함께 10.0.16으로 맞춘다. 더 최신 팩은 SDK 기본값을 따른다.

### 업데이트 본문 읽기 제한

2026-12-14 macOS 기기에서 29,800,203바이트 DMG를 초당 768 KiB로 받는 동안 약 30초마다 연결이 끊어졌다. Range가 없는 서버에서는 여섯 번 모두 처음부터 받아 결국 실패했다. `gpui-updater-core` 0.4.4의 `HttpOptions`와 `EngineConfig`는 이 제한을 노출하지 않는다. `ureq` 3.6의 `timeout_recv_body`는 본문 전체에 한 번만 적용되므로 진행 여부를 구분할 수 없다.

루트의 `[patch.crates-io]`로 [gpui-updater-core 0.4.4](../../vendor/gpui-updater-core)를 지정했다. 원본 crate SHA-256은 `26d2aff421b77aef4e40cb13205b67fd5b1282b493a62c10fd8ca2be59268484`이다. 변경은 Cargo.toml의 ureq 하한 3.6과 `src/http.rs`의 다운로드용 `timeout_per_read` 및 설명뿐이다. 개별 전송 읽기가 30초간 멈추면 재시도한다. 계속 전송되면 앱의 기존 5분 제한을 따른다. 메타데이터·검증·서명 정책은 그대로 둔다.

[루프백 회귀 검사](../../crates/amm-effects/tests/updater_slow_download.rs)는 재개를 지원하지 않는 단일 응답을 32초간 수신하고, 별도 정지 응답은 재시도하는지 검사한다. [업스트림 제보 초안](upstream/gpui-updater-body-timeout.md)은 전송하지 않았다.

수정판을 도입할 때는 루트 `Cargo.toml`에서 호환되는 `gpui-updater` 버전을 지정하고 `[patch.crates-io]`의 `gpui-updater-core` 항목과 `vendor/gpui-updater-core/`를 제거한다. `Cargo.lock`을 갱신한 뒤 `cargo tree -i gpui-updater-core`로 레지스트리 수정판 하나만 쓰는지 확인한다. `cargo test -p amm-effects --test updater_slow_download` 두 검사와 실제 DMG 다운로드, 오프스크린 캡처를 다시 실행한다.
