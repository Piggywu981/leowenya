// SPDX-License-Identifier: GPL-3.0-or-later

//! Leonwenya's launcher: one window to build the port with
//! `cargo build --release --locked -p victory`, then start the game through
//! `tools\launch-all-inputs.ps1`. Everything it does runs the repository's own commands;
//! nothing goes online.
//!
//! Its look comes from [`ui`], the launcher's own design system on stock iced 0.14, in two
//! palettes taken from the Sunset theme.

pub mod app;
pub mod backdrop;
pub mod commands;
pub mod cards;
pub mod config;
pub mod lang;
pub mod output;
pub mod process;
pub mod repo;
pub mod report;
pub mod scene;
pub mod state;
pub mod switches;
pub mod ui;
