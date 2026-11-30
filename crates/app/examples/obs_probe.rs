//! Read-only OBS check: logs in, prints scene, recording/streaming state and the device of the
//! inputs LiteTray manages. Changes nothing. cargo run -p litetray --example obs_probe
fn main() {
    match litetray::obs::status(&["Game", "Discord", "Media", "Audio Output Capture"]) {
        Ok(s) => println!("{s}"),
        Err(e) => println!("error: {e}"),
    }
}
