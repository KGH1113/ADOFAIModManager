"""Exercise the bundled Native AOT JSON protocol without touching a real game."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import zipfile

engine = Path(sys.argv[1]).resolve()
with tempfile.TemporaryDirectory(prefix="amm-native-check-") as temporary:
    root = Path(temporary).resolve() / "한글 사용자"
    root.mkdir()
    payload = root / "설치 리소스" / "UMMPayload"
    payload.mkdir(parents=True)
    repository = Path(__file__).resolve().parents[1]
    shutil.copyfile(repository / "Resources/UMMPayload/UnityModManager.dll", payload / "UnityModManager.dll")
    if sys.platform == "darwin":
        game = root / "ADanceOfFireAndIce.app"
        managed = game / "Contents/Resources/Data/Managed"
    else:
        game = root / "game"
        game.mkdir()
        executable = "A Dance of Fire and Ice.exe" if sys.platform == "win32" else "ADanceOfFireAndIce.x86_64"
        (game / executable).touch()
        data = "A Dance of Fire and Ice_Data" if sys.platform == "win32" else "ADanceOfFireAndIce_Data"
        managed = game / data / "Managed"
    managed.mkdir(parents=True)
    (managed / "UnityEngine.CoreModule.dll").touch()
    (managed / "Assembly-CSharp.dll").touch()
    mods = root / "Mods" if sys.platform == "darwin" else game / "Mods"
    mod = mods / "AdofaiTweaks"
    mod.mkdir(parents=True)
    (mod / "Info.json").write_text(json.dumps({"Id": "AdofaiTweaks", "DisplayName": "ADOFAI Tweaks", "Version": "2.9.3"}))

    def request(action, *, expect_ok=True, **extra):
        env = {**os.environ, "ADOFAI_MOD_MANAGER_DATA": str(root / "app-data")}
        result = subprocess.run([str(engine)], input=json.dumps({"protocolVersion": 1, "gamePath": str(game), "payloadDir": str(payload), "action": action, **extra}, ensure_ascii=False), encoding="utf-8", capture_output=True, env=env)
        assert result.returncode == (0 if expect_ok else 1), (action, result.stdout, result.stderr)
        response = json.loads(result.stdout)
        assert response.get("ok") is expect_ok, response
        return response

    status = request("status")
    assert status["detected"]
    assert status.get("bundledVersion"), "Literal UTF-8 paths must resolve the bundled DLL in a Korean directory."
    if "--status-only" in sys.argv[2:]:
        print("Native AOT literal UTF-8 Korean game and payload path checks passed.")
        sys.exit(0)
    shutil.copyfile(repository / "Resources/UMMPayload/0Harmony.dll", payload / "0Harmony.dll")
    assert request("status")["ummUpdateAvailable"] is False, "A game without UMM gets the install action, not an update."
    manager = managed / "UnityModManager"
    manager.mkdir()
    shutil.copyfile(payload / "UnityModManager.dll", manager / "UnityModManager.dll")
    assert request("status")["ummUpdateAvailable"] is True, "UMM without its Harmony needs an update."
    shutil.copyfile(payload / "0Harmony.dll", manager / "0Harmony.dll")
    current = request("status")
    assert current["ummUpdateAvailable"] is False and current["status"]["harmonyVersion"] == "2.4.3.0", current
    # The elevated install on Windows passes the request and response through files.
    request_file, response_file = root / "요청.json", root / "응답.json"
    request_file.write_text(json.dumps({"protocolVersion": 1, "gamePath": str(game), "payloadDir": str(payload), "action": "status"}, ensure_ascii=False), encoding="utf-8")
    env = {**os.environ, "ADOFAI_MOD_MANAGER_DATA": str(root / "app-data")}
    subprocess.run([str(engine), "--request", str(request_file), "--response", str(response_file)], check=True, capture_output=True, env=env)
    by_file = json.loads(response_file.read_text(encoding="utf-8"))
    assert by_file["ok"] and by_file["status"]["harmonyVersion"] == "2.4.3.0", by_file
    # Moving to UnityDoorstop is part of the update, so a payload that bundles it asks for one.
    shutil.copytree(repository / "Resources/UMMPayload/Doorstop", payload / "Doorstop")
    moving = request("status")
    assert moving["ummUpdateAvailable"] is True and moving["status"]["doorstopInstalled"] is False, moving
    assert moving["launch"]["required"] is (sys.platform != "win32") and moving["bundledDoorstopVersion"], moving
    # A failed install names its cause and leaves nothing half done. The empty fixture
    # CoreModule cannot be read, so the install stops before changing any file.
    for name in ["UnityModManager.xml", "dnlib.dll", "System.Xml.dll"]:
        shutil.copyfile(repository / "Resources/UMMPayload" / name, payload / name)
    before = {path.name for path in manager.iterdir()}
    game_root = root if sys.platform == "darwin" else game
    failed = subprocess.run([str(engine)], input=json.dumps({"protocolVersion": 1, "gamePath": str(game), "payloadDir": str(payload), "action": "install"}, ensure_ascii=False), encoding="utf-8", capture_output=True, env=env)
    failure = json.loads(failed.stdout)
    assert failed.returncode == 1 and not failure["ok"] and failure["errorCode"] in ("game_files_invalid", "game_running"), failure
    if failure["errorCode"] == "game_files_invalid":
        assert failure.get("rolledBack") is None and failure["errorPath"].endswith("UnityEngine.CoreModule.dll"), failure
        left = {path.name for path in manager.iterdir() if ".nativeumm_backup_" not in path.name}
        assert left == before, (left, before)
        doorstop = [name for name in ["winhttp.dll", "doorstop_config.ini", "run.sh", "libdoorstop.so", "libdoorstop.dylib", ".doorstop_version"] if (game_root / name).exists()]
        assert not doorstop, doorstop
    original = "<DisableEffectsSettings><Preserved>custom</Preserved></DisableEffectsSettings>"
    settings = mod / "DisableEffectsSettings.xml"
    settings.write_text(original)
    saved = request("savepreset", modId="AdofaiTweaks", presetKind="tweaks", presetValues=[True, False, True])
    assert saved["preset"] == [True, False, True], saved
    assert request("preset", modId="AdofaiTweaks", presetKind="tweaks")["preset"] == [True, False, True]
    assert "<Preserved>custom</Preserved>" in settings.read_text()
    assert Path(str(settings) + ".amm-backup").read_text() == original
    for mod_id, version in [("JipperResourcePack", "1.5.2.0"), ("KeyboardChatterBlocker", "0.1.2"), ("TUFHelper", "3.2.0")]:
        directory = mods / mod_id
        directory.mkdir(parents=True)
        (directory / "Info.json").write_text(json.dumps({"Id": mod_id, "DisplayName": mod_id, "Version": version}))
    request("onboardingsetup", presetKind="jrp-key-sync")
    jrp_settings = mods / "JipperResourcePack/Settings.json"
    assert json.loads(jrp_settings.read_text())["Feature"]["KeyViewer"]["Setting"]["AutoSetupKeyLimit"] is True
    keys = [97, 98, 99, 100]
    request("savejrpkeys", keyViewerStyle=4, keyBindings=keys)
    assert request("jrpkeys")["keyBindings"]["layouts"]["4"] == keys
    # JRP 1.6.0.0 keeps the 1.5.2 key layout, so saves work; unchecked later versions are refused untouched.
    jrp_info = jrp_settings.with_name("Info.json")
    supported = jrp_info.read_text()
    jrp_info.write_text(supported.replace("1.5.2.0", "1.6.0.0"))
    request("savejrpkeys", keyViewerStyle=4, keyBindings=list(reversed(keys)))
    assert request("jrpkeys")["keyBindings"]["layouts"]["4"] == list(reversed(keys))
    before_keys = jrp_settings.read_bytes()
    jrp_info.write_text(supported.replace("1.5.2.0", "1.7.0.0"))
    refused = request("savejrpkeys", keyViewerStyle=4, keyBindings=keys, expect_ok=False)
    assert "Unsupported JipperResourcePack settings version: 1.7.0.0" in refused["error"], refused
    assert jrp_settings.read_bytes() == before_keys
    jrp_info.write_text(supported)
    request("onboardingsetup", presetKind="tuf-overlay")
    tuf_settings = mods / "TUFHelper/Settings.json"
    tuf_config = json.loads(tuf_settings.read_text())
    assert tuf_config["ShowTUFHelperOverlayer"] is True, tuf_config
    tuf_elements = tuf_config["IngameElementsSettings"]
    assert tuf_elements["Leaderboard"]["IsShowed"] is True, tuf_elements
    for element in ["Progress", "Combo", "Judgements", "CurrentBPM", "RealBPM"]:
        assert tuf_elements[element]["IsShowed"] is False, (element, tuf_elements[element])
    missing = subprocess.run([str(engine)], input=json.dumps({"protocolVersion": 1, "gamePath": str(root / "Missing.app"), "action": "status"}), text=True, capture_output=True, check=True)
    assert not json.loads(missing.stdout)["detected"], "An explicit missing game must not fall back to Steam."
    archive = root / "sample.zip"
    with zipfile.ZipFile(archive, "w") as output:
        output.writestr("Sample/Info.json", json.dumps({"Id": "Sample", "DisplayName": "Sample", "Version": "1.0.0"}))
    request("inspectmod", zipPath=str(archive))
    request("installmod", zipPath=str(archive))
    assert (mods / "Sample/Info.json").is_file()
    request("setmodenabled", modId="Sample", enabled=False)
    assert (managed / "UnityModManager/Params.xml").is_file()
    request("removemod", path=str(mods / "Sample"))
    assert not (mods / "Sample").exists()
print("Native AOT Korean UTF-8 paths, bundled payload lookup, status, UMM update and Doorstop detection, file requests, install failure codes, presets, onboarding, JRP version handling, ZIP import, toggle, removal, backup and explicit-path checks passed.")
