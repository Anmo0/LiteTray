//! Prayer times: the city, the countdown and the prayer card.

use crate::*;

impl App {
    /// The Settings city menu (a found city first, when one is chosen, then the Saudi list) and
    /// which entry is the current city.
    pub(crate) fn city_menu(&self) -> (Vec<String>, usize) {
        let list = litetray_core::prayer::cities_in_menu_order();
        let mut labels: Vec<String> = list.iter().map(|c| format!("{} ({})", c.ar, c.name)).collect();
        let setting = &self.settings.prayer_city;
        if setting.contains('|') {
            let c = litetray_core::prayer::city_from_setting(setting, 0.0);
            labels.insert(0, if c.ar == c.name { c.name.to_string() } else { format!("{} ({})", c.ar, c.name) });
            return (labels, 0);
        }
        let current = litetray_core::prayer::city_by_name(setting);
        (labels, list.iter().position(|c| c.name == current.name).unwrap_or(0))
    }

    /// Search results as shown: the name in the card's language, then region and country.
    pub(crate) fn found_labels(&self) -> Vec<String> {
        let ar = litetray_core::prayer::Lang::from_code(&self.settings.prayer_lang) == litetray_core::prayer::Lang::Ar;
        self.found.iter().map(|f| format!("{} — {}", if ar { &f.ar } else { &f.en }, if ar { &f.area_ar } else { &f.area_en })).collect()
    }

    pub(crate) fn set_prayer_city(&mut self, setting: String) {
        self.settings.prayer_city = setting;
        save_settings(&self.settings);
        self.prayer_item = None;
        self.tick_prayer();
        self.update_settings_window();
    }

    /// Finds a city: every Saudi town and village from the built-in list at once, then cities
    /// elsewhere online (Open-Meteo's free geocoding, no account). Only the typed name is sent,
    /// and only when the user presses Search.
    pub(crate) fn search_city(&mut self, q: String) {
        let q = q.trim().to_string();
        if q.chars().count() < 2 {
            return;
        }
        self.found = litetray_core::prayer::search_saudi(&q, 8)
            .into_iter()
            .map(|p| {
                let join = |r: &str, sa: &str, sep: &str| if r.is_empty() { sa.to_string() } else { format!("{r}{sep}{sa}") };
                FoundCity {
                    en: p.en.to_string(),
                    ar: if p.ar.is_empty() { p.en.to_string() } else { p.ar.to_string() },
                    area_en: join(p.region_en, "Saudi Arabia", ", "),
                    area_ar: join(p.region_ar, "السعودية", "، "),
                    lat: p.lat,
                    lon: p.lon,
                    tz: Some(3.0),
                }
            })
            .collect();
        let saudi = self.found.len();
        self.city_search_status = if saudi > 0 { tr("Pick your city (still looking outside Saudi Arabia…)").into() } else { tr("Searching…").into() };
        self.update_settings_window();
        std::thread::spawn(move || {
            let ask = |lang: &str| -> Result<Vec<litetray_core::prayer::Found>, String> {
                let url = format!("https://geocoding-api.open-meteo.com/v1/search?name={}&count=8&language={lang}&format=json", litetray_core::prayer::url_encode(&q));
                let body = litetray::net::get(&url, "application/json", 8000)?;
                Ok(litetray_core::prayer::parse_found(&String::from_utf8_lossy(&body), if lang == "ar" { "، " } else { ", " }))
            };
            let result = ask("en").and_then(|en| ask("ar").map(|ar| (en, ar)));
            post(move |a| {
                match result {
                    Ok((en, ar)) => {
                        // Saudi places come from the built-in list (more of them, Saudi time).
                        let world: Vec<FoundCity> = en
                            .into_iter()
                            .filter(|e| e.country != "SA")
                            .map(|e| {
                                let a_ = ar.iter().find(|x| x.id == e.id);
                                FoundCity {
                                    ar: a_.map(|x| x.name.clone()).unwrap_or_else(|| e.name.clone()),
                                    area_ar: a_.map(|x| x.area.clone()).unwrap_or_else(|| e.area.clone()),
                                    en: e.name,
                                    area_en: e.area,
                                    lat: e.lat,
                                    lon: e.lon,
                                    tz: None,
                                }
                            })
                            .collect();
                        a.found.truncate(saudi);
                        a.found.extend(world);
                        a.city_search_status = if a.found.is_empty() { tr("No city found by that name.").into() } else { tr("Pick your city:").into() };
                    }
                    // Offline Saudi results still stand when the internet is out.
                    Err(e) => {
                        a.city_search_status = if saudi > 0 { tr("Pick your city (cities outside Saudi Arabia need an internet connection)").into() } else { fill("Search failed: {}", &[&e]) };
                    }
                }
                a.update_settings_window();
            });
        });
    }

