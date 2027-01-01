//! The app, split by topic. Each file adds methods to `App` or holds the helpers it uses.

mod tray;
mod sound;
mod display;
mod flyout;
mod menu_glass;
mod settings_frame;
mod settings_glass;
mod settings_window;
mod shortcuts;
mod battery;
mod own_buttons;
mod prayer;
mod pomodoro;
mod window;
mod customise;
mod wiring;
mod helpers;
mod link;

pub(crate) use customise::{wire_customise, Before};
pub(crate) use helpers::*;
pub(crate) use link::*;
pub(crate) use menu_glass::MenuGlass;
pub(crate) use own_buttons::{wire_buttons, Adding, LIST_BUTTONS};
pub(crate) use pomodoro::Do;
pub(crate) use shortcuts::{hear_keys, wire_shortcuts, Held, Taking, Word};
pub(crate) use settings_glass::{as_dressed, follow, SettingsGlass};

pub(crate) use window::*;
pub(crate) use wiring::*;
