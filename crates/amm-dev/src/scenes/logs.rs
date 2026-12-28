//! Offline Logs scenes use the same Loaded action as an engine response.
use super::{mods::GAME, settle};
use amm_domain::{
    Action, AppState,
    logs::{self, GameLog, LogSource},
};

pub(crate) fn sample(source: LogSource) -> GameLog {
    let (file, text) = match source {
        LogSource::Game => ("Player.log", PLAYER),
        LogSource::Umm => ("Log.txt", UMM),
    };
    GameLog {
        exists: true,
        path: Some(format!("/Preview/{file}")),
        text: text.into(),
    }
}

pub fn scene(app: &mut AppState, state: &str) {
    let source = if state == "umm" {
        LogSource::Umm
    } else {
        LogSource::Game
    };
    app.logs.source = source;
    settle(app, Action::Logs(logs::Action::Open));
    let result = match state {
        "hold" | "missing" => return,
        "error" => Err("operation.failed".into()),
        "empty" => Ok(GameLog {
            exists: false,
            text: String::new(),
            path: None,
        }),
        "long" => {
            let mut data = sample(source);
            data.text = format!(
                "{}\n{}",
                "Shader warmup: 141 shaders\n".repeat(3000),
                PLAYER
            );
            Ok(data)
        }
        _ => Ok(sample(source)),
    };
    settle(
        app,
        Action::Logs(logs::Action::Loaded {
            source,
            game_path: GAME.into(),
            result,
        }),
    );
    if matches!(state, "filtered" | "stack") {
        settle(
            app,
            Action::Logs(logs::Action::Filter(logs::Filter {
                query: if state == "stack" {
                    "LoadImage"
                } else {
                    "audio"
                }
                .into(),
                severity: None,
            })),
        );
    }
}

const PLAYER: &str = "\
[Unity] Initialize engine version: 2021.3.45f1
[Manager] Loading Unity Mod Manager 0.34.2
[Manager] Found 8 mods. Loaded 8 mods.
[TUFReplay] [IPC] Registered typed API: tuf-replay
Shader.WarmupAllShaders ();
Shader warmup: 141 shaders 1718 combinations 0.001s
Async Input >> WARNING: Async input is not working properly!
Unloading 7 unused serialized files (Serialized files now loaded: 5)
UnloadTime: 14.433208 ms
[Level] Loading CustomLevels/Afterglow/main.adofai
FileNotFoundException: Could not find file 'Afterglow/background.png'
  at System.IO.File.ReadAllBytes (System.String path)
  at Example.Assets.LoadImage (System.String path) [0x0012] in <abc>:0
  at Example.Level.LoadBackground () (at Assets/Level.cs:42)
  at Example.Level.Start ()
[Level] Using default background.
[Audio] Loaded song.ogg (44100 Hz, 2 channels)
[Element] Enabled.
Unloading 132 unused Assets to reduce memory usage. Loaded Objects now: 57969.
Total: 206.305459 ms (FindLiveObjects: 1.218834 ms CreateObjectMapping: 0.523125 ms MarkObjects: 204.16625 ms DeleteObjects: 0.39725 ms)
Shader.WarmupAllShaders ();
Shader warmup: 142 shaders 1719 combinations 0.001s
[TUFReplay] Started recording.
Warning: Audio buffer underrun detected. Retrying playback.
[Audio] Playback resumed.
Unloading 5 unused serialized files (Serialized files now loaded: 5)
UnloadTime: 13.745750 ms
Unloading 811 unused Assets to reduce memory usage. Loaded Objects now: 82384.
[TUFReplay] Replay saved.
[Element] Disabled.
[TUFReplay] [IPC] Unregistered typed API: tuf-replay
[Manager] Destroying when exit.
[Unity] Application.Quit()";

const UMM: &str = "\
[Manager] Unity Mod Manager 0.34.2
[Manager] Game: A Dance of Fire and Ice
[Manager] Unity version: 2021.3.45f1
[Manager] Loading settings from Params.xml
[Manager] Scanning Mods directory...
[Manager] Found 8 mods.
[Manager] [Warning] Skipping folder 'Backup'. Info.json is missing.
[Manager] Loading dependencies...
[Manager] Loading 0Harmony.dll
[Manager] Harmony initialized.
[Manager] [Error] Could not read Mods/LocalTheme/settings.xml
  at System.Xml.XmlDocument.Load (System.String filename)
  at LocalTheme.Settings.Load () [0x000a] in <abc>:0
[Manager] Using default theme settings.
[Manager] Loading mods...
[Element] Enabled.
[TUFReplay] Enabled.
[Manager] Startup complete.";
