#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[cfg(target_os = "macos")]
mod large_allocations;

fn main() -> anyhow::Result<()> {
    adofai_mod_manager::run(adofai_mod_manager::RunOptions::default())
}
