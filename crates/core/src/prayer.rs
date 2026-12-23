//! Prayer times by the Umm al-Qura method (the one Saudi Arabia uses): Fajr at the sun 18.5°
//! below the horizon, Asr when a shadow is its object's length plus the noon shadow, Maghrib
//! at sunset, and Isha 90 minutes after Maghrib (120 in Ramadan). The sun's position follows
//! the usual low-precision formulas (a minute or so of error), as in praytimes.org.

use std::borrow::Cow;

/// A city to compute prayer times for: latitude, longitude (east positive) and UTC offset.
#[derive(Clone, Debug, PartialEq)]
pub struct City {
    pub name: Cow<'static, str>,
    /// The city's Arabic name.
    pub ar: Cow<'static, str>,
    pub lat: f64,
    pub lon: f64,
    pub tz: f64,
}

const fn city(name: &'static str, ar: &'static str, lat: f64, lon: f64) -> City {
    City { name: Cow::Borrowed(name), ar: Cow::Borrowed(ar), lat, lon, tz: 3.0 }
}

/// Saudi cities and towns; the first is the default. Coordinates from GeoNames (CC BY 4.0).
pub const CITIES: &[City] = &[
    city("Riyadh", "الرياض", 24.7136, 46.6753),
    city("Jazan", "جازان", 16.8892, 42.5511),
    city("Makkah", "مكة المكرمة", 21.4225, 39.8262),
    city("Madinah", "المدينة المنورة", 24.4672, 39.6111),
    city("Jeddah", "جدة", 21.4858, 39.1925),
    city("Dammam", "الدمام", 26.4207, 50.0888),
    city("Khobar", "الخبر", 26.2172, 50.1971),
    city("Taif", "الطائف", 21.2703, 40.4158),
    city("Abha", "أبها", 18.2164, 42.5053),
    city("Khamis Mushait", "خميس مشيط", 18.3000, 42.7333),
    city("Najran", "نجران", 17.4924, 44.1277),
    city("Tabuk", "تبوك", 28.3835, 36.5662),
    city("Hail", "حائل", 27.5114, 41.7208),
    city("Buraidah", "بريدة", 26.3260, 43.9750),
    city("Al Ahsa", "الأحساء", 25.3830, 49.5860),
    city("Al Jouf", "الجوف", 29.9697, 40.2064),
    city("Arar", "عرعر", 30.9753, 41.0381),
    city("Al Bahah", "الباحة", 20.0129, 41.4677),
    city("Yanbu", "ينبع", 24.0895, 38.0618),
    // Riyadh region
    city("Al Kharj", "الخرج", 24.1554, 47.3346),
    city("Ad Diriyah", "الدرعية", 24.7519, 46.5387),
    city("Ad Dawadimi", "الدوادمي", 24.5077, 44.3924),
    city("Az Zulfi", "الزلفي", 26.2995, 44.8154),
    city("Al Majmaah", "المجمعة", 25.9110, 45.3567),
    city("Shaqra", "شقراء", 25.2402, 45.2510),
    city("Afif", "عفيف", 23.9065, 42.9172),
    city("Al Aflaj", "الأفلاج", 22.2921, 46.7238),
    city("As Sulayyil", "السليل", 20.4607, 45.5779),
    city("Wadi ad Dawasir", "وادي الدواسر", 20.4923, 44.7490),
    city("Ad Dilam", "الدلم", 23.9910, 47.1618),
    city("Hawtat Bani Tamim", "حوطة بني تميم", 23.4960, 46.8780),
    city("Al Hariq", "الحريق", 23.6355, 46.5064),
    city("Al Muzahimiyah", "المزاحمية", 24.4695, 46.2810),
    city("Rumah", "رماح", 25.5639, 47.1641),
    city("Hawtat Sudayr", "حوطة سدير", 25.5967, 45.6274),
    city("Thadiq", "ثادق", 25.2968, 45.8698),
    city("Huraymila", "حريملاء", 25.1258, 46.1286),
    city("Marat", "مرات", 25.0706, 45.4577),
    city("Al Uyaynah", "العيينة", 24.9074, 46.3846),
    city("Tumayr", "تمير", 25.7035, 45.8683),
    city("Al Artawiyah", "الأرطاوية", 26.5039, 45.3481),
    city("Al Ghat", "الغاط", 26.0290, 44.9470),
    // Makkah region
    city("Rabigh", "رابغ", 22.7986, 39.0349),
    city("Al Lith", "الليث", 20.1480, 40.2722),
    city("Al Qunfudhah", "القنفذة", 19.1264, 41.0789),
    city("Al Jumum", "الجموم", 21.6195, 39.6966),
    city("Al Kamil", "الكامل", 22.2606, 39.7969),
    city("Khulays", "خليص", 22.1555, 39.3201),
    city("Thuwal", "ثول", 22.2827, 39.1125),
    city("Ranyah", "رنية", 21.2504, 42.8475),
    city("Turabah", "تربة", 21.2141, 41.6331),
    city("Al Khurmah", "الخرمة", 21.9115, 42.0309),
    city("Al Muwayh", "المويه", 22.4333, 41.7583),
    city("Ash Shafa", "الشفا", 21.0727, 40.3184),
    city("Al Hada", "الهدا", 21.3590, 40.2803),
    // Madinah region
    city("Al Ula", "العلا", 26.6085, 37.9232),
    city("Badr", "بدر", 23.7829, 38.7905),
    city("Khaybar", "خيبر", 25.7134, 39.2803),
    city("Al Hanakiyah", "الحناكية", 24.8838, 40.5440),
    city("Mahd adh Dhahab", "مهد الذهب", 23.4997, 40.8841),
    city("Masturah", "مستورة", 23.1161, 38.8414),
    // Eastern Province
    city("Dhahran", "الظهران", 26.2886, 50.1140),
    city("Al Qatif", "القطيف", 26.5654, 50.0089),
    city("Al Jubail", "الجبيل", 27.0174, 49.6225),
    city("Al Mubarraz", "المبرز", 25.4077, 49.5903),
    city("Hafar Al Batin", "حفر الباطن", 28.4328, 45.9708),
    city("Al Khafji", "الخفجي", 28.4391, 48.4913),
    city("Abqaiq", "بقيق", 25.9340, 49.6688),
    city("Ras Tanura", "رأس تنورة", 26.7074, 50.0673),
    city("Sayhat", "سيهات", 26.4835, 50.0485),
    city("Safwa", "صفوى", 26.6497, 49.9552),
    city("Qaisumah", "القيصومة", 28.3112, 46.1273),
    city("An Nuayriyah", "النعيرية", 27.4732, 48.4748),
    city("As Saffaniyah", "السفانية", 27.9708, 48.7300),
    city("At Taraf", "الطرف", 25.3623, 49.7276),
    // Qassim region
    city("Unaizah", "عنيزة", 26.1000, 44.0000),
    city("Ar Rass", "الرس", 25.8694, 43.4973),
    city("Al Bukayriyah", "البكيرية", 26.1392, 43.6578),
    city("Al Badai", "البدائع", 25.9855, 43.7366),
    city("Al Mithnab", "المذنب", 25.8601, 44.2223),
    city("Riyadh Al Khabra", "رياض الخبراء", 26.0667, 43.5534),
    city("Uyun Al Jiwa", "عيون الجواء", 26.4983, 43.6312),
    city("Ash Shimasiyah", "الشماسية", 26.3261, 44.2587),
    city("An Nabhaniyah", "النبهانية", 25.8608, 43.0647),
    city("Uqlat As Suqur", "عقلة الصقور", 25.8292, 42.2012),
    // Asir region
    city("Bishah", "بيشة", 20.0005, 42.6052),
    city("An Namas", "النماص", 19.1455, 42.1201),
    city("Muhayil", "محايل عسير", 18.5464, 42.0489),
    city("Bariq", "بارق", 18.9297, 41.9295),
    city("Sarat Abidah", "سراة عبيدة", 18.0890, 43.1320),
    city("Tathlith", "تثليث", 19.5319, 43.5197),
    city("Al Majaridah", "المجاردة", 19.1320, 41.9240),
    city("Tanomah", "تنومة", 18.9535, 42.1703),
    // Jazan region
    city("Sabya", "صبيا", 17.1495, 42.6254),
    city("Abu Arish", "أبو عريش", 16.9689, 42.8325),
    city("Samtah", "صامطة", 16.5960, 42.9444),
    city("Ad Darb", "الدرب", 17.7229, 42.2526),
    city("Baysh", "بيش", 17.3760, 42.5387),
    city("Damad", "ضمد", 17.1043, 42.7816),
    city("Farasan", "فرسان", 16.7022, 42.1183),
    city("Fayfa", "فيفاء", 17.2806, 43.1373),
    city("Al Ahad Al Masarihah", "أحد المسارحة", 16.7099, 42.9550),
    city("Al Aridah", "العارضة", 17.0394, 43.0859),
    city("Ad Dair", "الداير", 17.3375, 43.1364),
    // Najran region
    city("Sharurah", "شرورة", 17.4908, 47.1126),
    city("Habuna", "حبونا", 17.8472, 44.0208),
    city("Yadamah", "يدمة", 18.5292, 44.2031),
    // Al Bahah region
    city("Baljurashi", "بلجرشي", 19.8594, 41.5572),
    city("Al Mikhwah", "المخواة", 19.7794, 41.4356),
    city("Al Aqiq", "العقيق", 20.2736, 41.6643),
    // Tabuk region
    city("Umluj", "أملج", 25.0213, 37.2685),
    city("Al Wajh", "الوجه", 26.2309, 36.4649),
    city("Duba", "ضباء", 27.3513, 35.6901),
    city("Haql", "حقل", 29.2863, 34.9469),
    city("Tayma", "تيماء", 27.6223, 38.5388),
    // Hail region
    city("Baqaa", "بقعاء", 27.9065, 42.3890),
    city("Ash Shinan", "الشنان", 27.1748, 42.4449),
    city("Mawqaq", "موقق", 27.3840, 41.1764),
    city("Al Hait", "الحائط", 25.9861, 40.4721),
    // Northern regions and Al Jouf
    city("Rafha", "رفحاء", 29.6343, 43.5194),
    city("Turaif", "طريف", 31.6725, 38.6637),
    city("Al Uwayqilah", "العويقيلة", 30.3628, 42.2394),
    city("Al Qurayyat", "القريات", 31.3318, 37.3428),
    city("Tabarjal", "طبرجل", 30.4999, 38.2160),
    city("Dumat Al Jandal", "دومة الجندل", 29.8148, 39.8572),
];

