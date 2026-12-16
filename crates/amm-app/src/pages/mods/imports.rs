use super::{actions::*, *};
use amm_domain::mods::imports::Effect;
use std::sync::atomic::{AtomicU64, Ordering};

fn next_id() -> String {
    static IDS: AtomicU64 = AtomicU64::new(0);
    format!("mod-import-{}", IDS.fetch_add(1, Ordering::Relaxed))
}

/// Start a catalog import. Pass the chosen release (including its version-specific URL).
/// The Mods host owns the request, token, inspection, confirmation and eventual cleanup.
/// While active, use `s.mods.download()` for progress and [cancel_download] to stop it.
pub fn from_catalog(s: &mut Shell, item: &CatalogMod, cx: &mut Context<Shell>) {
    #[cfg(debug_assertions)]
    if s.preview && !s.locked() && s.status["detected"] == true && s.status["gameRunning"] != true {
        super::preview::catalog_confirmation(s, item);
        cx.notify();
        return;
    }
    start(s, item, None, cx);
}

pub(super) fn start(
    s: &mut Shell,
    item: &CatalogMod,
    updating: Option<&InstalledMod>,
    cx: &mut Context<Shell>,
) {
    if s.preview || !can_change(s) || s.modal_open() {
        return;
    }
    let mut manager = s.mods.manager();
    let effect = s
        .mods
        .imports
        .from_catalog(&mut manager, item, updating, next_id());
    s.mods.cancelling = false;
    s.mods.notice = None;
    drive(s, manager, effect, cx);
}

pub fn cancel_download(s: &mut Shell, cx: &mut Context<Shell>) {
    if s.preview || s.mods.cancelling {
        return;
    }
    let Some(Effect::CancelDownload(id)) = s.mods.imports.cancel_download() else {
        return;
    };
    s.mods.cancelling = true;
    let backend = s.backend.clone();
    s.read_async(
        cx,
        async move { amm_effects::cancel_download(&backend, id).await },
        |_, _, _| {},
    )
    .detach();
    cx.notify();
}

pub(super) fn next_file(s: &mut Shell, cx: &mut Context<Shell>) {
    let Some(path) = s.imports.front() else {
        return;
    };
    let mut manager = s.mods.manager();
    if manager
        .game
        .as_ref()
        .is_none_or(|g| !g.detected || g.game_path.as_deref().is_none_or(str::is_empty))
    {
        if !s.mods.waiting_for_game {
            s.mods.waiting_for_game = true;
            s.navigate(Page::Installation, cx);
        }
        return;
    }
    s.mods.waiting_for_game = false;
    s.mods.notice = None;
    s.mods
        .imports
        .enqueue([path.to_string_lossy().into_owned()]);
    s.imports.pop_front();
    let effect = s.mods.imports.next_file(&mut manager);
    drive(s, manager, effect, cx);
}

pub(super) fn confirm(s: &mut Shell, cx: &mut Context<Shell>) {
    if s.preview || s.busy.is_some() || s.status["gameRunning"] == true {
        return;
    }
    let mut manager = s.mods.manager();
    let effect = s.mods.imports.confirm(&mut manager);
    drive(s, manager, effect, cx);
}

pub(super) fn cancel(s: &mut Shell, cx: &mut Context<Shell>) {
    if s.busy.is_some() {
        return;
    }
    let manager = s.mods.manager();
    let effect = s.mods.imports.cancel(&manager);
    drive(s, manager, effect, cx);
}

/// Each continuation runs in the same UI turn that released the previous lock. In
/// particular we cannot advance the open-file queue while a token is being discarded.
fn drive(s: &mut Shell, mut manager: Manager, effect: Option<Effect>, cx: &mut Context<Shell>) {
    let Some(effect) = effect else {
        s.pending_import = s.mods.imports.pending.is_some();
        s.mods.cancelling = false;
        if let Some(error) = manager.operations.error {
            fail(s, error);
        } else if manager.changes.reload_all_installations {
            complete(s, cx);
        }
        cx.notify();
        return;
    };
    let backend = s.backend.clone();
    s.pending_import = false;
    match effect {
        Effect::Download { url, request_id } => {
            s.operate(
                "onboarding.mods.loading",
                cx,
                async move { amm_effects::download_mod(&backend, url, request_id).await },
                move |s, result, cx| {
                    let imports = &mut s.mods.imports;
                    let next = match result {
                        Ok(token) => {
                            let inspect = imports.downloaded(token);
                            if s.mods.cancelling {
                                imports.failed(&mut manager, "cancelled".into())
                            } else {
                                inspect
                            }
                        }
                        Err(e) => imports.failed(&mut manager, e),
                    };
                    drive(s, manager, next, cx);
                },
            );
        }
        Effect::Inspect(args) => {
            s.operate(
                "onboarding.mods.inspecting",
                cx,
                request(backend, args),
                move |s, result, cx| {
                    let imports = &mut s.mods.imports;
                    let next = if s.mods.cancelling {
                        imports.failed(&mut manager, "cancelled".into())
                    } else {
                        match checked("inspectmod", result) {
                            Ok(data) => imports.inspected(
                                &mut manager,
                                data.mod_inspection.expect("checked inspection"),
                                true,
                            ),
                            Err(failure) => imports.failed(&mut manager, message(&failure)),
                        }
                    };
                    drive(s, manager, next, cx);
                },
            );
        }
        Effect::Install(args) => {
            s.mods.list_task = None;
            s.operate(
                "common.install",
                cx,
                request(backend, args),
                move |s, result, cx| {
                    let next = match checked("installmod", result.clone()) {
                        Ok(_) => {
                            if let Ok(data) = result {
                                apply_list(s, data);
                            }
                            s.mods.imports.installed(&mut manager, next_id())
                        }
                        Err(failure) => {
                            let imports = &mut s.mods.imports;
                            imports.failed(&mut manager, message(&failure));
                            imports.cancel(&manager)
                        }
                    };
                    drive(s, manager, next, cx);
                },
            );
        }
        Effect::Discard(token) => {
            s.operate(
                "operation.busy",
                cx,
                async move { amm_effects::discard_download(&backend, token).await },
                move |s, result, cx| {
                    if let Err(e) = result {
                        s.mods.imports.failed(&mut manager, e);
                    } else {
                        s.mods.imports.discarded(&mut manager);
                    }
                    drive(s, manager, None, cx);
                },
            );
        }
        Effect::NavigateInstall => s.navigate(Page::Installation, cx),
        Effect::ChooseArchive | Effect::CancelDownload(_) => {
            unreachable!("handled by the shell and cancel_download")
        }
    }
}
