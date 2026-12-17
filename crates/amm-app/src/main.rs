#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
fn main() -> anyhow::Result<()> {
    adofai_mod_manager::run(adofai_mod_manager::RunOptions::default())
}
