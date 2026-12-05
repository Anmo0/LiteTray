//! Prints what LiteTray sees of Apollo's service: installed, ready (switch allowed), running.
fn main() {
    use litetray::apollo;
    println!("installed {} ready {} running {}", apollo::installed(), apollo::ready(), apollo::running());
}
