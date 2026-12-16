# RESUME: refactor wave C, `mods` feature

Branch: this worktree (from KGH1113/refactor-a at 18d8ba6). Local commits only, nothing pushed.
Commits so far: `d95e897` (the migration), `5360566` (docs). Everything is committed and builds.

## Done
- Domain `crates/amm-domain/src/mods/`: `state.rs` (State, Game mirror, Gate, Outbox, Timer), `action.rs`, `effect.rs`, `update.rs`, `badges.rs` (moved from list.rs), `imports.rs` and `app_mods.rs` (adapted: take `&mut Operations` + `&Game`, typed effects), `mod.rs` (re-exports, `failure_message`).
- `flow.rs`: `// ── mods ──` block (WindowActive on StatusTick, outbox: mod list -> game status, game running, Logs::Invalidate, After timers 4500 ms, game mirror `GameChanged` after every action).
- `game/state.rs`: added `set_mod_list` and `touch`. `operations.rs`: `Operations` derives Clone.
- Effects: `engine/mods.rs` (typed engine calls + `checked`, 2 moved tests), `route/mods.rs` (all arms; store-local ones empty), `engine/mod.rs` (`pub mod mods`).
- App: `pages/mods/` is gone. `views/mods/{mod,list,dialogs,guide,status,preview,gate}.rs`. `store.rs` has arms for the store-local mods effects. `shell.rs`: removed `mods`, `pending_import`, `imports`; `locked()` / `modal_open()` read `app.mods`; `navigate` sends `Mods::Open/Close`; `enqueue` sends `Mods::Import`; render calls `views::mods::gate::sync`. `updates/mod.rs` `sync_busy` reads `app.mods`. `pages/installation/flow.rs:114` re-pointed. Catalog files re-pointed (`views::mods::from_catalog`, `s.app.mods.download()`, `s.app.mods.set_catalog`).
- Tests: `tests/imports.rs` -> `tests/mods.rs` (every old name kept, 27 tests incl. 12 new scenario tests); 4 app tests moved (bundle path stays in `views/mods/dialogs.rs`, others to domain/effects).
- Verification done: fmt OK, clippy -D warnings OK, tests 350 -> 362 passed (0 failed, 5 ignored), no old test name lost; check:engine 303, check:release 16; `cargo tree -p amm-domain -e normal` clean; screens: 106/111 byte-identical, the other 5 (43-moving x3 = spinner, 43-details x2 = wall-clock seconds) differ the same way between two runs of the same build; real run on an APFS clone: list, toggle off/on, import ZIP (via second-process file arg), remove, move out of bundle all traced; clone and profile deleted.

## Half done
Nothing half done. Only the report remains.

## Next steps
1. Send `worker_done` with the report (the coordinator asked for a pause before I sent it).
2. Report contents: commits, file tree per crate (see "Done"), test counts (350 before, 362 after), verification results above, shared-file edits, flow rules, wave D leftovers.
3. Shared-file edits to list: `flow.rs` (mods block + `run` helper + imports), `game/state.rs` (`set_mod_list`, `touch`), `operations.rs` (Clone), `shell.rs` (see above), `store.rs` (8 arms + `Page`, `mods` imports), `views/mod.rs` (`pub mod mods`), `pages/mod.rs` (removed `mods`, preview path), `updates/mod.rs` (`sync_busy`), `pages/installation/flow.rs` (1 line), `pages/catalog/{download,preview,mod}.rs` (paths + `s.app.mods`), `amm-effects/src/engine/mod.rs` (`pub mod mods`), `docs/gpui-rewrite/architecture.md` (4 stale references).
4. Catalog hand-off mapping: `pages::mods::from_catalog(s,&item,cx)` -> `views::mods::from_catalog` (same signature; dispatches `Action::Mods(Download{item, updating:None})`); `s.mods.download()` -> `s.app.mods.download()`; `pages::mods::cancel_download` -> `views::mods::cancel_download` (= `Action::Mods(CancelDownload)`); `s.mods.set_catalog(items)` -> `s.app.mods.set_catalog(items)` (direct bridge call, no cx in `finish_list`; the catalog branch should replace it with a flow rule or `Action::Mods(SetCatalog(items))`). The preview `51-confirm` still uses `views::mods::from_catalog`, which fills the pending-import fixture in previews.

## Decisions and assumptions (put in the report)
- The Mods update cannot read other features, so `flow` copies the game into `mods.game` (`Game` mirror) after every action, and `views/mods/gate.rs` (legacy bridge, removed when installation/settings/onboarding move) sends `Gate` (Shell.busy, updates.blocking, other modals, launching, onboarding) and a catch-up `GameChanged` when old pages wrote `app.game` without an action. It dispatches from a spawned task, not inside render.
- Replaces `pages::mods::sync`: queue draining and the entry list read run at the end of every mods action (`settle`) and are gated by the mirror and `Gate`.
- Finished-move toast timer now starts on the first `Game::StatusTick` (or window activation) after the move, up to 2 s later than the old render-time start; the old one started at the next render with an active window. The tick also fires when a launch is pending even if the window is inactive.
- `Shell.busy` stays shared; `Shell::locked()` = `busy || app.mods.locked()`; mod operations no longer set `busy` (they hold `mods.ops`), and `sync_busy.engine` includes `app.mods.busy()`.
- A mod command that finds the game running sets the flag through the outbox (`flow`), and bumps `game.revision` so the old pages re-copy.
- `Imports::choose/chosen`, `AppMods::toast/list_key` are kept for their tests although the app does not call them.
- No PIL here: screens compared with `cmp` plus a small pure-python PNG diff (`$TMPDIR/pngdiff.py`, may be gone).

## Locations
- Before/after captures: `~/amm-gpui/screens/refactor-c-mods/{before,after}/{ko/1120x780,ko/900x560,en/1120x780}` (37 scenes each, list in `scenes.txt`, script `capture-all.sh before|after`, trace excerpt `trace-mods.log`).
- Baseline tests: 350 passed, 0 failed, 5 ignored (before my first change).
- Not verified: Linux, Windows (macOS only; no cfg(windows) code was touched).
