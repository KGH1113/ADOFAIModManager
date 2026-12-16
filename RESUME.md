# RESUME: refactor wave C, feature `game`

Branch `KGH1113/refactor-c-game`, based on 18d8ba6. Local commits only, nothing pushed.

## Done (committed, builds)
- 2ce1487 moved domain `installation/{failure,launch,overview,umm}.rs` under `game/` (re-exported from `installation`).
- 2eb5380 the migration itself. fmt OK, clippy `-D warnings` OK, `cargo test --locked --workspace` = **350 passed, 5 ignored** (baseline before my first change: 350 passed, 5 ignored; no test dropped, moved ones keep their names).
- Domain `crates/amm-domain/src/game/`: `state.rs action.rs effect.rs update.rs umm.rs launch.rs failure.rs overview.rs installation.rs fixture.rs mod.rs`. `game::update` now runs the UMM state machine (`State::start_umm`, `umm_result`, ... ported verbatim from the old `Manager`), the launch (start, check, resend, progress), the notice/done timers (`State::take_timers`, scheduled by a rule in `flow.rs`) and the sidebar prompt. `State.hold()` is the shared lock label; the store mirrors it into `Shell.busy` (`store.rs mirror_game_hold`).
- `installation/` is slimmed to a compat module (`mod.rs`, `manager.rs`) for mods/onboarding: re-exports plus a small `Manager` (game copy, operations, changes; `update`/`launch` kept as empty defaults for `AppMods::toast`). `// wave D: delete`.
- Effects `crates/amm-effects/src`: `engine/umm.rs` (run job, load_status, running, decode + 2 moved contract tests), `os/steam.rs` (+launch log watch and its 3 tests), `route/game.rs` (all arms).
- App: `pages/installation/` -> `views/game/` (`mod.rs card.rs dialogs.rs failure.rs toast.rs preview.rs tests.rs view_state.rs`; old `flow.rs launch.rs steam.rs` deleted). `Shell.installation` and `Shell.launch` removed. `store.rs` has `run_game` (store-local arms: settings, toasts, folder picker, OS links, clipboard, Steam open/quit/start) and routes previews to `views::game::preview::mock`. `sidebar.rs` reads `s.app.game`.
- Tests: `tests/game_umm.rs` (41), `tests/game_installation.rs` (16), new `tests/game_card.rs` (6, moved from app), effects tests, app `tests.rs` keeps the avatar test.

## Half done
- **After captures**: `~/amm-gpui/screens/refactor-c-game/after/ko-1120x780` has 110 of 116 files (stopped by the pause). `ko-900x560` and `en-1120x780` not started. Nothing compared yet.
- No trace run (`AMM_TRACE_ACTIONS=1`) yet, no real-run on an APFS clone yet.

## Next steps (in order)
1. `rm -rf ~/amm-gpui/screens/refactor-c-game/after`; run `python3 ~/amm-gpui/screens/refactor-c-game/tools/drive.py <worktree root> ~/amm-gpui/screens/refactor-c-game/after` (backgrounded, ~8 min; it builds the capture tool first; copy of the tool dir holds scene lists, they must sit next to drive.py). Then compare every pair byte for byte (`cmp`; use PIL only if cmp fails: `pip` has no PIL here). Expect 116 x 3 = 348 pairs (103 installation scenes + 13 onboarding `launch` scenes). Any differing pair is a bug in the port; likely suspects: card/toast/dialog code in `views/game`, `Shell::platform()` for scenes with a platform override.
2. Trace: run debug app with `AMM_TRACE_ACTIONS=1`, `AMM_CONFIG_DIR=<tmp profile>` whose settings.json has `gamePath` set to an APFS clone (`cp -cR "<real game>" "$TMPDIR/amm-game-game"`, never the real one), `completed:true, welcomeSeen:true`. Paths: status load, account choice (if several), UMM repair on the clone, folder picker then cancel, launch button only up to Steam (use preview, never launch). If the screen is locked, rely on domain tests and say so. Delete the clone at the end.
3. `bun run check:engine` (expect 303) and `bun run check:release` (expect 16).
4. `git grep` proofs: no `pages/installation`, no `s.installation`, no `s.launch` Shell field; `cargo tree -p amm-domain -e normal` clean (no gpui/tokio/reqwest/rusqlite).
5. Docs: `docs/gpui-rewrite/architecture.md:115` still says `pages::installation::status_bar`; change to `views::game::status_bar`. Optional: point `tests/game_installation.rs` imports at `game::` instead of the `installation` compat.
6. Final `worker_done` report (commits, file trees, counts, verifications, shared-file edits, flow rules, wave-D leftovers).

## Shared-file edits to list in the report
- `amm-domain/src/flow.rs`: `// ── game ──` block (timers -> `Effect::After`; `// wave D:` note on mods/logs refresh after a job).
- `amm-domain/src/operations.rs`: `Clone` derives on `Operations`, `Changes`.
- `amm-domain/src/installation/*`: slimmed compat (mods/onboarding unchanged otherwise).
- `amm-app/src/shell.rs`: removed fields/calls, escape/modal/navigate/render re-pointed.
- `amm-app/src/store.rs`: busy mirror, `Shell::platform()`, `run_game`, `send`.
- `amm-app/src/views/mod.rs`: `game` module + `ViewState.game`.
- `amm-app/src/pages/mod.rs`: removed `installation`, re-pointed `preview_enabled`.
- `amm-app/src/status.rs`: polling/picker removed, `status_target` pub(crate), `sync_installation` kept as a shim (`app.game.resync()`) so mods/onboarding/catalog call sites compile unchanged.
- mods: `actions.rs`, `moves.rs` lost `s.installation.manager.set_running(true)`. onboarding: `install.rs`, `preview.rs`, `mod.rs` re-pointed (`s.app.game.umm`, `s.view.game.on_manual_continue`, `s.app.game.installation`).
- Kept `Shell` wrappers other features call: `start_umm`, `manual_guide`, `cancel_steam_quit`, `reopen_steam`, `choose_game`, `launch_pending`, `refresh`.

## Decisions and assumptions
- Domain `Effect::RunUmm(Run)` carries typed data; `Job::request()` still builds the engine JSON in the domain (kept so `tests/imports.rs` stays untouched); effects reads it as `EngineRequest`.
- Status refresh after the game quits is store-local `RefreshWhenIdle` (needs `Shell.locked()`, still shared). `locked` is passed into `PressLaunch`/`LaunchWithout` by the views.
- The "done" toast timer now arms on the next `StatusTick` while the window is active (up to ~2 s later than before); the old code armed on the next render. Tell the coordinator.
- Dropped the `!after && locked` re-check in `send_launch` after the async running check (unreachable in practice: the button is only ready when not locked).
- `Shell.busy` is mirrored from `game.hold()` only on transitions, so other features' own busy values are untouched. `updates::sync_busy` unchanged (still calls `s.launch_pending()`).
- The old `UmmUpdate.changes.reload_*` flags were never read by the app; logs/mods refresh after a job stays as before (`// wave D:` note in flow.rs).
- Preview interactive mocks (old `mock_effect`) live in `views/game/preview.rs::mock`, driven by the store when `Env.preview`.

## Locations
- Before captures: `~/amm-gpui/screens/refactor-c-game/before/{ko-1120x780,ko-900x560,en-1120x780}` (116 each, taken from 18d8ba6 with no failures). Capture tool copy: `~/amm-gpui/screens/refactor-c-game/tools/`.
- The pre-change source copy used for the before build is in the session scratchpad (may be gone; not needed).
