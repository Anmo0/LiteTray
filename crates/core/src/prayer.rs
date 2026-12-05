//! Prayer times by the Umm al-Qura method (the one Saudi Arabia uses): Fajr at the sun 18.5°
//! below the horizon, Asr when a shadow is its object's length plus the noon shadow, Maghrib
//! at sunset, and Isha 90 minutes after Maghrib (120 in Ramadan). The sun's position follows
//! the usual low-precision formulas (a minute or so of error), as in praytimes.org.

/// A city to compute prayer times for: latitude, longitude (east positive) and UTC offset.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct City {
    pub name: &'static str,
    /// The city's Arabic name.
    pub ar: &'static str,
    pub lat: f64,
    pub lon: f64,
    pub tz: f64,
}

const fn city(name: &'static str, ar: &'static str, lat: f64, lon: f64) -> City {
    City { name, ar, lat, lon, tz: 3.0 }
}

/// Saudi cities; the first is the default.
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
];

pub fn city_by_name(name: &str) -> City {
    CITIES.iter().copied().find(|c| c.name.eq_ignore_ascii_case(name.trim())).unwrap_or(CITIES[0])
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

fn is_arabic(c: char) -> bool {
    matches!(c, '\u{0600}'..='\u{06FF}' | '\u{0750}'..='\u{077F}' | '\u{FB50}'..='\u{FDFF}' | '\u{FE70}'..='\u{FEFF}')
}

/// Puts a right-to-left line that mixes Arabic words and numbers into visual order for a
/// renderer that lays the line out left to right (Slint shapes Arabic words but doesn't
/// reorder runs): words stay together, the runs are reversed.
/// "7:05 م" becomes "م 7:05", which shows with the number on the right.
pub fn visual_rtl(s: &str) -> String {
    let mut runs: Vec<(bool, Vec<&str>)> = Vec::new();
    for w in s.split_whitespace() {
        let ar = w.chars().any(is_arabic);
        match runs.last_mut() {
            Some((a, ws)) if *a && ar => ws.push(w),
            _ => runs.push((ar, vec![w])),
        }
    }
    runs.iter().rev().map(|(_, ws)| ws.join(" ")).collect::<Vec<_>>().join(" ")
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
pub fn times(y: i32, m: u32, d: u32, c: City, ramadan: bool) -> [f64; 6] {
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
pub fn day_minutes(y: i32, m: u32, d: u32, c: City, ramadan: bool) -> [u32; 6] {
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
    use super::*;

    fn hm(s: &str) -> u32 {
        let (h, m) = s.split_once(':').unwrap();
        h.parse::<u32>().unwrap() * 60 + m.parse::<u32>().unwrap()
    }

    #[test]
    fn riyadh_matches_umm_al_qura_within_two_minutes() {
        // Umm al-Qura calendar, Riyadh, 2026-12-05 (timesprayer.com, ihijri.com): Fajr 5:00,
        // Sunrise 6:23, Dhuhr 11:43, Asr 2:44 PM, Maghrib 5:04 PM, Isha 6:34 PM.
        let got = day_minutes(2026, 12, 5, city_by_name("Riyadh"), false);
        let want = ["05:00", "06:23", "11:43", "14:44", "17:04", "18:34"].map(hm);
        for i in 0..6 {
            assert!(got[i].abs_diff(want[i]) <= 2, "{}: got {} want {}", NAMES[i], clock(got[i]), clock(want[i]));
        }
    }

    #[test]
    fn jazan_matches_umm_al_qura_within_a_minute() {
        // saudiprayertimes.com, Jazan, 2026-12-05: Fajr 5:06, Dhuhr 12:00, Asr 3:13 PM,
        // Maghrib 5:35 PM, Isha 7:05 PM.
        let got = day_minutes(2026, 12, 5, city_by_name("Jazan"), false);
        for (i, want) in [(0, "05:06"), (2, "12:00"), (3, "15:13"), (4, "17:35"), (5, "19:05")] {
            assert!(got[i].abs_diff(hm(want)) <= 1, "{}: got {}", NAMES[i], clock(got[i]));
        }
    }

    #[test]
    fn isha_is_two_hours_after_maghrib_in_ramadan() {
        // 2027-02-20 falls in Ramadan 1448 (the app learns that from Windows).
        let t = day_minutes(2027, 2, 20, city_by_name("Jazan"), true);
        assert_eq!(t[5] - t[4], 120);
        let t = day_minutes(2026, 12, 5, city_by_name("Jazan"), false);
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
        assert_eq!(visual_rtl("7:05 م"), "م 7:05");
        assert_eq!(visual_rtl("25 جمادى الآخرة 1448 هـ"), "هـ 1448 جمادى الآخرة 25");
        assert_eq!(visual_rtl("مواقيت الصلاة"), "مواقيت الصلاة");
        assert_eq!(Lang::from_code(""), Lang::Ar);
        assert_eq!(Lang::from_code("en"), Lang::En);
        assert_eq!(tomorrow(2028, 2, 28), (2028, 2, 29));
    }
}
