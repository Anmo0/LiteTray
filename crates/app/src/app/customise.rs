//! Settings > Customise: what shows in the menu, on the taskbar and in Settings, in which order,
//! and which messages come, where and for how long. What it can arrange and how it is kept is
//! `litetray_core::custom`; here it is put on the page and followed.

use crate::*;
use litetray_core::custom::{self, Kind as About, APOLLO, APPS, AWAKE, KINDS, OUTPUTS, SETUPS, STRIP_POMODORO, STRIP_PRAYER, SWITCHES};
use litetray_core::settings::{BRIGHT_STEPS, MAX_IQAMA_MIN};

/// The parts of the page, each with its own way back to how it came.
const MENU: usize = 0;
const TASKBAR: usize = 1;
const MESSAGES: usize = 2;
const WINDOW: usize = 3;
const TABS: usize = 4;

/// The lists on it, as `Custom.show` and `Custom.move` number them.
const LIST_MENU: i32 = 0;
const LIST_TRAY: i32 = 1;
const LIST_TASKBAR: i32 = 2;
const LIST_PAGES: i32 = 3;

/// The settings from before each part went back to the original, to undo that.
pub(crate) type Before = [Option<Box<Settings>>; TABS];

/// Gives `to` all that part `tab` of the page sets, as it is in `from`.
fn take(tab: usize, from: &Settings, to: &mut Settings) {
    let (f, t) = (&from.custom, &mut to.custom);
    match tab {
        MENU => (t.menu, t.menu_parts, t.tray) = (f.menu, f.menu_parts, f.tray),
        TASKBAR => {
            (t.strip, t.main_taskbar) = (f.strip, f.main_taskbar);
            to.counter_size = from.counter_size;
        }
        MESSAGES => {
            t.messages = f.messages;
            (to.prayer_notice, to.notice_style, to.notice_all) = (from.prayer_notice, from.notice_style, from.notice_all);
        }
        WINDOW => {
            t.pages = f.pages;
            (to.glass, to.glass_colour, to.settings_style) = (from.glass, from.glass_colour, from.settings_style);
        }
        _ => {}
    }
}

/// Part `tab` is as it came.
fn is_original(tab: usize, s: &Settings) -> bool {
    let mut other = s.clone();
    take(tab, &Settings::default(), &mut other);
    other == *s
}

fn part(id: usize, icon: char, title: &str, description: &str, shown: bool) -> Part {
    Part { id: id as i32, icon: icon.to_string().into(), title: title.into(), description: description.into(), shown }
}

/// "2.5 s", in the language of the window.
fn stays(ms: u32) -> String {
    fill("{} s", &[&custom::seconds(ms)])
}

/// A message as this kind looks, to see where and for how long it shows.
fn sample(k: About) -> Notice {
    match k {
        About::Sound => Notice::new(glyph::SPEAKER, notice::BLUE, tr("Headphones")).detail(tr("Sound setup")),
        About::Mute => Notice::new(glyph::MIC_OFF, notice::RED, tr("Microphone muted")),
        About::Brightness => Notice::new(glyph::BRIGHTNESS, notice::AMBER, &fill("Brightness {}", &[&"60%"])).value("60%", Some(60)),
        About::Prayer => {
            use litetray_core::prayer as p;
            let lang = if lang::arabic() { p::Lang::Ar } else { p::Lang::En };
            Notice::new(glyph::MOSQUE, notice::GOLD, &p::call_text(3, lang)).detail(&p::clock_in(15 * 60 + 21, lang))
        }
        About::Pomodoro => Notice::new(glyph::DONE, notice::GREEN, tr("Round finished")),
        About::Battery => Notice::new(device_glyph(batteries::Kind::Mouse), notice::RED, &fill("Charge your {}", &[&batteries::Kind::Mouse.noun()])).value("8%", Some(8)),
        About::Update => Notice::new(glyph::UPDATE, notice::BLUE, &fill("LiteTray {} is ready", &[&env!("LT_VERSION")])).detail(tr("Right-click the tray icon to update")),
        About::Apps => Notice::new(glyph::INFO, notice::BLUE, tr("Apollo is on")),
        About::Problem => Notice::new(glyph::WARNING, notice::AMBER, tr("No DDC/CI monitors")),
    }
}

