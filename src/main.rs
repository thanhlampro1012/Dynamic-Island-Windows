// Dynamic Island Windows — Minimal PieWheel Companion
// Copyright (C) 2026 AndrewNg (AndrewQng) <https://github.com/AndrewQng/DynamicRust>
// SPDX-License-Identifier: GPL-3.0-only

#![cfg_attr(target_env = "gnu", allow(clippy::missing_const_for_thread_local))]
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use dynamic_rust::{notify_store, protocol, search_core};
mod app_icons;
mod backdrop;
mod clipboard;
mod config;
mod documents;
mod i18n;
mod notifications;
mod perf;
mod piewheel_link;
mod renderer;
mod system;
mod theme;
mod toast_ids;
mod tray;
mod ui;
mod win_app;

fn main() {
    win_app::run();
}
