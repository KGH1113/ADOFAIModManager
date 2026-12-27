use super::{
    action::Action,
    effect::Effect,
    state::{Notice, State},
};

pub fn update(state: &mut State, action: Action) -> Vec<Effect> {
    match action {
        Action::Load => {
            if state.loading {
                return vec![];
            }
            state.loading = true;
            vec![Effect::LoadIndex]
        }
        Action::Loaded(result) => {
            state.loading = false;
            state.loaded = true;
            match result {
                Ok(index) => {
                    state.active_id = index.active_id;
                    state.presets = index.presets;
                }
                Err(e) => state.error = Some(e),
            }
            vec![]
        }
        Action::Create { name, mods_path } => {
            let trimmed = name.trim().to_string();
            if trimmed.is_empty() || state.busy {
                return vec![];
            }
            state.busy = true;
            state.error = None;
            state.notice = None;
            vec![Effect::CreatePreset {
                name: trimmed,
                mods_path,
            }]
        }
        Action::Created(result) => {
            state.busy = false;
            match result {
                Ok(meta) => {
                    let name = meta.name.clone();
                    state.presets.push(meta);
                    state.notice = Some(Notice::Saved(name));
                }
                Err(e) => state.error = Some(e),
            }
            vec![]
        }
        Action::Apply { id, mods_path } => {
            if state.busy || state.find(&id).is_none() {
                return vec![];
            }
            state.busy = true;
            state.error = None;
            state.notice = None;
            vec![Effect::ApplyPreset { id, mods_path }]
        }
        Action::Applied { id, result } => {
            state.busy = false;
            match result {
                Ok(()) => {
                    let name = state
                        .find(&id)
                        .map(|p| p.name.clone())
                        .unwrap_or_else(|| id.clone());
                    state.active_id = Some(id);
                    state.notice = Some(Notice::Applied(name));
                    vec![Effect::RefreshMods]
                }
                Err(e) => {
                    state.error = Some(e);
                    vec![]
                }
            }
        }
        Action::StartRename(id) => {
            state.renaming_id = Some(id);
            vec![]
        }
        Action::CancelRename => {
            state.renaming_id = None;
            vec![]
        }
        Action::Rename { id, name } => {
            let trimmed = name.trim().to_string();
            if trimmed.is_empty() || state.busy {
                return vec![];
            }
            state.busy = true;
            state.renaming_id = None;
            vec![Effect::RenamePreset { id, name: trimmed }]
        }
        Action::Renamed(result) => {
            state.busy = false;
            match result {
                Ok(updated) => {
                    let name = updated.name.clone();
                    if let Some(p) = state.presets.iter_mut().find(|p| p.id == updated.id) {
                        *p = updated;
                    }
                    state.notice = Some(Notice::Renamed(name));
                }
                Err(e) => state.error = Some(e),
            }
            vec![]
        }
        Action::AskDelete(meta) => {
            state.deleting = Some(meta);
            vec![]
        }
        Action::CancelDelete => {
            state.deleting = None;
            vec![]
        }
        Action::Delete(id) => {
            if state.busy {
                return vec![];
            }
            state.busy = true;
            state.deleting = None;
            vec![Effect::DeletePreset { id }]
        }
        Action::Deleted(result) => {
            state.busy = false;
            match result {
                Ok(id) => {
                    let name = state
                        .find(&id)
                        .map(|p| p.name.clone())
                        .unwrap_or_else(|| id.clone());
                    state.presets.retain(|p| p.id != id);
                    if state.active_id.as_deref() == Some(id.as_str()) {
                        state.active_id = None;
                    }
                    state.notice = Some(Notice::Deleted(name));
                }
                Err(e) => state.error = Some(e),
            }
            vec![]
        }
        Action::Export { id, dest_path } => {
            if state.busy || state.find(&id).is_none() {
                return vec![];
            }
            state.busy = true;
            state.error = None;
            vec![Effect::ExportPreset { id, dest_path }]
        }
        Action::Exported(result) => {
            state.busy = false;
            match result {
                Ok(path) => state.notice = Some(Notice::Exported(path)),
                Err(e) => state.error = Some(e),
            }
            vec![]
        }
        Action::Import { src_path } => {
            if state.busy {
                return vec![];
            }
            state.busy = true;
            state.error = None;
            vec![Effect::ImportPreset { src_path }]
        }
        Action::Imported(result) => {
            state.busy = false;
            match result {
                Ok(meta) => {
                    let name = meta.name.clone();
                    state.presets.push(meta);
                    state.notice = Some(Notice::Imported(name));
                }
                Err(e) => state.error = Some(e),
            }
            vec![]
        }
        Action::DismissError => {
            state.error = None;
            vec![]
        }
        Action::DismissNotice => {
            state.notice = None;
            vec![]
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::presets::state::{PresetIndex, PresetMeta};

    fn sample_meta(id: &str, name: &str) -> PresetMeta {
        PresetMeta {
            id: id.into(),
            name: name.into(),
            created_at: 100,
            updated_at: 100,
            mod_count: 3,
            compressed_size: 1024,
        }
    }

    #[test]
    fn create_apply_rename_delete_flow() {
        let mut s = State::default();
        let fx = update(&mut s, Action::Load);
        assert_eq!(fx, vec![Effect::LoadIndex]);
        assert!(s.loading);

        update(&mut s, Action::Loaded(Ok(PresetIndex::default())));
        assert!(s.loaded && !s.loading);

        let fx = update(
            &mut s,
            Action::Create {
                name: "  Daily  ".into(),
                mods_path: "C:/Mods".into(),
            },
        );
        assert_eq!(
            fx,
            vec![Effect::CreatePreset {
                name: "Daily".into(),
                mods_path: "C:/Mods".into(),
            }]
        );
        assert!(s.busy);

        update(&mut s, Action::Created(Ok(sample_meta("p1", "Daily"))));
        assert!(!s.busy);
        assert_eq!(s.active_id.as_deref(), Some("p1"));
        assert_eq!(s.presets.len(), 1);

        let fx = update(
            &mut s,
            Action::Apply {
                id: "p1".into(),
                mods_path: "C:/Mods".into(),
            },
        );
        assert_eq!(
            fx,
            vec![Effect::ApplyPreset {
                id: "p1".into(),
                mods_path: "C:/Mods".into(),
            }]
        );

        let fx = update(
            &mut s,
            Action::Applied {
                id: "p1".into(),
                result: Ok(()),
            },
        );
        assert_eq!(fx, vec![Effect::RefreshMods]);

        update(&mut s, Action::Delete("p1".into()));
        update(&mut s, Action::Deleted(Ok("p1".into())));
        assert!(s.presets.is_empty());
        assert!(s.active_id.is_none());
    }
}
