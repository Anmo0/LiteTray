//! Dry run of "Keep Sonar's devices" on saved Sonar replies: what Save would store and what
//! LiteTray would change now. `cargo run -p litetray-core --example sonar_plan -- lists.json redirections.json`
use litetray_core::sonar::{self, Now, Saved};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let lists = sonar::parse_lists(&std::fs::read_to_string(&a[0]).unwrap());
    let red = sonar::parse_redirections(&std::fs::read_to_string(&a[1]).unwrap());
    let saved = Saved::from_lists(&lists, &Saved::default());
    println!("Save would store:\n  outputs: {:?}\n  outputs excluded: {:?}\n  mics: {:?}\n  mics excluded: {:?}\n  summary: {}", saved.outputs, saved.outputs_excluded, saved.mics, saved.mics_excluded, saved.summary());
    let ch = |c: &str| red.iter().find(|(x, _)| x == c).map(|(_, d)| d.as_str());
    let now = Now { lists: &lists, output: ch("game"), mic: ch("mic"), output_came_back: false, mic_came_back: false };
    let plan = sonar::plan(&saved, &now);
    println!("Changes now: {}", if plan.is_empty() { "none".to_string() } else { format!("{plan:#?}") });
    println!("New devices: {:?}", sonar::unknown_devices(&saved, &lists));
}
