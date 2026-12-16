//! Status snapshots the previews and the tests start from, one per scene name (`22-installed`,
//! `26-accounts`, ...). They are what the engine would answer, as JSON.
use serde_json::{Value, json};

fn base() -> Value {
    json!({"ok":true,"detected":true,"bundledVersion":"0.34.2.0",
        "status":{"appPath":"/Preview/ADanceOfFireAndIce.app","managerInstalled":true,"managerVersion":"0.34.2.0","doorstopInstalled":true,"hasBackup":true,"injectionMethod":"none"},
        "launch":{"steamFound":true,"required":true,"state":"missing","steamRunning":true,"option":"\"/Preview/run.sh\" %command%"}})
}

// PNG rasterization of create-mock-api.ts PREVIEW_AVATAR. Never use local account data.
const AVATAR: &str = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAEAAAABACAYAAACqaXHeAAAAAXNSR0IArs4c6QAAADhlWElmTU0AKgAAAAgAAYdpAAQAAAABAAAAGgAAAAAAAqACAAQAAAABAAAAQKADAAQAAAABAAAAQAAAAABlmWCKAAADZ0lEQVR4Ae2a3UsUYRTGz2a0m6KVLVsUlsamS0p7U9DHhREkokQXUTf+Cf1d3QRedGGIQeRFH1A3hsZiUpYUtWxphrYb2TbP4EAsss45e870wsxzI+rOM+f85rxfZzZVHLtTpxhrT4xz91NPACQVEHMCyRCIeQFQUgFJBcScQDIEYl4AySS4N8oK6Ow6SP2DZ6mn9xQdzuZof0eHf/ufGxv0tVKmleW3tLjwin6sr0UWViqK02Bn1wG6fHWU+s8MUSrVfNqp1//Q4ut5evJo2gPx3RyEeQX0nS7Q6I3btC+dDpUMAA14VdKXH6Dp+/fo3ZtSqOukH2r+OKSu29cVz1+k67cmQif/7+0ADNfCw1JmAPDkh6+N7VryzZJDNcADXlYyAYAxj7LfbbyHSQoe8IKnhUwAYMILO+bDJAUveFpIHYC/1HmzvbawgsBbW+oAsM5rlH5jovCEt7bUAWCTYyULb3UA2OFZycJbHUCwvbWAYOGtDsAicUtPdQA42FjJwlsdAE51VrLwVgeAI62VLLzVAeA8jyOttvxjsuetLXUAaGbgPK8teFo0StQBIHE0M37VamoM4AVPC5kAQCcHzQyNoQAPeFl1h0wA4EmhkzP78EFLEJA8PCy7QqYtsbkXz2h9bZXVEgvKHGUfRUss9k3RSAAETzW2bfEAgIs/zSZBF5PdKaYEwE5U4vS32FeA+j4gmztC+cIQHT/RS4e6s5Rpb6e2NtlttrZ+U3Vzk1a/Vejjh2VaKs1TpfxFtUDVlkEkfOnKCB3rOakaYKPZp5X39PTxjA+k8X+S31sGgHb18Mg4Fc9dkNxffM3cy+c0OzPV0lYbN5fV5nbY6UyGxm9O+O/7xZkILwTwbq8DPTV5l2rVqtCF5N8QwZP/X8kH2eI9AWJo5UWMeBVA2Vu8qAiSC/sTMSAWqUQAMOFFPeabJYhYEJNEIgCY7V2TNCY2gGzuqPlSJ4GL5Rd7EK7YAPKFQe49Ivs8NmBcsQFIxxo3MMnnJbGxAWB766oksbEBYG/vqiSxsQG4mrw0LjYAnM5clSQ2NgAcTV2VJDY2AJzLXZUkNjaApdKCq/n7DRNucGwAlfJnQlPCNSEmSbeIDQCJoyPjmqQxiQBgrKEj44oQi2T8I34RAFyIdpTFV1bgzRFiQCxS/QU4NyXcvWukSQAAAABJRU5ErkJggg==";

pub fn snapshot(name: &str) -> Value {
    if name.starts_with("20-") {
        return json!({"ok":false,"detected":false});
    }
    let mut data = base();
    let windows = name.ends_with("windows")
        || name.starts_with("25-")
        || matches!(name, "32-install-guide" | "32-details");
    let uninstalled = name.starts_with("21-")
        || name.starts_with("26-")
        || matches!(
            name,
            "27-quit" | "27-install" | "28-still-open" | "32-install-guide"
        );
    let kept = matches!(name, "23-patch-kept" | "29-kept" | "33-kept");
    let outdated =
        kept || matches!(
            name,
            "23-update"
                | "23-update-windows"
                | "33-offer"
                | "33-running"
                | "33-failed"
                | "33-updating"
        ) || name.starts_with("32-") && !uninstalled;
    let ambiguous = name.ends_with("unknown")
        || matches!(
            name,
            "26-accounts" | "26-selected" | "29-steam-account-ambiguous"
        );
    let missing = uninstalled
        || kept
        || outdated
        || name.starts_with("24-")
        || name.starts_with("29-")
        || name.starts_with("30-")
        || matches!(name, "launch" | "28-skipped" | "33-option");
    if name == "long-path" {
        let library = "Library/Application Support/Steam/steamapps/common/A Dance of Fire and Ice";
        data["status"]["appPath"] = json!(format!(
            "/Preview/{library}/{library}/ADanceOfFireAndIce.app"
        ));
    }
    data["status"]["managerInstalled"] = json!(!uninstalled);
    data["status"]["doorstopInstalled"] = json!(!uninstalled && !outdated || kept);
    data["status"]["assemblyPatchKept"] = json!(kept);
    data["status"]["injectionMethod"] = json!(if name == "22-both" {
        "both"
    } else if outdated {
        "assembly"
    } else {
        "none"
    });
    if name == "22-config" {
        data["status"]["warning"] = json!("Config.xml");
    }
    if outdated && !kept {
        data["status"]["managerVersion"] = json!("0.32.5.0");
    }
    data["ummUpdateAvailable"] = json!(outdated);
    data["gameRunning"] = json!(matches!(
        name,
        "22-running" | "31-running" | "32-game-running-windows" | "33-running"
    ));
    let launch = &mut data["launch"];
    launch["required"] = json!(!windows);
    launch["state"] = json!(if windows {
        "notRequired"
    } else if ambiguous || name == "24-manual" {
        "unknown"
    } else if missing && name != "24-steam-return" {
        "missing"
    } else {
        "set"
    });
    launch["steamRunning"] = json!(!matches!(name, "24-closed" | "31-steam"));
    if name == "23-linux-proton" {
        launch["proton"] = json!(true);
    }
    if ambiguous {
        launch["accountAmbiguous"] = json!(true);
        launch["reason"] = json!("steam_account_ambiguous");
        launch["accounts"] = json!([
            {"id":"1","personaName":"Planet","accountName":"planet","avatar":AVATAR,"hasGame":true},
            {"id":"2","personaName":"Planet 2","accountName":"planet2","hasGame":false}
        ]);
    }
    if let Some(reason) = name.strip_prefix("29-") {
        launch["reason"] = json!(reason.replace('-', "_"));
        if reason == "steam-option-conflict" {
            launch["current"] = json!("loader %command%");
        }
    }
    if name == "24-manual" {
        launch["reason"] = json!("steam_config_unreadable");
    }
    data
}