/// A city as stored in settings: a name from `CITIES`, or a searched place as
/// `name|arabic name|latitude|longitude[|UTC offset]`. Saudi places carry their offset (3);
/// places found online leave it out and use the PC's own (`local_tz`), which follows daylight
/// saving: they're the city the PC is in.
pub fn city_from_setting(s: &str, local_tz: f64) -> City {
    let parts: Vec<&str> = s.split('|').map(str::trim).collect();
    if parts.len() == 4 || parts.len() == 5 {
        let (name, ar) = (parts[0], parts[1]);
        let tz = parts.get(4).and_then(|t| t.parse::<f64>().ok()).filter(|t| t.abs() <= 14.0).unwrap_or(local_tz);
        if let (Ok(lat), Ok(lon)) = (parts[2].parse::<f64>(), parts[3].parse::<f64>()) {
            if !name.is_empty() && lat.abs() <= 90.0 && lon.abs() <= 180.0 {
                let ar = if ar.is_empty() { name } else { ar };
                return City { name: Cow::Owned(name.into()), ar: Cow::Owned(ar.into()), lat, lon, tz };
            }
        }
    }
    city_by_name(s)
}

/// How a searched place is written to settings (see `city_from_setting`).
pub fn city_setting(name: &str, ar: &str, lat: f64, lon: f64, tz: Option<f64>) -> String {
    let clean = |s: &str| s.replace(['|', '\n', '\r'], " ").trim().to_string();
    let tz = tz.map(|t| format!("|{t}")).unwrap_or_default();
    format!("{}|{}|{lat:.4}|{lon:.4}{tz}", clean(name), clean(ar))
}

// ---------- every Saudi town and village, searchable offline ----------

