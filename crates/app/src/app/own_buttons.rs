//! The user's own buttons: what the menu shows of them, and adding, naming and arranging them in
//! Settings > Customise > Menu. The list itself is `litetray_core::buttons`; Windows' side of it
//! (opening, dialogs, icons) is `litetray::opener`.

use crate::*;
use litetray::opener;
use litetray_core::buttons::{self, Button, Kind, MOST};
use litetray_core::custom::BUTTONS;

/// Their list on the page, as `Custom.show` and `Custom.move` number it.
pub(crate) const LIST_BUTTONS: i32 = 4;

/// What is going on while one is being added.
#[derive(Default)]
pub(crate) struct Adding {
    /// The Start menu's programs, once they were looked up, and what was typed to find one.
    programs: Option<Vec<(String, String)>>,
    looking: bool,
    query: String,
    /// The one taken off last, and where it stood.
    removed: Option<(usize, Button)>,
    /// Websites whose icon was asked for since the window opened.
    asked: std::collections::HashSet<i32>,
}

fn symbol(kind: Kind) -> &'static str {
    match kind {
        Kind::Program => "\u{ECAA}",
        Kind::Folder => "\u{E8B7}",
        Kind::Site => "\u{E774}",
    }
}

/// What its icon is known by in `IconCache`.
fn icon_key(b: &Button) -> String {
    if b.kind == Kind::Site { format!("{FILE_ICON}{}", opener::icon_file(b).display()) } else { b.target.clone() }
}

impl App {
    /// The buttons that show in the menu.
    pub(crate) fn has_buttons(&self) -> bool {
        self.settings.buttons.iter().any(|b| !b.hidden)
    }

    fn icon_of(&self, b: &Button, size: f32, scale: f32) -> (slint::Image, bool) {
        match self.icons.of_path(&icon_key(b), size, scale) {
            Icon::Here(i) => (i, true),
            Icon::Coming | Icon::None => (Default::default(), false),
        }
    }

    /// Nothing is there under its target any more.
    fn is_gone(&self, b: &Button, size: f32, scale: f32) -> bool {
        b.kind != Kind::Site && matches!(self.icons.of_path(&icon_key(b), size, scale), Icon::None)
    }

    pub(crate) fn fill_menu_buttons(&self) {
        let Some(f) = self.flyout.made() else { return };
        let shown: Vec<&Button> = self.settings.buttons.iter().filter(|b| !b.hidden && self.settings.custom.menu.is_shown(BUTTONS)).collect();
        // As in menu.slint: one or two stand beside their names, more above them.
        let size = if shown.len() > 2 { 28.0 } else { 20.0 };
        let scale = self.menu_scale();
        let rows = shown
            .into_iter()
            .map(|b| {
                let (icon, has_icon) = self.icon_of(b, size, scale);
                OwnButton { id: b.id(), name: b.name.as_str().into(), icon, has_icon, symbol: symbol(b.kind).into(), gone: self.is_gone(b, size, scale) }
            })
            .collect();
        sync(f.get_own(), rows, |m| f.set_own(m));
    }

    /// Their icons before the menu opens.
    pub(crate) fn prewarm_buttons(&self, scale: f32) {
        let shown: Vec<&Button> = self.settings.buttons.iter().filter(|b| !b.hidden).collect();
        let size = if shown.len() > 2 { 28.0 } else { 20.0 };
        for b in shown {
            let _ = self.icons.of_path(&icon_key(b), size, scale);
        }
    }

    /// One in the menu was pressed.
    pub(crate) fn open_button(&mut self, id: i32) {
        let Some(b) = self.settings.buttons.iter().find(|b| b.id() == id).cloned() else { return };
        self.hide_menu();
        opener::thread(move || {
            if let Err(e) = opener::open(&b) {
                post(move |a| a.warn(&e));
            }
        });
    }

    pub(crate) fn fill_buttons(&self) {
        let Some(w) = &self.settings_win else { return };
        let (c, scale) = (w.global::<Custom>(), w.window().scale_factor());
        let all = &self.settings.buttons;
        let rows = all
            .iter()
            .map(|b| {
                let (icon, has_icon) = self.icon_of(b, 24.0, scale);
                let gone = self.is_gone(b, 24.0, scale);
                let target = b.target.strip_prefix(buttons::START_MENU).map_or(b.target.as_str(), |_| tr("Program"));
                let target = if gone { tr("Not there any more. Remove it, or put it back where it was.") } else { target };
                OwnPart { id: b.id(), name: b.name.as_str().into(), target: target.into(), icon, has_icon, symbol: symbol(b.kind).into(), shown: !b.hidden, gone }
            })
            .collect();
        sync(c.get_own(), rows, |m| c.set_own(m));
        c.set_own_shown(all.iter().filter(|b| !b.hidden).count() as i32);
        c.set_own_full(all.len() >= MOST);
        c.set_own_removed(self.adding.removed.as_ref().map_or("", |r| r.1.name.as_str()).into());
    }

    /// The programs to pick from that fit what was typed.
    pub(crate) fn fill_programs(&self) {
        let Some(w) = &self.settings_win else { return };
        let (c, scale) = (w.global::<Custom>(), w.window().scale_factor());
        let a = &self.adding;
        if c.get_adding() != 1 {
            return;
        }
        let words: Vec<String> = a.query.to_lowercase().split_whitespace().map(String::from).collect();
        let all = a.programs.as_deref().unwrap_or_default();
        let rows: Vec<ProgramRow> = all
            .iter()
            .enumerate()
            .filter(|(_, p)| {
                let name = p.0.to_lowercase();
                words.iter().all(|w| name.contains(w.as_str()))
            })
            .enumerate()
            .map(|(at, (i, p))| {
                // Far down the list, past what is kept, they go without.
                let icon = if at < ICONS_KEPT / 2 { self.icons.of_path(&p.1, 20.0, scale) } else { Icon::None };
                let has_icon = matches!(icon, Icon::Here(_));
                ProgramRow { n: i as i32, name: p.0.as_str().into(), icon: if let Icon::Here(i) = icon { i } else { Default::default() }, has_icon }
            })
            .collect();
        c.set_programs_note(
            if a.programs.is_none() {
                tr("Looking for the programs on this PC…")
            } else if rows.is_empty() {
                tr("Nothing by that name. Browse for its file instead.")
            } else {
                ""
            }
            .into(),
        );
        sync(c.get_programs(), rows, |m| c.set_programs(m));
    }

