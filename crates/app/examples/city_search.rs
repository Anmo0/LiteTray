//! Runs the Settings city search once: `city_search Cairo`.
fn main() {
    let q = std::env::args().nth(1).unwrap_or_else(|| "Cairo".into());
    for lang in ["en", "ar"] {
        let url = format!("https://geocoding-api.open-meteo.com/v1/search?name={}&count=8&language={lang}&format=json", litetray_core::prayer::url_encode(&q));
        match litetray::net::get(&url, "application/json", 8000) {
            Ok(b) => {
                for f in litetray_core::prayer::parse_found(&String::from_utf8_lossy(&b), if lang == "ar" { "، " } else { ", " }).iter().take(3) {
                    println!("[{lang}] {} — {} ({:.3}, {:.3}) id {}", f.name, f.area, f.lat, f.lon, f.id);
                }
            }
            Err(e) => println!("[{lang}] error: {e}"),
        }
    }
}