/// GeoNames' populated places in Saudi Arabia (4,500+), most important first.
const SAUDI_PLACES: &str = include_str!("../data/saudi_places.tsv");

/// A Saudi place from the built-in list.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub en: &'static str,
    /// Arabic name; empty when GeoNames has none (about a third of the villages).
    pub ar: &'static str,
    pub region_en: &'static str,
    pub region_ar: &'static str,
    pub lat: f64,
    pub lon: f64,
}

/// A GeoNames region code's name.
pub fn region(code: &str) -> (&'static str, &'static str) {
    match code {
        "02" => ("Al Bahah", "الباحة"),
        "05" => ("Madinah", "المدينة المنورة"),
        "06" => ("Eastern Province", "الشرقية"),
        "08" => ("Al Qassim", "القصيم"),
        "10" => ("Riyadh", "الرياض"),
        "11" => ("Asir", "عسير"),
        "13" => ("Hail", "حائل"),
        "14" => ("Makkah", "مكة المكرمة"),
        "15" => ("Northern Borders", "الحدود الشمالية"),
        "16" => ("Najran", "نجران"),
        "17" => ("Jazan", "جازان"),
        "19" => ("Tabuk", "تبوك"),
        "20" => ("Al Jouf", "الجوف"),
        _ => ("", ""),
    }
}

/// Every place in the built-in list.
pub fn saudi_places() -> impl Iterator<Item = Place> {
    SAUDI_PLACES.lines().filter(|l| !l.starts_with('#')).filter_map(|l| {
        let f: Vec<&str> = l.split('\t').collect();
        let (region_en, region_ar) = region(f.get(4)?);
        Some(Place { en: f.first()?, ar: f.get(1)?, region_en, region_ar, lat: f.get(2)?.parse().ok()?, lon: f.get(3)?.parse().ok()? })
    })
}

/// Folds spelling differences away for matching: case, Arabic tashkeel and tatweel, the forms
/// of alif, ة/ه, ى/ي, and punctuation such as the apostrophes in "Ha'il".
pub fn fold(s: &str) -> String {
    let mut out = String::new();
    for ch in s.chars().flat_map(char::to_lowercase) {
        match ch {
            '\u{064B}'..='\u{0652}' | '\u{0640}' | '\'' | '`' | '’' | 'ʼ' | 'ʻ' => {}
            'أ' | 'إ' | 'آ' | 'ٱ' => out.push('ا'),
            'ة' => out.push('ه'),
            'ى' => out.push('ي'),
            'ؤ' => out.push('و'),
            'ئ' => out.push('ي'),
            '-' | '_' | ',' | '،' => out.push(' '),
            c => out.push(c),
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Saudi places matching `q` in Arabic or English: exact names first, then names starting
/// with it, then a word starting with it, then containing it; bigger places first within each.
pub fn search_saudi(q: &str, max: usize) -> Vec<Place> {
    let q = fold(q);
    if q.chars().count() < 2 {
        return Vec::new();
    }
    let score = |name: &str| -> Option<u8> {
        if name.is_empty() {
            return None;
        }
        let n = fold(name);
        // "Al Ghat" / "الغاط" also match "Ghat" / "غاط".
        let bare = n.strip_prefix("al ").or_else(|| n.strip_prefix("ال")).unwrap_or(&n);
        if n == q || bare == q {
            Some(0)
        } else if n.starts_with(&q) || bare.starts_with(&q) {
            Some(1)
        } else if n.split(' ').any(|w| w.starts_with(&q) || w.strip_prefix("ال").is_some_and(|w| w.starts_with(&q))) {
            Some(2)
        } else if n.contains(&q) {
            Some(3)
        } else {
            None
        }
    };
    let mut hits: Vec<(u8, usize, Place)> = saudi_places()
        .enumerate()
        .filter_map(|(i, p)| [score(p.en), score(p.ar)].into_iter().flatten().min().map(|s| (s, i, p)))
        .collect();
    hits.sort_by_key(|h| (h.0, h.1));
    hits.into_iter().map(|h| h.2).take(max).collect()
}

pub fn city_by_name(name: &str) -> City {
    CITIES.iter().find(|c| c.name.eq_ignore_ascii_case(name.trim())).cloned().unwrap_or_else(|| CITIES[0].clone())
}

/// The order cities are listed in Settings: Riyadh, then alphabetical by Arabic name
/// (ignoring the article "ال" and hamza forms of alif).
pub fn cities_in_menu_order() -> Vec<&'static City> {
    let key = |c: &City| -> String {
        let s = c.ar.strip_prefix("ال").unwrap_or(&c.ar);
        s.chars().map(|ch| if matches!(ch, 'أ' | 'إ' | 'آ') { 'ا' } else { ch }).collect()
    };
    let mut rest: Vec<&City> = CITIES[1..].iter().collect();
    rest.sort_by_key(|c| key(c));
    std::iter::once(&CITIES[0]).chain(rest).collect()
}

/// A place from an online search (Open-Meteo's geocoding, built on GeoNames).
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub id: u64,
    pub name: String,
    /// Region and country, for telling same-named places apart.
    pub area: String,
    /// ISO country code ("SA", "EG").
    pub country: String,
    pub lat: f64,
    pub lon: f64,
}

/// Parses an Open-Meteo geocoding reply (`{"results": [{"id", "name", "latitude", ...}]}`).
/// `sep` joins region and country: ", " in English, "، " in Arabic.
pub fn parse_found(json: &str, sep: &str) -> Vec<Found> {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(json) else { return Vec::new() };
    let Some(list) = v.get("results").and_then(|r| r.as_array()) else { return Vec::new() };
    list.iter()
        .filter_map(|r| {
            let s = |k: &str| r.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
            let area = [s("admin1"), s("country")].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(sep);
            Some(Found { id: r.get("id")?.as_u64()?, name: s("name"), area, country: s("country_code"), lat: r.get("latitude")?.as_f64()?, lon: r.get("longitude")?.as_f64()? })
        })
        .filter(|f| !f.name.is_empty())
        .collect()
}

/// Percent-encodes text for a URL query.
pub fn url_encode(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// The five prayers (Sunrise is shown but has no adhan or iqama).
pub const NAMES: [&str; 6] = ["Fajr", "Sunrise", "Dhuhr", "Asr", "Maghrib", "Isha"];
pub const NAMES_AR: [&str; 6] = ["الفجر", "الشروق", "الظهر", "العصر", "المغرب", "العشاء"];

/// Language of the prayer card and the taskbar readout.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    Ar,
    En,
}

impl Lang {
    pub fn from_code(s: &str) -> Lang {
        if s.trim().eq_ignore_ascii_case("en") {
            Lang::En
        } else {
            Lang::Ar
        }
    }
    pub fn code(self) -> &'static str {
        match self {
            Lang::Ar => "ar",
            Lang::En => "en",
        }
    }
    pub fn name(self, i: usize) -> &'static str {
        match self {
            Lang::Ar => NAMES_AR[i],
            Lang::En => NAMES[i],
        }
    }
}