    /// The panel for a new one: 0 closed, 1 a program, 2 a website.
    fn show_adding(&mut self, what: i32) {
        self.adding.removed = None;
        self.adding.query.clear();
        let Some(w) = &self.settings_win else { return };
        let c = w.global::<Custom>();
        c.set_adding(what);
        c.set_own_note("".into());
        if what == 1 && self.adding.programs.is_none() && !self.adding.looking {
            self.adding.looking = true;
            opener::thread(|| {
                let all = opener::programs();
                post(move |a| {
                    a.adding.looking = false;
                    a.adding.programs = Some(all);
                    a.fill_programs();
                });
            });
        }
        self.fill_programs();
        self.fill_buttons();
    }

    fn add_button(&mut self, kind: Kind, name: String, target: String) {
        let b = Button { kind, name: buttons::clean_name(&name), target, hidden: false };
        let id = b.id();
        let note = if buttons::add(&mut self.settings.buttons, b) {
            self.adding.asked.remove(&id);
            save_settings(&self.settings);
            self.show_adding(0);
            self.arranged();
            ""
        } else if self.settings.buttons.len() >= MOST {
            tr("The menu has room for 12.")
        } else if self.settings.buttons.iter().any(|b| b.id() == id) {
            tr("There is a button for that already.")
        } else {
            tr("That can't be opened with a button.")
        };
        if let Some(w) = &self.settings_win {
            w.global::<Custom>().set_own_note(note.into());
        }
    }

    /// Windows' dialog for a file or a folder, off this thread: it runs as long as it is open.
    fn browse(&mut self, folder: bool) {
        let Some(owner) = self.glass.as_ref().map(|g| g.hwnd()) else { return };
        self.show_adding(if folder { 0 } else { 1 });
        opener::thread(move || {
            let Some(path) = opener::ask(owner, folder).map(|p| p.display().to_string()) else { return };
            // "Notepad", not "notepad".
            let own = if path.to_lowercase().ends_with(".exe") && !folder { litetray::appicon::exe_description(&path) } else { None };
            let name = own.filter(|n| !n.trim().is_empty()).unwrap_or_else(|| buttons::path_name(&path, folder));
            post(move |a| a.add_button(if folder { Kind::Folder } else { Kind::Program }, name, path));
        });
    }

    /// Websites without an icon yet are asked for it, once while the window is open.
    pub(crate) fn fetch_icons(&mut self) {
        for b in self.settings.buttons.iter().filter(|b| b.kind == Kind::Site) {
            if opener::icon_file(b).exists() || !self.adding.asked.insert(b.id()) {
                continue;
            }
            let b = b.clone();
            opener::thread(move || {
                if opener::fetch_icon(&b) {
                    post(move |a| {
                        a.icons.forget(&icon_key(&b));
                        a.fill_buttons();
                        a.fill_menu_buttons();
                    });
                }
            });
        }
    }

    fn remove_button(&mut self, id: i32) {
        let all = &mut self.settings.buttons;
        let Some(at) = all.iter().position(|b| b.id() == id) else { return };
        self.adding.removed = Some((at, all.remove(at)));
        self.arranged();
    }
}

pub(crate) fn wire_buttons(win: &SettingsWindow) {
    let c = win.global::<Custom>();
    // 1 a program, 2 a website, 3 a folder; 0 closes the panel.
    c.on_own_add(|what| with_app(move |a| if what == 3 { a.browse(true) } else { a.show_adding(what) }));
    c.on_own_browse(|| with_app(|a| a.browse(false)));
    c.on_own_query(|t| with_app(move |a| {
        a.adding.query = t.to_string();
        a.fill_programs();
    }));
    c.on_own_program(|n| with_app(move |a| {
        let Some((name, target)) = a.adding.programs.as_ref().and_then(|p| p.get(n.max(0) as usize)).cloned() else { return };
        a.add_button(Kind::Program, name, target);
    }));
    c.on_own_site(|t| with_app(move |a| match buttons::site(&t) {
        Some(url) => a.add_button(Kind::Site, buttons::site_name(&url), url),
        None => {
            if let Some(w) = &a.settings_win {
                w.global::<Custom>().set_own_note(tr("That isn't a web address. Write it like youtube.com, or paste it from the browser.").into());
            }
        }
    }));
    // The box it is typed in keeps what was typed; here it is taken over without touching that.
    c.on_own_renamed(|id, t| with_app(move |a| {
        let name = buttons::clean_name(&t);
        if let Some(b) = a.settings.buttons.iter_mut().find(|b| b.id() == id).filter(|b| !name.is_empty() && b.name != name) {
            b.name = name;
            save_settings(&a.settings);
            a.fill_menu_buttons();
        }
    }));
    c.on_own_removed_pressed(|id| with_app(move |a| a.remove_button(id)));
    c.on_own_back(|| with_app(|a| {
        if let Some((at, b)) = a.adding.removed.take() {
            let at = at.min(a.settings.buttons.len());
            a.settings.buttons.insert(at, b);
            a.arranged();
        }
    }));
}
