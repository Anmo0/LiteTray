//! Test helper: points one OBS input at a device (to check that LiteTray corrects it).
//! cargo run -p litetray --example obs_set -- <scene> <input> <device id>
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.len() != 3 {
        println!("usage: obs_set <scene> <input> <device id>");
        return;
    }
    println!("{:?}", litetray::obs::apply(&a[0], &[(a[1].clone(), a[2].clone())]));
}
