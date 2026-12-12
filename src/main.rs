// Dynamic Island Windows (based on Rustamic / DynamicRust)
// Copyright (C) 2026 AndrewNg (AndrewQng) <https://github.com/AndrewQng/DynamicRust>
// SPDX-License-Identifier: GPL-3.0-only

// Rust 1.100 GNU reports this lint inside the already-const thread_local macro.
#![cfg_attr(target_env = "gnu", allow(clippy::missing_const_for_thread_local))]
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use dynamic_rust::{protocol, search_core};
mod audio;
mod backdrop;
mod clipboard;
mod config;
mod document_setup;
mod documents;
mod document_preview;
mod i18n;
mod live_activity;
mod lyrics;
mod media;
mod notifications;
mod perf;
mod piewheel_link;
mod renderer;
mod system;
mod tray;
mod updates;
mod ui;
mod win_app;

fn main() {
    win_app::run();
}