/// Ctrl+Alt+Up and Ctrl+Alt+Down as one row of keys: Ctrl, Alt, ↑ ↓.
fn both_keys(up: &str, down: &str) -> Vec<String> {
    let split = |s: &str| s.split('+').map(|k| k.trim().to_string()).collect::<Vec<_>>();
    let (up, down) = (split(up), split(down));
    let same = up.iter().zip(&down).take_while(|(a, b)| a == b).count().min(up.len() - 1).min(down.len() - 1);
    let rest = |k: &[String]| k[same..].join("+").replace("Up", "↑").replace("Down", "↓");
    let mut keys = up[..same].to_vec();
    keys.push(format!("{} {}", rest(&up), rest(&down)));
    keys
}

impl App {
    // ---- What shows now ----

    /// The devices to show: those here that aren't hidden everywhere.
    pub(crate) fn shown_batteries(&self) -> Vec<&batteries::Status> {
        self.present_batteries().into_iter().filter(|b| !self.settings.battery_hidden.contains(&b.key)).collect()
    }

    /// A piece of the menu is to show, whether or not there is anything in it.
    pub(crate) fn in_menu(&self, piece: usize) -> bool {
        self.settings.custom.menu_parts.is_shown(piece)
    }

    /// Keep awake shows itself while it is on, hidden or not, and stays until the menu or Settings
    /// is opened anew: nobody's PC stays awake without a word about it.
    pub(crate) fn awake_shown(&self) -> bool {
        if self.keep_awake {
            self.awake_seen.set(true);
        }
        (self.settings.custom.menu.is_shown(SWITCHES) && self.in_menu(AWAKE)) || self.awake_seen.get()
    }

    pub(crate) fn apollo_shown(&self) -> bool {
        self.settings.apollo && self.settings.custom.menu.is_shown(SWITCHES) && self.in_menu(APOLLO)
    }

    /// The menu's panes from the top down.
    pub(crate) fn menu_order(&self) -> Vec<i32> {
        let menu = &self.settings.custom.menu;
        let switches = self.awake_shown() || self.apollo_shown();
        menu.all().filter(|p| if *p == SWITCHES { switches } else { menu.is_shown(*p) }).map(|p| p as i32).collect()
    }

    /// A readout is on the taskbar when its tool is on and it isn't hidden there.
    pub(crate) fn on_strip(&self, group: usize) -> bool {
        self.settings.custom.strip.is_shown(group)
    }

    /// The page Settings opens on when there is nothing better: the first of its sidebar.
    pub(crate) fn first_page(&self) -> i32 {
        self.settings.custom.pages.shown().next().map_or(8, |p| p as i32 + 1)
    }

    /// Nothing on Customise was changed.
    pub(crate) fn as_it_came(&self) -> bool {
        (0..TABS).all(|t| is_original(t, &self.settings))
    }

    // ---- Messages ----

    /// Whether messages of this kind show at all. The prayer's switch is older than the others.
    pub(crate) fn tells(&self, k: About) -> bool {
        if k == About::Prayer { self.settings.prayer_notice } else { self.settings.custom.messages.is_on(k) }
    }

    /// Shows a message of this kind for its time, unless they are off.
    pub(crate) fn say(&self, k: About, n: &Notice) {
        if self.tells(k) {
            self.show_notice(n, self.settings.custom.messages.ms(k));
        }
    }

    /// Shows one of this kind to look at, also when they are off.
    fn show_sample(&self, k: About) {
        // The Pomodoro's waits for an answer; here there is nothing to answer.
        self.show_notice(&sample(k), self.settings.custom.messages.ms(k).min(8000));
    }