const HIJRI_MONTHS: [&str; 12] = ["محرم", "صفر", "ربيع الأول", "ربيع الآخر", "جمادى الأولى", "جمادى الآخرة", "رجب", "شعبان", "رمضان", "شوال", "ذو القعدة", "ذو الحجة"];
const HIJRI_MONTHS_EN: [&str; 12] = ["Muharram", "Safar", "Rabi al-Awwal", "Rabi al-Thani", "Jumada al-Ula", "Jumada al-Akhirah", "Rajab", "Shaban", "Ramadan", "Shawwal", "Dhu al-Qadah", "Dhu al-Hijjah"];

/// "25 جمادى الآخرة 1448 هـ" / "25 Jumada al-Akhirah 1448 AH" from a Hijri (year, month, day).
pub fn hijri_text((hy, hm, hd): (i32, u32, u32), lang: Lang) -> String {
    let i = (hm.clamp(1, 12) - 1) as usize;
    match lang {
        Lang::Ar => format!("{hd} {} {hy} هـ", HIJRI_MONTHS[i]),
        Lang::En => format!("{hd} {} {hy} AH", HIJRI_MONTHS_EN[i]),
    }
}

/// Countdown in the card: "1h 05m 09s" / "1:05:09" (Arabic sits under "الإقامة بعد", so plain
/// digits read as a countdown; letters mixed into numbers would come out in the wrong order).
pub fn countdown_in(secs: u32, lang: Lang) -> String {
    match lang {
        Lang::En => countdown(secs),
        Lang::Ar => {
            let (h, m, s) = (secs / 3600, secs / 60 % 60, secs % 60);
            if h > 0 {
                format!("{h}:{m:02}:{s:02}")
            } else {
                format!("{m}:{s:02}")
            }
        }
    }
}


/// The longer of two countdowns with every digit a 0: the card sizes both by it, so they match
/// and keep their size from one second to the next, whatever the digits.
pub fn widest(a: &str, b: &str) -> String {
    let longer = if b.chars().count() > a.chars().count() { b } else { a };
    longer.chars().map(|c| if c.is_ascii_digit() { '0' } else { c }).collect()
}

/// Taskbar form: "1h 05m" / "1س 05د".
pub fn short_in(secs: u32, lang: Lang) -> String {
    match lang {
        Lang::En => short(secs),
        Lang::Ar => match secs.div_ceil(60) {
            0 => "<1د".into(),
            m if m < 60 => format!("{m}د"),
            m => format!("{}س {:02}د", m / 60, m % 60),
        },
    }
}

/// "3:52 PM" / "3:52 م".
pub fn clock_in(minutes: u32, lang: Lang) -> String {
    match lang {
        Lang::En => clock(minutes),
        Lang::Ar => {
            let (h, m) = (minutes / 60 % 24, minutes % 60);
            let h12 = if h % 12 == 0 { 12 } else { h % 12 };
            format!("{h12}:{m:02} {}", if h < 12 { "ص" } else { "م" })
        }
    }
}

/// Minutes after sunrise when the sunrise time ends (the sun a spear's length up), shown
/// in the iqama column of the Sunrise row.
pub const SUNRISE_ENDS: u32 = 15;

/// Minutes from adhan to iqama in Saudi mosques: Fajr, Dhuhr, Asr, Maghrib, Isha.
pub const DEFAULT_IQAMA: [u32; 5] = [25, 20, 20, 10, 20];

fn sin(d: f64) -> f64 {
    d.to_radians().sin()
}
fn cos(d: f64) -> f64 {
    d.to_radians().cos()
}
fn fix(a: f64, b: f64) -> f64 {
    let r = a % b;
    if r < 0.0 {
        r + b
    } else {
        r
    }
}

fn julian(y: i32, m: u32, d: u32) -> f64 {
    let (mut y, mut m) = (y as f64, m as f64);
    if m <= 2.0 {
        y -= 1.0;
        m += 12.0;
    }
    let a = (y / 100.0).floor();
    let b = 2.0 - a + (a / 4.0).floor();
    (365.25 * (y + 4716.0)).floor() + (30.6001 * (m + 1.0)).floor() + d as f64 + b - 1524.5
}

/// (declination in degrees, equation of time in hours) at Julian day `jd`.
fn sun(jd: f64) -> (f64, f64) {
    let d = jd - 2451545.0;
    let g = fix(357.529 + 0.98560028 * d, 360.0);
    let q = fix(280.459 + 0.98564736 * d, 360.0);
    let l = fix(q + 1.915 * sin(g) + 0.020 * sin(2.0 * g), 360.0);
    let e = 23.439 - 0.00000036 * d;
    let ra = fix((cos(e) * sin(l)).atan2(cos(l)).to_degrees() / 15.0, 24.0);
    let decl = (sin(e) * sin(l)).asin().to_degrees();
    (decl, q / 15.0 - ra)
}

