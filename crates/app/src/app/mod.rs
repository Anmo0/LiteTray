//! The app, split by topic. Each file adds methods to `App` or holds the helpers it uses.

mod tray;
mod sound;
mod display;
mod flyout;
mod settings_window;
mod battery;
mod prayer;
mod pomodoro;
mod window;
mod wiring;
mod helpers;

pub(crate) use helpers::*;
pub(crate) use window::*;
pub(crate) use wiring::*;