    // ---- The page ----

    pub(crate) fn fill_customise(&self) {
        let Some(w) = &self.settings_win else { return };
        let (p, c, s) = (w.global::<Prefs>(), w.global::<Custom>(), &self.settings);
        let cu = &s.custom;
        let back: Vec<i32> = (0..TABS).map(|t| if !is_original(t, s) { 1 } else if self.before[t].is_some() { 2 } else { 0 }).collect();
        sync(c.get_back(), back, |m| c.set_back(m));

        // The menu.
        let awake = cu.menu_parts.is_shown(AWAKE);
        let menu = cu
            .menu
            .all()
            .map(|i| {
                let shown = cu.menu.is_shown(i);
                match i {
                    custom::SOUND => part(i, '\u{E767}', tr("Sound"), "", shown),
                    custom::DISPLAY => part(i, '\u{E706}', tr("Display"), "", shown),
                    custom::BATTERIES => part(i, '\u{E83F}', tr("Batteries"), "", shown),
                    _ => {
                        let on = shown && (awake || (s.apollo && cu.menu_parts.is_shown(APOLLO)));
                        let why = if shown && awake { "" } else { tr("Shows itself while it's on, so the PC never stays awake unseen.") };
                        part(i, '\u{EC32}', if s.apollo { tr("Keep awake and Apollo") } else { tr("Keep awake") }, why, on)
                    }
                }
            })
            .collect();
        sync(c.get_menu(), menu, |m| c.set_menu(m));
        let mut chips = vec![(custom::SOUND, SETUPS, tr("Setups"))];
        if s.sonar {
            chips.push((custom::SOUND, OUTPUTS, tr("Sonar outputs")));
        }
        chips.push((custom::SOUND, APPS, tr("Apps")));
        if s.apollo {
            chips.extend([(SWITCHES, AWAKE, tr("Keep awake")), (SWITCHES, APOLLO, "Apollo")]);
        }
        let chips = chips.into_iter().map(|(p, i, t)| PartChip { part: p as i32, id: i as i32, text: t.into(), shown: cu.menu_parts.is_shown(i) }).collect();
        sync(c.get_chips(), chips, |m| c.set_chips(m));
        let has = vec![self.in_menu(SETUPS) && !s.setups.is_empty(), s.sonar && self.in_menu(OUTPUTS), self.in_menu(APPS), self.awake_shown(), self.apollo_shown()];
        sync(c.get_menu_has(), has, |m| c.set_menu_has(m));
        let order = self.menu_order().into_iter().filter(|p| *p != custom::BATTERIES as i32 || !self.shown_batteries().is_empty()).collect();
        sync(c.get_menu_order(), order, |m| c.set_menu_order(m));
        c.set_awake_shown(self.awake_shown());

        // The right-click menu. What belongs to a tool that is off comes with it.
        let tray = cu
            .tray
            .all()
            .map(|i| {
                let shown = cu.tray.is_shown(i);
                match i {
                    custom::TRAY_STARTUP => part(i, '\u{E7E8}', tr("Start with Windows"), "", shown),
                    custom::TRAY_SOUND => part(i, '\u{E74F}', tr("Mute sound"), if s.sound_mute { "" } else { tr("Comes with its hotkey, in Sound.") }, shown),
                    custom::TRAY_MIC => part(i, '\u{EC54}', tr("Mute microphone"), if s.mic_mute { "" } else { tr("Comes with its hotkey, in Sound.") }, shown),
                    _ => part(i, '\u{E916}', tr("Pomodoro"), if s.pomodoro { "" } else { tr("Comes when the Pomodoro is on.") }, shown),
                }
            })
            .collect();
        sync(c.get_tray(), tray, |m| c.set_tray(m));

        // The taskbar.
        let off = tr("Off. Showing it here turns it on.");
        let strip = cu
            .strip
            .all()
            .map(|i| {
                let shown = cu.strip.is_shown(i);
                match i {
                    STRIP_PRAYER => part(i, '\u{E787}', tr("Prayer times"), if !s.prayer { off } else if !shown && s.prayer_notice { tr("Hidden. The message at prayer time still comes.") } else { "" }, shown && s.prayer),
                    STRIP_POMODORO => part(i, '\u{E916}', tr("Pomodoro"), if !s.pomodoro { off } else if !shown { tr("Hidden. It goes on counting, and is still in the right-click menu.") } else { "" }, shown && s.pomodoro),
                    _ => part(i, '\u{E83F}', tr("Batteries"), if shown { tr("Pick which devices on the Batteries page.") } else { tr("Hidden. You are still told when one is low.") }, shown),
                }
            })
            .collect();
        sync(c.get_taskbar(), strip, |m| c.set_taskbar(m));
        c.set_main_taskbar(cu.main_taskbar);
        p.set_prayer_hidden(!self.on_strip(STRIP_PRAYER));
        p.set_pomodoro_hidden(!self.on_strip(STRIP_POMODORO));

        // Messages. Windows shows those of batteries and updates, unless they are to be LiteTray's.
        let m = &cu.messages;
        let own = |k: About| s.notice_all || !matches!(k, About::Battery | About::Update);
        let about = |k: About| match k {
            About::Sound => ('\u{E767}', tr("Sound goes elsewhere"), if s.sonar { tr("A setup, Sonar's output or the headset.") } else { tr("A setup or the headset.") }),
            About::Mute => ('\u{E74F}', tr("Muted and back"), tr("Sound and microphone.")),
            About::Brightness => ('\u{E706}', tr("Brightness"), ""),
            About::Prayer => ('\u{E787}', tr("Prayer times"), tr("When its time comes.")),
            About::Pomodoro => ('\u{E916}', tr("Pomodoro"), tr("Waits for you: its time counts once you're at the PC.")),
            About::Battery => ('\u{E83F}', tr("Low battery"), ""),
            About::Update => ('\u{E895}', tr("Updates"), ""),
            About::Apps => ('\u{E71B}', tr("Other apps"), "OBS, Apollo, TranslucentTB, Wallpaper Engine."),
            About::Problem => ('\u{E7BA}', tr("Problems"), tr("When something doesn't work, and why.")),
        };
        let kinds = KINDS
            .iter()
            .enumerate()
            .map(|(i, k)| {
                let (icon, title, description) = about(*k);
                let time = if own(*k) { stays(m.ms(*k)) } else { String::new() };
                MessageKind { id: i as i32, icon: icon.to_string().into(), title: title.into(), description: description.into(), shown: self.tells(*k), time: time.into(), shortest: m.is_shortest(*k), longest: m.is_longest(*k) }
            })
            .collect();
        sync(c.get_kinds(), kinds, |x| c.set_kinds(x));
        let times = || KINDS.iter().filter(|k| own(**k) && self.tells(**k)).map(|k| m.ms(*k));
        c.set_times(
            match (times().min(), times().max()) {
                (Some(a), Some(b)) if a == b => stays(a),
                (Some(a), Some(b)) => fill("{0} to {1} s", &[&custom::seconds(a), &custom::seconds(b)]),
                _ => String::new(),
            }
            .into(),
        );
        c.set_place(m.place as i32);
        p.set_prayer_stays(custom::seconds(m.ms(About::Prayer)).into());

        // This window.
        let pages = cu
            .pages
            .all()
            .map(|i| {
                let (icon, title) = [
                    ('\u{E767}', tr("Sound")),
                    ('\u{E706}', tr("Display")),
                    ('\u{E83F}', tr("Batteries")),
                    ('\u{E787}', tr("Prayer times")),
                    ('\u{E916}', tr("Pomodoro")),
                    ('\u{E765}', tr("Keyboard")),
                    ('\u{E71B}', tr("Integrations")),
                ][i];
                part(i, icon, title, "", cu.pages.is_shown(i))
            })
            .collect();
        sync(c.get_pages(), pages, |m| c.set_pages(m));
        sync(c.get_sidebar(), custom::sidebar(&cu.pages), |m| c.set_sidebar(m));
        sync(c.get_page_shown(), (0..9).map(|n| n == 0 || n == 8 || cu.pages.is_shown(n - 1)).collect(), |m| c.set_page_shown(m));
        if self.boards_for.replace(Some(cu.pages)) != Some(cu.pages) {
            let boards = (0..custom::BOARDS).map(|which| {
                let plan = custom::board(which, &cu.pages);
                let of = |none: i32, f: fn(&custom::Tile) -> usize| ModelRc::new(VecModel::from(plan.tiles.iter().map(|t| t.as_ref().map_or(none, |t| f(t) as i32)).collect::<Vec<_>>()));
                BoardPlan { cols: plan.cols as i32, col: of(-1, |t| t.col), row: of(0, |t| t.row), span: of(0, |t| t.span), share: ModelRc::new(VecModel::from(plan.share.clone())) }
            });
            c.set_boards(ModelRc::new(VecModel::from(boards.collect::<Vec<_>>())));
        }

        // What moved here from being fixed: the brightness keys, and the time to each iqama.
        p.set_bright_keys(s.bright_keys);
        p.set_bright_up(s.bright_up.as_str().into());
        p.set_bright_down(s.bright_down.as_str().into());
        p.set_bright_status(self.bright_status.as_str().into());
        sync(p.get_bright_shown(), both_keys(&s.bright_up, &s.bright_down).into_iter().map(SharedString::from).collect(), |m| p.set_bright_shown(m));
        sync(p.get_bright_steps(), BRIGHT_STEPS.iter().map(|n| SharedString::from(format!("{n}%"))).collect(), |m| p.set_bright_steps(m));
        p.set_bright_step(BRIGHT_STEPS.iter().position(|n| *n == s.bright_step).unwrap_or(1) as i32);
        let speech = if lang::arabic() { litetray_core::prayer::Lang::Ar } else { litetray_core::prayer::Lang::En };
        sync(p.get_iqama_names(), [0, 2, 3, 4, 5].iter().map(|i| SharedString::from(speech.name(*i))).collect(), |m| p.set_iqama_names(m));
        sync(p.get_iqama(), s.iqama.iter().map(|v| *v as i32).collect(), |m| p.set_iqama(m));
    }