/// Today's times in hours after local midnight: Fajr, Sunrise, Dhuhr, Asr, Maghrib, Isha.
pub fn times(y: i32, m: u32, d: u32, c: &City, ramadan: bool) -> [f64; 6] {
    let jd = julian(y, m, d) - c.lon / (15.0 * 24.0);
    let noon = |t: f64| fix(12.0 - sun(jd + t).1, 24.0);
    // Hours from noon until the sun is `angle` degrees below the horizon.
    let span = |angle: f64, t: f64| {
        let decl = sun(jd + t).0;
        let x = (-sin(angle) - sin(decl) * sin(c.lat)) / (cos(decl) * cos(c.lat));
        x.clamp(-1.0, 1.0).acos().to_degrees() / 15.0
    };
    let asr_angle = |t: f64| {
        let decl = sun(jd + t).0;
        // Shadow ratio 1 (plus the noon shadow); the angle is the sun's altitude below 0.
        -(1.0 / (1.0 + (c.lat - decl).abs().to_radians().tan())).atan().to_degrees()
    };
    // Guesses (hours), refined twice, each using the previous estimate's day fraction.
    let mut t = [5.0, 6.0, 12.0, 13.0, 18.0];
    for _ in 0..2 {
        let f = t.map(|h| h / 24.0);
        t = [
            noon(f[0]) - span(18.5, f[0]),
            noon(f[1]) - span(0.833, f[1]),
            noon(f[2]),
            noon(f[3]) + span(asr_angle(f[3]), f[3]),
            noon(f[4]) + span(0.833, f[4]),
        ];
    }
    let shift = c.tz - c.lon / 15.0;
    let maghrib = t[4] + shift;
    [t[0] + shift, t[1] + shift, t[2] + shift, t[3] + shift, maghrib, maghrib + if ramadan { 2.0 } else { 1.5 }]
}

/// Prayer times for a date as whole minutes after midnight (rounded to the nearest minute).
/// `ramadan` comes from Windows' Umm al-Qura calendar (the app's only Hijri source).
pub fn day_minutes(y: i32, m: u32, d: u32, c: &City, ramadan: bool) -> [u32; 6] {
    times(y, m, d, c, ramadan).map(|h| (h * 60.0).round().max(0.0) as u32)
}

/// Where we are in the day: the prayer coming up (index into NAMES) and when its adhan and
/// iqama are, in seconds after today's midnight (past 86400 for tomorrow's Fajr).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Next {
    pub prayer: usize,
    pub adhan: u32,
    pub iqama: u32,
}

/// How far the day has come along the five prayers set evenly on a line, 0 (Fajr) to 1 (Isha).
/// `now` is seconds after midnight, `today` minutes.
pub fn along(now: u32, today: &[u32; 6]) -> f32 {
    let stops = [0, 2, 3, 4, 5].map(|i: usize| today[i] * 60);
    match stops.iter().rposition(|t| *t <= now) {
        None => 0.0,
        Some(4) => 1.0,
        Some(k) => (k as f32 + (now - stops[k]) as f32 / (stops[k + 1] - stops[k]).max(1) as f32) / 4.0,
    }
}

/// The next prayer whose iqama hasn't come yet. `now` is seconds after midnight.
pub fn next(now: u32, today: &[u32; 6], tomorrow_fajr: u32, iqama: &[u32; 5]) -> Next {
    for (k, p) in [0usize, 2, 3, 4, 5].into_iter().enumerate() {
        let adhan = today[p] * 60;
        let iq = adhan + iqama[k] * 60;
        if now < iq {
            return Next { prayer: p, adhan, iqama: iq };
        }
    }
    let adhan = 86_400 + tomorrow_fajr * 60;
    Next { prayer: 0, adhan, iqama: adhan + iqama[0] * 60 }
}

/// Says each prayer once, when its adhan comes.
#[derive(Default)]
pub struct Caller {
    said: Option<((i32, u32, u32), usize)>,
}

impl Caller {
    /// How long after the adhan "now" is still true, in seconds. The readout wakes once a minute,
    /// so this is a little over one: a wake that a clock change moved still finds the adhan, and
    /// a PC that slept through it says nothing late.
    const STILL_NOW: u32 = 90;

    /// The prayer to say at `now` (seconds of the day `date`), when there is one.
    pub fn due(&mut self, date: (i32, u32, u32), now: u32, today: &[u32; 6]) -> Option<usize> {
        let p = [0usize, 2, 3, 4, 5].into_iter().find(|&p| (today[p] * 60..today[p] * 60 + Self::STILL_NOW).contains(&now))?;
        (self.said.replace((date, p)) != Some((date, p))).then_some(p)
    }
}

/// "حان الآن وقت صلاة العصر" / "It's time for Asr".
pub fn call_text(prayer: usize, lang: Lang) -> String {
    let name = lang.name(prayer);
    match lang {
        Lang::Ar => format!("حان الآن وقت صلاة {name}"),
        Lang::En => format!("It\u{2019}s time for {name}"),
    }
}

/// How far along the wait is, 0.0 to 1.0, for the progress ring of the timeline card: from the
/// time before the next prayer (sunrise counts, so Dhuhr fills from sunrise) to its adhan, then
/// from the adhan to the iqama. `now` and `n` are seconds, as from `next`; `today` is minutes.
pub fn progress(now: u32, today: &[u32; 6], n: &Next) -> f32 {
    let now = now as i64;
    let (from, to) = if now < n.adhan as i64 {
        let from = if n.prayer == 0 {
            // Fajr: from tonight's Isha when it is tomorrow's, else from last night's.
            today[5] as i64 * 60 - if n.adhan >= 86_400 { 0 } else { 86_400 }
        } else {
            today[n.prayer - 1] as i64 * 60
        };
        (from, n.adhan as i64)
    } else {
        (n.adhan as i64, n.iqama as i64)
    };
    if to <= from {
        return 1.0;
    }
    ((now - from) as f32 / (to - from) as f32).clamp(0.0, 1.0)
}

/// Civil date and seconds after midnight at UTC offset `tz` hours, from Unix seconds.
pub fn local(unix: u64, tz: f64) -> (i32, u32, u32, u32) {
    let t = unix as i64 + (tz * 3600.0) as i64;
    let (days, secs) = (t.div_euclid(86_400), t.rem_euclid(86_400) as u32);
    // Howard Hinnant's civil_from_days.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = (yoe + era * 400 + if m <= 2 { 1 } else { 0 }) as i32;
    (y, m, d, secs)
}

/// One local date's prayer times, worked out once and kept until the date or the place
/// changes. The readout used to redo the astronomy for today and tomorrow, and ask Windows
/// for the Hijri date twice, on every tick.
#[derive(Clone, Debug, PartialEq)]
pub struct Day {
    pub date: (i32, u32, u32),
    pub city: City,
    /// Umm al-Qura date (year, month, day), when Windows has it.
    pub hijri: Option<(i32, u32, u32)>,
    pub today: [u32; 6],
    pub fajr_tomorrow: u32,
}

