//! The app, split by topic. Each file adds methods to `App` or holds the helpers it uses.

pub(crate) mod demo;
mod tray;
mod sound;
mod display;
mod flyout;
mod menu_glass;
mod settings_glass;
mod settings_window;
mod battery;
mod prayer;
mod pomodoro;
mod window;
mod wiring;
mod helpers;

pub(crate) use helpers::*;
pub(crate) use menu_glass::MenuGlass;
pub(crate) use pomodoro::Do;
pub(crate) use settings_glass::{follow, SettingsGlass};
pub(crate) use tray::measuring;
pub(crate) use window::*;
pub(crate) use wiring::*;