    /// Something was arranged: saved, and seen everywhere at once.
    fn arranged(&mut self) {
        save_settings(&self.settings);
        self.fill_customise();
        self.update_flyout();
    }

    /// The part's button: back to how it came, or that undone.
    fn back(&mut self, tab: usize) {
        if tab >= TABS {
            return;
        }
        let from = if is_original(tab, &self.settings) {
            let Some(b) = self.before[tab].take() else { return };
            *b
        } else {
            self.before[tab] = Some(Box::new(self.settings.clone()));
            Settings::default()
        };
        let old = self.settings.clone();
        take(tab, &from, &mut self.settings);
        if self.settings.counter_size != old.counter_size {
            (self.prayer_item, self.pomodoro_item) = (None, None);
            self.tick_prayer();
            self.tick_pomodoro();
        }
        if (self.settings.glass, self.settings.glass_colour) != (old.glass, old.glass_colour) {
            self.dress_glass();
        }
        self.arranged();
        if self.settings.settings_style != old.settings_style {
            self.dress_settings();
        }
        self.update_settings_window();
    }
}

pub(crate) fn wire_customise(win: &SettingsWindow) {
    let c = win.global::<Custom>();
    c.on_back_pressed(|tab| with_app(move |a| a.back(tab.max(0) as usize)));
    c.on_show(|list, id, on| with_app(move |a| {
        let (id, s) = (id.max(0) as usize, &mut a.settings);
        match list {
            LIST_MENU => {
                s.custom.menu.show(id, on);
                // The switches: with both of them hidden on their own, showing the pane brings back
                // the one everybody has.
                let parts = &mut s.custom.menu_parts;
                if id == SWITCHES && on && !(s.apollo && parts.is_shown(APOLLO)) {
                    parts.show(AWAKE, true);
                }
            }
            LIST_TRAY => s.custom.tray.show(id, on),
            LIST_TASKBAR => {
                s.custom.strip.show(id, on);
                // Shown is shown: a tool that is off is turned on with it.
                match id {
                    STRIP_PRAYER if on => s.prayer = true,
                    STRIP_POMODORO if on => s.pomodoro = true,
                    _ => {}
                }
                a.tick_prayer();
                a.tick_pomodoro();
                if let Some(w) = &a.settings_win {
                    let p = w.global::<Prefs>();
                    p.set_prayer(a.settings.prayer);
                    p.set_pomodoro(a.settings.pomodoro);
                }
            }
            LIST_PAGES => s.custom.pages.show(id, on),
            _ => return,
        }
        a.arranged();
    }));
    c.on_move(|list, id, by| with_app(move |a| {
        let (id, c) = (id.max(0) as usize, &mut a.settings.custom);
        match list {
            LIST_MENU => c.menu.step(id, by),
            LIST_TASKBAR => c.strip.step(id, by),
            LIST_PAGES => c.pages.step(id, by),
            _ => return,
        }
        a.arranged();
    }));
    c.on_chip_toggled(|id, on| with_app(move |a| {
        a.settings.custom.menu_parts.show(id.max(0) as usize, on);
        a.arranged();
    }));
    c.on_main_taskbar_toggled(|on| with_app(move |a| {
        a.settings.custom.main_taskbar = on;
        a.arranged();
    }));
    c.on_kind_toggled(|id, on| with_app(move |a| {
        let Some(k) = KINDS.get(id.max(0) as usize) else { return };
        if *k == About::Prayer {
            a.settings.prayer_notice = on;
            if let Some(w) = &a.settings_win {
                w.global::<Prefs>().set_prayer_notice(on);
            }
        } else {
            a.settings.custom.messages.turn(*k, on);
        }
        a.arranged();
    }));
    c.on_kind_stays(|id, steps| with_app(move |a| {
        let m = &mut a.settings.custom.messages;
        for (i, k) in KINDS.iter().enumerate() {
            if id < 0 || id as usize == i {
                m.stay(*k, steps);
            }
        }
        a.arranged();
    }));
    c.on_kind_tried(|id| with_app(move |a| {
        if let Some(k) = KINDS.get(id.max(0) as usize) {
            a.show_sample(*k);
        }
    }));
    c.on_place_picked(|i| with_app(move |a| {
        a.settings.custom.messages.place = (i.max(0) as usize).min(custom::PLACES.len() - 1) as u8;
        a.arranged();
        a.show_sample(About::Brightness);
    }));
    let w = win.global::<Prefs>();
    w.on_bright_keys_toggled(|on| with_app(move |a| {
        a.settings.bright_keys = on;
        a.register_hotkeys();
        a.arranged();
    }));
    w.on_apply_bright_keys(|up, down| with_app(move |a| {
        let (up, down) = (up.trim(), down.trim());
        if !up.is_empty() && !down.is_empty() {
            (a.settings.bright_up, a.settings.bright_down) = (up.to_string(), down.to_string());
        }
        a.register_hotkeys();
        a.arranged();
    }));
    w.on_bright_step_changed(|i| with_app(move |a| {
        a.settings.bright_step = BRIGHT_STEPS[(i.max(0) as usize).min(BRIGHT_STEPS.len() - 1)];
        a.arranged();
    }));
    w.on_iqama_changed(|i, minutes| with_app(move |a| {
        if let Some(v) = a.settings.iqama.get_mut(i.max(0) as usize) {
            *v = minutes.clamp(1, MAX_IQAMA_MIN as i32) as u32;
        }
        save_settings(&a.settings);
        a.tick_prayer();
    }));
}