impl Day {
    /// `hijri` turns a civil date into the Umm al-Qura one (the app asks Windows).
    pub fn new(date: (i32, u32, u32), city: &City, hijri: impl Fn(i32, u32, u32) -> Option<(i32, u32, u32)>) -> Day {
        let (y, m, d) = date;
        let h = hijri(y, m, d);
        let today = day_minutes(y, m, d, city, h.is_some_and(|h| h.1 == 9));
        let (ty, tm, td) = tomorrow(y, m, d);
        let fajr_tomorrow = day_minutes(ty, tm, td, city, hijri(ty, tm, td).is_some_and(|h| h.1 == 9))[0];
        Day { date, city: city.clone(), hijri: h, today, fajr_tomorrow }
    }

    /// The cached day in `slot`, made again only when the date or the place differs.
    pub fn cached<'a>(slot: &'a mut Option<Day>, date: (i32, u32, u32), city: &City, hijri: impl Fn(i32, u32, u32) -> Option<(i32, u32, u32)>) -> &'a Day {
        if !slot.as_ref().is_some_and(|d| d.date == date && d.city == *city) {
            *slot = Some(Day::new(date, city, hijri));
        }
        slot.as_ref().expect("just filled")
    }
}

/// How long until the prayer readout needs drawing again, in milliseconds, from the Unix
/// time in milliseconds. The taskbar text counts whole minutes and every adhan and iqama
/// falls on a minute, so with the card closed the text only changes at the turn of a minute:
/// one wake a minute instead of sixty. The open card counts seconds, so it ticks every second.
/// A small margin lands each wake just past the turn rather than just before it.
pub fn next_tick_ms(unix_ms: u64, card_open: bool) -> u64 {
    const MARGIN: u64 = 30;
    let step = if card_open { 1_000 } else { 60_000 };
    step - unix_ms % step + MARGIN
}

/// The day after (y, m, d).
pub fn tomorrow(y: i32, m: u32, d: u32) -> (i32, u32, u32) {
    let (y2, m2, d2, _) = local((julian(y, m, d) + 0.5 - 2440587.5) as u64 * 86_400 + 86_400, 0.0);
    (y2, m2, d2)
}

/// "1h 05m 09s", or "5m 09s" under an hour (not "5:09", which reads as a time of day).
pub fn countdown(secs: u32) -> String {
    let (h, m, s) = (secs / 3600, secs / 60 % 60, secs % 60);
    if h > 0 {
        format!("{h}h {m:02}m {s:02}s")
    } else {
        format!("{m}m {s:02}s")
    }
}

/// Short form for the taskbar: "1h 05m", "23m", "<1m".
pub fn short(secs: u32) -> String {
    let mins = secs.div_ceil(60);
    match mins {
        0 => "<1m".into(),
        m if m < 60 => format!("{m}m"),
        m => format!("{}h {:02}m", m / 60, m % 60),
    }
}

/// "3:52 PM" from minutes after midnight.
pub fn clock(minutes: u32) -> String {
    let (h, m) = (minutes / 60 % 24, minutes % 60);
    let h12 = if h % 12 == 0 { 12 } else { h % 12 };
    format!("{h12}:{m:02} {}", if h < 12 { "AM" } else { "PM" })
}

#[cfg(test)]
mod tests {
    #[test]
    fn closed_card_wakes_at_the_turn_of_each_minute() {
        // 12:00:00.000 UTC, 12:00:59.990 and 12:00:00.500.
        let noon = 1_765_454_400_000u64;
        assert_eq!(super::next_tick_ms(noon, false), 60_030);
        assert_eq!(super::next_tick_ms(noon + 59_990, false), 40);
        assert_eq!(super::next_tick_ms(noon + 500, false), 59_530);
        // Never more than a minute and a bit, so a clock change or a wake from sleep shows soon.
        for ms in (0..120_000).step_by(997) {
            let t = super::next_tick_ms(noon + ms, false);
            assert!((30..=60_030).contains(&t));
            assert_eq!((noon + ms + t) % 60_000, 30, "lands just past a minute");
        }
    }

    #[test]
    fn open_card_ticks_on_each_second() {
        let t = 1_765_454_400_250u64;
        assert_eq!(super::next_tick_ms(t, true), 780);
        assert_eq!((t + super::next_tick_ms(t, true)) % 1_000, 30);
    }

    #[test]
    fn a_day_is_worked_out_once_per_date_and_place() {
        use std::cell::Cell;
        let calls = Cell::new(0);
        let hijri = |_: i32, _: u32, m: u32| {
            calls.set(calls.get() + 1);
            Some((1448, 6, m))
        };
        let riyadh = super::city_by_name("Riyadh");
        let mut slot = None;
        let day = super::Day::cached(&mut slot, (2026, 12, 11), &riyadh, hijri).clone();
        assert_eq!(day.today, super::day_minutes(2026, 12, 11, &riyadh, false));
        assert_eq!(day.fajr_tomorrow, super::day_minutes(2026, 12, 12, &riyadh, false)[0]);
        assert_eq!(day.hijri, Some((1448, 6, 11)));
        let after_first = calls.get();
        for _ in 0..1_000 {
            super::Day::cached(&mut slot, (2026, 12, 11), &riyadh, hijri);
        }
        assert_eq!(calls.get(), after_first, "the same day is never worked out again");
        super::Day::cached(&mut slot, (2026, 12, 12), &riyadh, hijri);
        assert_eq!(slot.as_ref().unwrap().date, (2026, 12, 12));
        let jazan = super::city_by_name("Jazan");
        super::Day::cached(&mut slot, (2026, 12, 12), &jazan, hijri);
        assert_eq!(slot.as_ref().unwrap().city, jazan);
        assert_eq!(calls.get(), after_first + 4);
    }

