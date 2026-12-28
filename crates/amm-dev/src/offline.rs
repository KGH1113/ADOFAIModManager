//! What an offline run does in place of the outside world: the game's effects answered the way
//! the engine and Steam would, and the few clicks that a scene fakes. The app only knows the
//! `Responder` trait.
use adofai_mod_manager::{Responder, store::Store};
use amm_domain::{
    Action,
    app_update::{self, Phase, fixture},
    catalog::CatalogMod,
    engine::{InjectionMethod, LaunchOptionResult, LaunchState},
    game::{
        self,
        umm::{Job, WriteOption},
    },
    logs, mods,
    onboarding::{self, Recommendation as Mod, action::Action as Guide},
};
use gpui::Context;
use std::{cell::RefCell, time::Duration};

use crate::scenes::{mods::catalog_confirmation, onboarding::add_installed};

/// The scene's update state decides what a click on the status button shows next.
pub struct Offline {
    update_scene: RefCell<Option<String>>,
}

impl Offline {
    /// `update_scene` is the `61-*`..`64-*` scene that shapes the update, if any.
    pub fn new(update_scene: Option<String>) -> Self {
        Self {
            update_scene: RefCell::new(update_scene),
        }
    }
}

impl Responder for Offline {
    fn intercept(&self, s: &mut Store, action: &Action, cx: &mut Context<Store>) -> bool {
        match action {
            // A click on the status button in an update scene steps to the next fake state.
            Action::AppUpdate(app_update::Action::Primary | app_update::Action::Confirm)
                if self.update_scene.borrow().is_some() =>
            {
                let next = match s.app.app_update.phase {
                    Phase::Ready => "62-installing",
                    Phase::Available => "63-downloading",
                    _ => "61-checking",
                };
                *self.update_scene.borrow_mut() = Some(next.into());
                s.view.app_update.hold_off = next.starts_with("61-");
                s.app.app_update = fixture::apply(s.app.app_update.clone(), next, false);
                true
            }
            // The guide's install pretends to install: the mods appear in the snapshot.
            Action::Onboarding(Guide::Install { keys, .. }) => {
                if !s.locked() {
                    install(s, keys, cx);
                }
                true
            }
            // A scene has no download to stop: it only ends the "downloading" row.
            Action::Mods(mods::Action::CancelDownload)
                if s.app.ui.busy == Some("catalog.downloading") =>
            {
                s.app.ui.busy = None;
                s.app.mods.imports.download = None;
                true
            }
            Action::Mods(mods::Action::DownloadFromCatalog { slug, version, url })
                if !s.locked() && s.app.game.detected() && !s.app.game.game_running() =>
            {
                let _ = url;
                let Some(mut item) = item_of(s, slug) else {
                    return false;
                };
                item.version = version.clone();
                let path = s.game_path().map(str::to_owned);
                catalog_confirmation(&mut s.app, path.as_deref(), &item);
                true
            }
            _ => false,
        }
    }

    fn answer(&self, s: &mut Store, effect: amm_domain::Effect, cx: &mut Context<Store>) {
        match effect {
            amm_domain::Effect::Game(effect) => mock(s, effect, cx),
            amm_domain::Effect::Logs(logs::Effect::Load {
                source, game_path, ..
            }) => {
                s.dispatch(
                    Action::Logs(logs::Action::Loaded {
                        source,
                        game_path,
                        result: Ok(crate::scenes::logs::sample(source)),
                    }),
                    cx,
                );
            }
            _ => {}
        }
    }
}

/// The catalog item a download click came from, for the name the confirmation shows.
fn item_of(s: &Store, slug: &str) -> Option<CatalogMod> {
    s.app.catalog.items().iter().find(|m| m.id == slug).cloned()
}

fn install(s: &mut Store, keys: &[Mod], cx: &mut Context<Store>) {
    for &k in keys {
        add_installed(&mut s.app, k, true)
    }
    s.app.onboarding.batch.flow.failed = None;
    s.app.game.resync();
    if keys == [Mod::Element] {
        s.dispatch(Action::Onboarding(Guide::Go(onboarding::Event::Next)), cx)
    }
    cx.notify()
}

