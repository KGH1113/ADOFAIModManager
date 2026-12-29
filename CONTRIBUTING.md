# Contributing

## 라이선스 / License

이 프로젝트에 기여물을 제출하면 해당 기여물을 [MIT 라이선스](LICENSE)로 제공하는 데 동의한 것으로 봅니다.

By submitting a contribution to this project, you agree to license it under the [MIT License](LICENSE).

## 개발 환경

[README](README.md#개발)의 플랫폼별 도구를 준비한 뒤 저장소 루트에서 `bun run dev`를 실행합니다. 화면은 `crates/amm-app/src/pages/<page>/`에, UI와 독립적인 규칙은 `amm-domain`에, 엔진·네트워크·파일 같은 바깥 일은 `amm-effects`에 둡니다. 문구는 `crates/amm-domain/locales/`의 네 언어 파일에서 읽습니다. [화면 개발 가이드](docs/gpui-rewrite/architecture.md)에 상태, 비동기 요청, 취소와 오류 안내 방식을 정리했습니다.

작업을 마치면 `bun run check`로 아래 검사를 한 번에 실행할 수 있습니다. `scripts/test-native-engine.py`는 별도의 임시 게임 폴더에서 쓰기와 복원을 검사합니다. 실제 게임에 대한 쓰기는 복사본으로 옮기고 Steam 설정을 바꾸지 마세요.

## Development and checks

Follow the [platform setup](README.md#development) and run `bun run dev` at the project root. Put GPUI views under `crates/amm-app/src/pages/` and test domain logic in `amm-domain`. Engine, network and file access belongs in `amm-effects`. Keep the four locale directories under `crates/amm-domain/locales/` in sync. Commit the workspace lockfile if dependencies change. Keep `libc` at 0.2.189 for GPUI 0.2.2 on Linux.

Use `bun run check` for the standard checks, or run them individually. For sidecar changes, also run the last two commands to exercise protocol v1 in a temporary game fixture. Append `.exe` to the engine path on Windows. Use disposable copies for any game writes and keep Steam settings untouched.

```sh
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
bun run check:engine
bun run check:release
bun run prepare:desktop
python3 scripts/test-native-engine.py target/debug/UMMInstallerEngine
```

화면 변경 시 1120×780과 900×560에서 한국어와 영어를 확인하고 [기능 대응표](docs/gpui-rewrite/parity.md)에 남은 차이를 기록하세요. For UI changes, check Korean and English at both sizes. The [macOS capture guide](docs/gpui-rewrite/capture.md) covers isolated preview scenes. Include the commands and remaining device checks in your PR.

## 커밋 규칙

이 프로젝트는 [Conventional Commits](https://www.conventionalcommits.org/) 형식을 사용합니다.

```text
<type>(<scope>): <summary>
```

`scope`는 변경 범위를 명확히 할 때만 사용합니다. 예: `windows`, `macos`, `mods`, `installer`.

사용하는 `type`은 다음과 같습니다.

- `feat`: 사용자에게 보이는 기능 추가
- `fix`: 버그 수정
- `perf`: 성능 개선
- `refactor`: 동작을 바꾸지 않는 코드 구조 변경
- `test`: 테스트 추가 또는 수정
- `docs`: 문서 변경
- `build`: 빌드 시스템이나 의존성 변경
- `ci`: CI 설정 변경
- `chore`: 위 분류에 포함되지 않는 유지보수

### 작성 원칙

- `type`과 `scope`는 영문 소문자로 작성합니다.
- 요약은 명령형 영문으로 간결하게 작성하고 마침표를 붙이지 않습니다.
- 하나의 커밋에는 하나의 논리적 변경만 담습니다.
- 호환성을 깨는 변경은 type 뒤에 `!`를 붙이고 본문에 `BREAKING CHANGE:`를 적습니다.

예시:

```text
fix(windows): foreground redirected file activations
feat(mods): install zip files from Open with
docs: document Windows release process
refactor(installer): separate game discovery from installation
```
