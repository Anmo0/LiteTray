//! Pure logic for LiteTray. Nothing here calls Windows; the app crate supplies the seams.
pub mod setup;
pub mod pins;
pub mod brightness;
pub mod settings;
pub mod edid;
pub mod battery;
pub mod layout_fix;
pub mod sonar;
pub mod keeper;
pub mod mixer;
pub mod update;
pub mod prayer;
pub mod crash;
pub mod usage;
pub mod ai_prompt;
pub mod custom_battery;
pub mod headset_switch;