fn dispatch(s: &mut Store, action: game::Action, cx: &mut Context<Store>) {
    s.dispatch(Action::Game(action), cx);
}

/// Answer an effect of the game the way the outside world would. The ones that only touch the
/// system (links, the clipboard) are the store's, and it skips them offline.
fn mock(s: &mut Store, effect: game::Effect, cx: &mut Context<Store>) {
    use game::{Action as A, Effect as E};
    // Leave each visible stage on screen during interactive runs.
    let later = |cx: &mut Context<Store>, action: A| {
        cx.spawn(async move |this, cx| {
            gpui::Timer::after(Duration::from_millis(800)).await;
            let _ = this.update(cx, |s, cx| dispatch(s, action, cx));
        })
        .detach();
    };
    match effect {
        E::CheckSteam => {
            let steam = s.app.game.launch().map(|l| l.steam_running);
            dispatch(s, A::SteamChecked(steam), cx);
        }
        E::LoadForUmm { account, .. } => {
            let Some(mut raw) = s.app.game.status.clone() else {
                return;
            };
            if let Some(id) = account
                && let Some(launch) = raw.launch.as_mut()
            {
                launch.account_ambiguous = false;
                launch.selected_account = Some(id.clone());
                launch.reason = None;
                launch.state = if id == "2" {
                    LaunchState::Set
                } else {
                    LaunchState::Missing
                };
            }
            s.app.game.status = Some(raw.clone());
            dispatch(s, A::UmmLoaded(Ok(Box::new(raw))), cx);
        }
        E::QuitSteam(_) => later(cx, A::QuitSent),
        E::PollQuit => {
            s.app.game.set_steam_running(false);
            dispatch(s, A::QuitPolled(Some(false)), cx);
        }
        E::RunUmm(run) => {
            let Some(mut data) = s.app.game.status.clone() else {
                return;
            };
            if matches!(run.job, Job::Remove | Job::Restore) {
                if let Some(status) = data.status.as_mut() {
                    status.manager_installed = Some(false);
                }
                return dispatch(s, A::ChangeFinished(Ok(Box::new(data))), cx);
            }
            if let Some(status) = data.status.as_mut() {
                status.manager_installed = Some(true);
                status.doorstop_installed = Some(true);
                status.manager_version = Some("0.34.2.0".into());
                status.injection_method = Some(InjectionMethod::None);
            }
            data.umm_update_available = false;
            let reason = data.launch.as_ref().and_then(|l| l.reason.clone());
            let (outcome, reason) = if run.option == WriteOption::Skip {
                ("skipped", None)
            } else if reason.is_some() {
                ("manual", reason)
            } else {
                if let Some(launch) = data.launch.as_mut() {
                    launch.state = LaunchState::Set;
                }
                ("set", None)
            };
            data.launch_option_result = Some(LaunchOptionResult {
                outcome: outcome.into(),
                reason,
            });
            later(cx, A::UmmFinished(Ok(Box::new(data))));
        }
        E::OpenSteam(_) => {
            s.app.game.set_steam_running(true);
            later(cx, A::SteamOpened);
        }
        E::PollReturn => dispatch(s, A::ReturnPolled(Some(true)), cx),
        E::CheckBeforeLaunch { path, after } => {
            let steam = s.app.game.launch().is_none_or(|l| l.steam_running);
            let result = Ok((false, steam));
            dispatch(
                s,
                A::LaunchChecked {
                    path,
                    after,
                    result,
                },
                cx,
            );
        }
        E::StartGame { at, after, .. } => {
            cx.spawn(async move |this, cx| {
                for game in [false, true] {
                    gpui::Timer::after(Duration::from_millis(1100)).await;
                    let _ = this.update(cx, |s, cx| {
                        let current = s
                            .app
                            .game
                            .launch
                            .launching
                            .as_ref()
                            .is_some_and(|a| a.at == at);
                        if s.offline() && current {
                            dispatch(s, A::RunningChecked(Ok((game, true, None))), cx);
                        }
                    });
                }
            })
            .detach();
            dispatch(
                s,
                A::LaunchSent {
                    at,
                    after,
                    ok: true,
                    watch: None,
                },
                cx,
            );
        }
        _ => {}
    }
}