    /// Runs every second: the taskbar readout (redrawn when its text changes) and, while open,
    /// the prayer card's countdowns.
    pub(crate) fn tick_prayer(&mut self) {
        use litetray_core::prayer as p;
        if !self.settings.prayer {
            if self.prayer_item.take().is_some() {
                self.refresh_battery_icons();
            }
            if self.prayer_card.is_open() {
                let _ = self.prayer_card.hide();
            }
            // Off: no ticks at all until it is turned on again (which ticks from Settings).
            self.prayer_timer.stop();
            self.update_live();
            return;
        }
        let city = p::city_from_setting(&self.settings.prayer_city, sys::utc_offset_hours());
        let unix_ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0);
        let (y, m, d, now) = p::local(unix_ms / 1000, city.tz);
        // The readout changes only at the turn of a minute (each second while the card is
        // open), so sleep until then instead of waking every second.
        let wait = p::next_tick_ms(unix_ms, self.prayer_card.is_open());
        self.prayer_timer.once(Duration::from_millis(wait), || with_app(|a| a.tick_prayer()));
        let lang = p::Lang::from_code(&self.settings.prayer_lang);
        let ar = lang == p::Lang::Ar;
        // Hijri dates only from Windows' Umm al-Qura calendar (owner, 2026-12-05).
        let day = p::Day::cached(&mut self.prayer_day, (y, m, d), &city, sys::umm_al_qura);
        let (hijri, today, fajr_tomorrow) = (day.hijri, day.today, day.fajr_tomorrow);
        if let Some(i) = self.prayer_caller.due((y, m, d), now, &today).filter(|_| self.settings.prayer_notice && !in_windows()) {
            paths::log(&format!("prayer {i} said at {now}"));
            // LiteTray's own notice: Windows would hold its one back in a full-screen app or
            // under Do not disturb, and the prayer would have passed.
            let n = Notice::new(glyph::MOSQUE, notice::GOLD, &p::call_text(i, lang)).detail(&p::clock_in(today[i], lang));
            self.show_notice(&n, osd::PRAYER_MS);
        }
        let n = p::next(now, &today, fajr_tomorrow, &self.settings.iqama);
        let name = lang.name(n.prayer);
        // Before the adhan: "العصر 1س 05د"; between adhan and iqama: "الإقامة 12د" in green.
        let iqama_word = if ar { "الإقامة" } else { "Iqama" };
        let (text, tint) = if now < n.adhan { (format!("{name} {}", p::short_in(n.adhan - now, lang)), 0xFFFFFF) } else { (format!("{iqama_word} {}", p::short_in(n.iqama - now, lang)), 0x6CCB5F) };
        let item = taskbar::Item { device: taskbar::MINARET, battery: None, text, tint, group: taskbar::GROUP_PRAYER, text_px: self.settings.counter_size as u8, arabic: ar };
        if self.prayer_item.as_ref() != Some(&item) {
            self.prayer_item = Some(item);
            self.refresh_battery_icons();
        }
        self.update_live();
        if self.prayer_card.is_open() {
            let c = &self.prayer_card;
            c.set_style(self.settings.prayer_style as i32);
            c.set_rtl(ar);
            c.set_face(if ar { sys::arabic_face() } else { "Segoe UI Variable Text" }.into());
            c.set_title_text(if ar { "مواقيت الصلاة" } else { "Prayer Times" }.into());
            // Once the adhan has gone, count the time since it (owner, 2026-12-05: not "Now").
            let passed = now >= n.adhan;
            c.set_progress(p::progress(now, &today, &n));
            c.set_adhan_label(match (ar, passed) {
                (true, false) => "الأذان بعد",
                (true, true) => "مضى على الأذان",
                (false, false) => "Adhan in",
                (false, true) => "Since the adhan",
            }
            .into());
            c.set_iqama_label(if ar { "الإقامة بعد" } else { "Iqama in" }.into());
            c.set_col_today(if ar { "اليوم" } else { "Today" }.into());
            c.set_col_adhan(if ar { "الأذان" } else { "Adhan" }.into());
            c.set_col_iqama(if ar { "الإقامة" } else { "Iqama" }.into());
            c.set_hijri(hijri.map(|h| p::hijri_text(h, lang)).unwrap_or_default().into());
            c.set_city(if ar { city.ar.as_ref() } else { city.name.as_ref() }.into());
            let tomorrow = n.prayer == 0 && n.adhan >= 86_400;
            c.set_next_name(if tomorrow { if ar { format!("{name} غدًا") } else { format!("{name} (tomorrow)") } } else { name.to_string() }.into());
            c.set_ring_name(name.into());
            let at = |secs: u32| p::clock_in(secs / 60, lang);
            c.set_ring_note(match (passed, tomorrow, ar) {
                (true, _, _) => c.get_adhan_label(),
                (_, true, true) => format!("غدًا {}", at(n.adhan)).into(),
                (_, true, false) => format!("Tomorrow {}", at(n.adhan)).into(),
                _ => format!("{} {}", c.get_col_adhan(), at(n.adhan)).into(),
            });
            let adhan_in = p::countdown_in(if passed { now - n.adhan } else { n.adhan - now }, lang);
            let iqama_in = p::countdown_in(n.iqama.saturating_sub(now), lang);
            c.set_widest(p::widest(&adhan_in, &iqama_in).into());
            c.set_adhan_in(adhan_in.into());
            c.set_adhan_at(at(n.adhan).into());
            c.set_iqama_in(iqama_in.into());
            c.set_iqama_at(at(n.iqama).into());
            let mut k = 0;
            let rows: Vec<PrayerRow> = (0..6)
                .map(|i| {
                    // Sunrise has no iqama: its column shows when the sunrise time ends instead.
                    let (iqama, sub) = if i == 1 {
                        let t = p::clock_in(today[1] + p::SUNRISE_ENDS, lang);
                        let sub = if ar { format!("حتى {t}") } else { format!("Until {t}") };
                        (t, sub)
                    } else {
                        let t = p::clock_in(today[i] + self.settings.iqama[k], lang);
                        k += 1;
                        let sub = if ar { format!("الإقامة {t}") } else { format!("Iqama {t}") };
                        (t, sub)
                    };
                    PrayerRow {
                        name: lang.name(i).into(),
                        adhan: p::clock_in(today[i], lang).into(),
                        iqama: iqama.into(),
                        next: i == n.prayer && n.adhan < 86_400,
                        // After Isha's iqama the whole day has gone (the next is tomorrow's Fajr).
                        past: tomorrow || i < n.prayer,
                        sub: sub.into(),
                    }
                })
                .collect();
            sync(c.get_rows(), rows, |m| c.set_rows(m));
        }
    }

    pub(crate) fn toggle_prayer(&mut self, strip: HWND, x: i32) {
        if self.hand_over(Open::Prayer(strip.0 as isize, x)) {
            return;
        }
        let mut r = RECT::default();
        if unsafe { GetWindowRect(strip, &mut r) }.is_ok() {
            self.prayer_anchor = Some(POINT { x: r.left + x, y: (r.top + r.bottom) / 2 });
        }
        if self.prayer_card.is_open() {
            let _ = self.prayer_card.hide();
            self.rest();
            return;
        }
        if self.prayer_hidden_at.elapsed() < Duration::from_millis(300) {
            return;
        }
        self.prayer_card.window().set_position(slint::PhysicalPosition::new(-32000, -32000));
        let _ = self.prayer_card.show();
        self.tick_prayer();
        if self.prayer_hwnd.is_none() {
            self.prayer_hwnd = popup_setup(self.prayer_card.window(), POPUP_PRAYER);
        }
        // The rows arrive with the first tick and the window grows after its next layout:
        // place it now and again once the size is final, so it never hangs off the screen.
        post(|a| a.place_prayer());
        after(Duration::from_millis(60), || with_app(|a| a.place_prayer()));
    }

    /// Above the prayer readout on the taskbar strip (whether on the left or right side of the
    /// taskbar), inside the monitor's work area.
    pub(crate) fn place_prayer(&mut self) {
        let size = self.prayer_card.window().size();
        let at = self.prayer_anchor.unwrap_or_else(|| {
            let r = self.resolve_tray_anchor(None);
            POINT { x: (r.left + r.right) / 2, y: (r.top + r.bottom) / 2 }
        });
        let mon = unsafe { MonitorFromPoint(at, MONITOR_DEFAULTTONEAREST) };
        let (screen, work, _) = monitor_info(mon);
        let four = |r: RECT| (r.left, r.top, r.right, r.bottom);
        let (x, y) = litetray_core::placement::beside_taskbar((size.width as i32, size.height as i32), (at.x, at.y), four(screen), four(work), taskbar_rect(mon), 12);
        self.prayer_card.window().set_position(slint::PhysicalPosition::new(x, y));
        if let Some(hwnd) = self.prayer_hwnd {
            unsafe {
                let _ = SetForegroundWindow(hwnd);
            }
        }
    }
}