    #[test]
    fn ramadan_from_the_hijri_date_moves_isha() {
        let riyadh = super::city_by_name("Riyadh");
        let plain = super::Day::new((2027, 2, 20), &riyadh, |_, _, _| Some((1448, 8, 1)));
        let ramadan = super::Day::new((2027, 2, 20), &riyadh, |_, _, _| Some((1448, 9, 1)));
        assert_eq!(ramadan.today[5], super::day_minutes(2027, 2, 20, &riyadh, true)[5]);
        assert!(ramadan.today[5] > plain.today[5]);
    }

    use super::*;

    fn hm(s: &str) -> u32 {
        let (h, m) = s.split_once(':').unwrap();
        h.parse::<u32>().unwrap() * 60 + m.parse::<u32>().unwrap()
    }

    #[test]
    fn riyadh_matches_umm_al_qura_within_two_minutes() {
        // Umm al-Qura calendar, Riyadh, 2026-12-05 (timesprayer.com, ihijri.com): Fajr 5:00,
        // Sunrise 6:23, Dhuhr 11:43, Asr 2:44 PM, Maghrib 5:04 PM, Isha 6:34 PM.
        let got = day_minutes(2026, 12, 5, &city_by_name("Riyadh"), false);
        let want = ["05:00", "06:23", "11:43", "14:44", "17:04", "18:34"].map(hm);
        for i in 0..6 {
            assert!(got[i].abs_diff(want[i]) <= 2, "{}: got {} want {}", NAMES[i], clock(got[i]), clock(want[i]));
        }
    }

    #[test]
    fn jazan_matches_umm_al_qura_within_a_minute() {
        // saudiprayertimes.com, Jazan, 2026-12-05: Fajr 5:06, Dhuhr 12:00, Asr 3:13 PM,
        // Maghrib 5:35 PM, Isha 7:05 PM.
        let got = day_minutes(2026, 12, 5, &city_by_name("Jazan"), false);
        for (i, want) in [(0, "05:06"), (2, "12:00"), (3, "15:13"), (4, "17:35"), (5, "19:05")] {
            assert!(got[i].abs_diff(hm(want)) <= 1, "{}: got {}", NAMES[i], clock(got[i]));
        }
    }

    #[test]
    fn isha_is_two_hours_after_maghrib_in_ramadan() {
        // 2027-02-20 falls in Ramadan 1448 (the app learns that from Windows).
        let t = day_minutes(2027, 2, 20, &city_by_name("Jazan"), true);
        assert_eq!(t[5] - t[4], 120);
        let t = day_minutes(2026, 12, 5, &city_by_name("Jazan"), false);
        assert_eq!(t[5] - t[4], 90);
    }

    #[test]
    fn next_walks_from_adhan_to_iqama_to_the_next_prayer() {
        let today = [300, 380, 708, 889, 915, 1005];
        let iq = DEFAULT_IQAMA;
        // Before Dhuhr's adhan.
        assert_eq!(next(700 * 60, &today, 301, &iq), Next { prayer: 2, adhan: 708 * 60, iqama: 728 * 60 });
        // Between Dhuhr's adhan and iqama: still Dhuhr.
        assert_eq!(next(720 * 60, &today, 301, &iq).prayer, 2);
        // After Dhuhr's iqama: Asr.
        assert_eq!(next(728 * 60, &today, 301, &iq).prayer, 3);
        // After Isha's iqama: tomorrow's Fajr.
        let n = next(1030 * 60, &today, 301, &iq);
        assert_eq!((n.prayer, n.adhan), (0, 86_400 + 301 * 60));
    }

    #[test]
    fn the_day_moves_along_its_five_prayers() {
        let today = [300, 380, 708, 889, 915, 1005];
        assert_eq!(along(0, &today), 0.0);
        assert_eq!(along(300 * 60, &today), 0.0);
        assert_eq!(along(708 * 60, &today), 0.25);
        // Halfway from Dhuhr to Asr.
        assert!((along((708 + 889) * 30, &today) - 0.375).abs() < 0.001);
        assert_eq!(along(1005 * 60, &today), 1.0);
        assert_eq!(along(86_399, &today), 1.0);
    }

    #[test]
    fn progress_fills_toward_the_adhan_then_the_iqama() {
        let today = [300, 380, 708, 889, 915, 1005];
        let iq = DEFAULT_IQAMA;
        let at = |min: u32| {
            let n = next(min * 60, &today, 301, &iq);
            progress(min * 60, &today, &n)
        };
        // Dhuhr fills from sunrise (380) to its adhan (708): halfway at 544.
        assert!((at(544) - 0.5).abs() < 0.01);
        assert_eq!(at(380), 0.0);
        // At the adhan the ring starts over toward the iqama (20 minutes later).
        assert_eq!(at(708), 0.0);
        assert!((at(718) - 0.5).abs() < 0.01);
        // After Isha: tomorrow's Fajr fills from tonight's Isha.
        let n = next(1200 * 60, &today, 301, &iq);
        let p = progress(1200 * 60, &today, &n);
        assert!(p > 0.0 && p < 1.0);
        // Before Fajr: from last night's Isha, so it is well along by 4 AM.
        assert!(at(240) > 0.7 && at(240) < 1.0);
    }

    #[test]
    fn each_prayer_is_said_once_when_its_adhan_comes() {
        let today = [333, 415, 740, 924, 1065, 1155];
        let date = (2026, 12, 24);
        // A day of wakes at every turn of a minute, each a little late.
        let mut c = Caller::default();
        let said: Vec<_> = (0..1440).filter_map(|m| c.due(date, m * 60 + m % 3, &today).map(|p| (p, m))).collect();
        assert_eq!(said, [(0, 333), (2, 740), (3, 924), (4, 1065), (5, 1155)], "not the sunrise");
        // With the card open it wakes every second.
        let mut c = Caller::default();
        assert_eq!((924 * 60 - 5..924 * 60 + 200).filter(|&s| c.due(date, s, &today).is_some()).collect::<Vec<_>>(), [924 * 60]);
        // Wakes thrown off by a clock change are a minute apart, wherever they fall.
        for off in 0..61 {
            let mut c = Caller::default();
            assert_eq!((0..5).filter(|i| c.due(date, 924 * 60 - 60 + off + i * 61, &today).is_some()).count(), 1, "{off}");
        }
        // The clock set back over an adhan already said; a PC that woke long after one.
        assert_eq!(c.due(date, 924 * 60 - 30, &today), None);
        assert_eq!(c.due(date, 924 * 60 + 1, &today), None);
        assert_eq!(c.due(date, 1065 * 60 + 600, &today), None);
        // The same prayer the next day.
        assert_eq!(c.due((2026, 12, 25), 924 * 60, &today), Some(3));
        assert_eq!(call_text(3, Lang::Ar), "حان الآن وقت صلاة العصر");
        assert_eq!(call_text(0, Lang::En), "It\u{2019}s time for Fajr");
    }

