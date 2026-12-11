// Dynamic Island Windows (based on Rustamic / DynamicRust)
// Copyright (C) 2026 AndrewNg (AndrewQng) <https://github.com/AndrewQng/DynamicRust>
// SPDX-License-Identifier: GPL-3.0-only

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod audio;
mod backdrop;
mod clipboard;
mod config;
mod documents;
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
mod ui;
mod win_app;

fn main() {
    win_app::run();
}