    #[test]
    fn both_countdowns_are_sized_by_the_longer_one() {
        assert_eq!(widest("54m 57s", "1h 14m 57s"), "0h 00m 00s");
        assert_eq!(widest("12m 03s", "8m 57s"), "00m 00s");
        assert_eq!(widest("9:52:16", "10:17:16"), "00:00:00");
    }

    #[test]
    fn formats() {
        assert_eq!(countdown(3909), "1h 05m 09s");
        assert_eq!(countdown(309), "5m 09s");
        assert_eq!(short(30), "1m");
        assert_eq!(short(3900), "1h 05m");
        assert_eq!(clock(889), "2:49 PM");
        assert_eq!(clock(5), "12:05 AM");
        assert_eq!(city_by_name("jazan").name, "Jazan");
        assert_eq!(city_by_name("Nowhere").name, "Riyadh");
        // 2026-12-05 15:30:00 UTC+3 = 12:30:00 UTC.
        assert_eq!(local(1_796_473_800, 3.0), (2026, 12, 5, 15 * 3600 + 30 * 60));
        assert_eq!(tomorrow(2026, 12, 31), (2027, 1, 1));
        assert_eq!(hijri_text((1448, 6, 25), Lang::Ar), "25 جمادى الآخرة 1448 هـ");
        assert_eq!(clock_in(1145, Lang::Ar), "7:05 م");
        assert_eq!(short_in(3900, Lang::Ar), "1س 05د");
        assert_eq!(countdown_in(309, Lang::Ar), "5:09");
        assert_eq!(Lang::from_code(""), Lang::Ar);
        assert_eq!(Lang::from_code("en"), Lang::En);
        assert_eq!(tomorrow(2028, 2, 28), (2028, 2, 29));
    }

    #[test]
    fn saudi_city_list() {
        assert!(CITIES.len() > 110, "{} cities", CITIES.len());
        let mut names: Vec<String> = CITIES.iter().map(|c| c.name.to_lowercase()).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), CITIES.len(), "names are unique (they're the settings key)");
        for c in CITIES {
            assert!((16.0..32.5).contains(&c.lat) && (34.0..56.0).contains(&c.lon), "{} is inside Saudi Arabia", c.name);
            assert!(!c.ar.is_empty());
        }
        let menu = cities_in_menu_order();
        assert_eq!(menu.len(), CITIES.len());
        assert_eq!(menu[0].name, "Riyadh");
        // "أبها" sorts with ا, and the article doesn't count: أبو عريش before الباحة.
        let pos = |n: &str| menu.iter().position(|c| c.name == n).unwrap();
        assert!(pos("Abha") < pos("Al Bahah") && pos("Al Bahah") < pos("Tabuk"));
    }

    #[test]
    fn found_city_in_settings() {
        let s = city_setting("Cairo", "القاهرة", 30.06263, 31.24967, None);
        assert_eq!(s, "Cairo|القاهرة|30.0626|31.2497");
        let c = city_from_setting(&s, 2.0);
        assert_eq!((c.name.as_ref(), c.ar.as_ref(), c.tz), ("Cairo", "القاهرة", 2.0));
        assert!((c.lat - 30.0626).abs() < 1e-9);
        // A list city keeps Saudi time whatever the PC's offset.
        assert_eq!(city_from_setting("Jazan", 1.0).tz, 3.0);
        assert_eq!(city_from_setting("bad|data", 1.0).name, "Riyadh");
        assert_eq!(city_setting("A|B", "", 1.0, 2.0, None), "A B||1.0000|2.0000");
        // A Saudi place keeps Saudi time whatever the PC's offset.
        let s = city_setting("Al Ghat", "الغاط", 26.0289, 44.9468, Some(3.0));
        assert_eq!(s, "Al Ghat|الغاط|26.0289|44.9468|3");
        assert_eq!(city_from_setting(&s, -5.0).tz, 3.0);
    }

    #[test]
    fn online_search_reply() {
        let json = r#"{"results":[{"id":360630,"name":"القاهرة","latitude":30.06263,"longitude":31.24967,"country":"مصر","admin1":"محافظة القاهرة"},{"id":1,"name":"","latitude":0,"longitude":0}]}"#;
        let got = parse_found(json, "، ");
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].name, "القاهرة");
        assert_eq!(got[0].area, "محافظة القاهرة، مصر");
        assert!(parse_found(r#"{"generationtime_ms":0.1}"#, ", ").is_empty(), "no results key when nothing matches");
        assert_eq!(url_encode("New York"), "New%20York");
        assert_eq!(url_encode("جدة"), "%D8%AC%D8%AF%D8%A9");
    }

    #[test]
    fn every_saudi_place_offline() {
        let all: Vec<Place> = saudi_places().collect();
        assert!(all.len() > 4000, "{} places", all.len());
        assert!(all.iter().all(|p| (16.0..32.5).contains(&p.lat) && (34.0..56.0).contains(&p.lon)), "all inside Saudi Arabia");
        // Arabic, with or without the article and hamza; English, with or without "Al".
        assert_eq!(search_saudi("الغاط", 5)[0].en, "Al Ghat");
        assert_eq!(search_saudi("غاط", 5)[0].en, "Al Ghat");
        assert_eq!(search_saudi("al ghat", 5)[0].ar, "الغاط");
        assert_eq!(search_saudi("ابها", 5)[0].en, "Abha");
        assert_eq!(search_saudi("Hail", 5)[0].region_ar, "حائل", "the apostrophe in Ha'il doesn't matter");
        // The big place comes first among many with the same start.
        assert_eq!(search_saudi("جد", 3)[0].en, "Jeddah");
        assert!(search_saudi("x", 5).is_empty());
        assert_eq!(fold("الْمَدِينَة"), "المدينه");
    }
}
