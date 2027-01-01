//! What shows, in which order, and how long messages stay: everything a user can arrange on
//! Settings > Customise. As it comes (`Custom::default`) LiteTray looks as it did before there was
//! anything to arrange.
//!
//! Hiding is only about what is seen. What is hidden goes on working: a hidden Pomodoro still
//! counts, a hidden prayer time is still announced. The one thing that isn't left unseen is Keep
//! awake while it is on (the app shows it in the menu then, hidden or not).

/// Things in an order the user can change, each shown or hidden. Kept as one line in settings.ini,
/// the hidden ones with a minus: `menu = sound, -display, batteries, switches`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line<const N: usize> {
    order: [u8; N],
    hidden: u16,
}

impl<const N: usize> Default for Line<N> {
    fn default() -> Self {
        Line { order: std::array::from_fn(|i| i as u8), hidden: 0 }
    }
}

impl<const N: usize> Line<N> {
    pub fn is_shown(&self, i: usize) -> bool {
        self.hidden & 1 << i == 0
    }

    pub fn show(&mut self, i: usize, on: bool) {
        if i < N {
            self.hidden = if on { self.hidden & !(1 << i) } else { self.hidden | 1 << i };
        }
    }

    /// All of them, in their order.
    pub fn all(&self) -> impl Iterator<Item = usize> + '_ {
        self.order.iter().map(|i| *i as usize)
    }

    pub fn shown(&self) -> impl Iterator<Item = usize> + '_ {
        self.all().filter(|i| self.is_shown(*i))
    }

    /// Moves `i` that many places on (or back), past hidden ones too.
    pub fn step(&mut self, i: usize, by: i32) {
        let Some(at) = self.all().position(|x| x == i) else { return };
        let to = (at as i32 + by).clamp(0, N as i32 - 1) as usize;
        if to > at {
            self.order[at..=to].rotate_left(1);
        } else {
            self.order[to..=at].rotate_right(1);
        }
    }

    /// In the order they came in.
    pub fn is_in_order(&self) -> bool {
        self.order == Self::default().order
    }

    pub fn to_text(&self, names: &[&str; N]) -> String {
        self.all().map(|i| format!("{}{}", if self.is_shown(i) { "" } else { "-" }, names[i])).collect::<Vec<_>>().join(", ")
    }

    /// Names it doesn't know are skipped. One the line doesn't have (from a newer version, or lost
    /// while editing the file) is shown, after the one it comes after by itself.
    pub fn from_text(text: &str, names: &[&str; N]) -> Self {
        let mut all: Vec<u8> = Vec::with_capacity(N);
        let mut hidden = 0;
        for word in text.split(',').map(str::trim) {
            let name = word.trim_start_matches('-').trim();
            if let Some(i) = names.iter().position(|n| n.eq_ignore_ascii_case(name)).filter(|i| !all.contains(&(*i as u8))) {
                all.push(i as u8);
                if word.starts_with('-') {
                    hidden |= 1 << i;
                }
            }
        }
        for i in 0..N as u8 {
            if !all.contains(&i) {
                let at = (0..i).rev().find_map(|b| all.iter().position(|x| *x == b)).map_or(0, |p| p + 1);
                all.insert(at, i);
            }
        }
        Line { order: all.try_into().unwrap_or_else(|_| Self::default().order), hidden }
    }
}

// ---- The menu of the tray icon ----

/// Its panes. The switches are Keep awake, and Apollo when that is on; the buttons are the user's
/// own (`buttons`), and the pane is there only when there are any.
pub const MENU: [&str; 5] = ["sound", "display", "batteries", "switches", "buttons"];
pub const SOUND: usize = 0;
pub const DISPLAY: usize = 1;
pub const BATTERIES: usize = 2;
pub const SWITCHES: usize = 3;
pub const BUTTONS: usize = 4;
/// What is in them and can be left out on its own (their order is fixed).
pub const MENU_PARTS: [&str; 6] = ["setups", "outputs", "apps", "awake", "apollo", "close"];
pub const SETUPS: usize = 0;
pub const OUTPUTS: usize = 1;
pub const APPS: usize = 2;
pub const AWAKE: usize = 3;
pub const APOLLO: usize = 4;
/// The line that closes LiteTray, under all panes.
pub const CLOSE: usize = 5;

/// Items of the right-click menu that can be left out. Settings and Exit always stay, and so do
/// the two that only come when they are needed (an update, Restart Explorer).
pub const TRAY: [&str; 4] = ["startup", "mute_sound", "mute_mic", "pomodoro"];
pub const TRAY_STARTUP: usize = 0;
pub const TRAY_SOUND: usize = 1;
pub const TRAY_MIC: usize = 2;
pub const TRAY_POMODORO: usize = 3;

// ---- The taskbar ----

/// The readouts, numbered as the strip's groups.
pub const STRIP: [&str; 3] = ["batteries", "prayer", "pomodoro"];
pub const STRIP_PRAYER: usize = 1;
pub const STRIP_POMODORO: usize = 2;

// ---- The Settings window ----

/// Its pages, from page 1 on. General and Customise are always there, at the end.
pub const PAGES: [&str; 7] = ["sound", "display", "batteries", "prayer", "pomodoro", "keyboard", "integrations"];

/// The sidebar: page numbers, with -1 for a space between two groups. The groups only make sense
/// in the order they were made for.
pub fn sidebar(pages: &Line<7>) -> Vec<i32> {
    let mut out: Vec<i32> = Vec::new();
    for i in pages.shown() {
        let group = |p: i32| match p {
            1..=3 => 0,
            4 | 5 => 1,
            _ => 2,
        };
        let page = i as i32 + 1;
        if pages.is_in_order() && out.last().is_some_and(|last| group(*last) != group(page)) {
            out.push(-1);
        }
        out.push(page);
    }
    out
}

/// A tile of the home board: where it stands, and how many columns it takes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tile {
    pub col: usize,
    pub row: usize,
    pub span: usize,
}

/// The board for one size of window.
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub cols: usize,
    /// How the height is shared out among the rows.
    pub share: Vec<f32>,
    /// Sound, Batteries, Prayer times, Pomodoro, Display, Keyboard, Integrations, General. None: not
    /// on the board.
    pub tiles: [Option<Tile>; 8],
}

/// The boards there are: small (General is a line of its own under it), and large with four, three
/// or two columns.
pub const BOARDS: usize = 4;

/// Each tile's page.
const TILE_PAGES: [usize; 7] = [1, 3, 4, 5, 2, 6, 7];

/// Lays out board number `which` with the pages that show, none of them leaving a hole.
pub fn board(which: usize, pages: &Line<7>) -> Plan {
    let most = [3, 4, 3, 2][which];
    // What a tile would like to have: Sound and the day's prayers are wide things.
    let wish = |n: usize| if (n == 0 && matches!(which, 0 | 2)) || (n == 2 && which == 0) { 2 } else { 1 };
    // The board has an order of its own; a changed one is the sidebar's.
    let mut order: Vec<usize> = if pages.is_in_order() { (0..7).collect() } else { pages.all().filter_map(|p| TILE_PAGES.iter().position(|t| *t == p + 1)).collect() };
    order.retain(|n| pages.is_shown(TILE_PAGES[*n] - 1));
    let whole = order.len() == 7 && pages.is_in_order();
    if which > 0 {
        order.push(7);
    }
    let all: usize = order.iter().map(|n| wish(*n)).sum();
    // As few columns as make no more rows.
    let rows_in = |c: usize| all.div_ceil(c);
    // The small one's line for General needs the width of two.
    let widest = order.iter().map(|n| wish(*n)).max().unwrap_or(1).max(if which == 0 { 2 } else { 1 });
    let cols = (widest..=most).find(|c| rows_in(*c) <= rows_in(most)).unwrap_or(most);
    let mut tiles = [None; 8];
    // How much of each row is taken, and by which tile last.
    let mut rows: Vec<(usize, usize)> = Vec::new();
    for n in order {
        let span = wish(n).min(cols);
        // The first row with room for it: a gap a wide one left is taken by the next narrow one.
        let row = rows.iter().position(|r| r.0 + span <= cols).unwrap_or_else(|| {
            rows.push((0, n));
            rows.len() - 1
        });
        tiles[n] = Some(Tile { col: rows[row].0, row, span });
        rows[row] = (rows[row].0 + span, n);
    }
    for (taken, last) in &rows {
        if let Some(t) = &mut tiles[*last] {
            t.span += cols - taken;
        }
    }
    let share = if rows.is_empty() {
        Vec::new()
    } else if whole {
        // The rows whose tiles hold more are taller.
        [&[0.34, 0.33, 0.33][..], &[0.545, 0.455], &[0.33, 0.37, 0.30], &[0.27, 0.27, 0.23, 0.23]][which].to_vec()
    } else {
        vec![1.0 / rows.len() as f32; rows.len()]
    };
    Plan { cols, share, tiles }
}

// ---- Messages on the screen ----

/// What a message is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The sound goes somewhere else: a setup, Sonar's output, the headset.
    Sound,
    /// The sound or the microphone was muted, or is back.
    Mute,
    Brightness,
    Prayer,
    /// A focus or a break is over. It asks what now, so its time starts when someone is there.
    Pomodoro,
    Battery,
    Update,
    /// Something LiteTray did in another app: OBS, Apollo, TranslucentTB, Wallpaper Engine.
    Apps,
    /// Something didn't work or needs a hand.
    Problem,
}

pub const KINDS: [Kind; 9] = [Kind::Sound, Kind::Mute, Kind::Brightness, Kind::Prayer, Kind::Pomodoro, Kind::Battery, Kind::Update, Kind::Apps, Kind::Problem];
const KIND_NAMES: [&str; 9] = ["sound", "mute", "brightness", "prayer", "pomodoro", "battery", "update", "apps", "problem"];
/// Half seconds, as they come. Asking for something (charge the mouse) takes longer to read; the
/// prayer's is the owner's (2026-12-23: 3 seconds).
const KIND_HALVES: [u8; 9] = [5, 5, 5, 6, 40, 12, 12, 5, 5];

/// Where messages show on their screen.
pub const PLACES: [&str; 6] = ["top-left", "top", "top-right", "bottom-left", "bottom", "bottom-right"];
pub const BOTTOM: u8 = 4;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Messages {
    /// Kinds that don't show, a bit each. Not the prayer's: that is its own setting, older than this.
    off: u16,
    /// Half seconds.
    halves: [u8; 9],
    /// An index into `PLACES`.
    pub place: u8,
}

impl Default for Messages {
    fn default() -> Self {
        Messages { off: 0, halves: KIND_HALVES, place: BOTTOM }
    }
}

impl Messages {
    pub fn is_on(&self, k: Kind) -> bool {
        self.off & 1 << k as u16 == 0
    }

    pub fn turn(&mut self, k: Kind, on: bool) {
        self.off = if on { self.off & !(1 << k as u16) } else { self.off | 1 << k as u16 };
    }

    /// How long it stays, in milliseconds.
    pub fn ms(&self, k: Kind) -> u32 {
        self.halves[k as usize] as u32 * 500
    }

    /// The shortest and the longest time, and a step between, in half seconds.
    fn range(k: Kind) -> (u8, u8, u8) {
        // The Pomodoro's waits for an answer.
        if k == Kind::Pomodoro { (10, 240, 10) } else { (2, 40, 1) }
    }

    pub fn is_shortest(&self, k: Kind) -> bool {
        self.halves[k as usize] <= Self::range(k).0
    }

    pub fn is_longest(&self, k: Kind) -> bool {
        self.halves[k as usize] >= Self::range(k).1
    }

    /// A few steps longer, or shorter.
    pub fn stay(&mut self, k: Kind, steps: i32) {
        let (least, most, step) = Self::range(k);
        let h = &mut self.halves[k as usize];
        *h = (*h as i32 + steps * step as i32).clamp(least as i32, most as i32) as u8;
    }

    pub fn off_text(&self) -> String {
        KINDS.iter().filter(|k| !self.is_on(**k)).map(|k| KIND_NAMES[*k as usize]).collect::<Vec<_>>().join(", ")
    }

    pub fn read_off(&mut self, text: &str) {
        self.off = text.split(',').filter_map(|w| KIND_NAMES.iter().position(|n| *n == w.trim())).filter(|i| *i != Kind::Prayer as usize).fold(0, |all, i| all | 1 << i);
    }

    /// "sound 2.5, mute 2.5, ...", in seconds.
    pub fn seconds_text(&self) -> String {
        KINDS.iter().map(|k| format!("{} {}", KIND_NAMES[*k as usize], seconds(self.ms(*k)))).collect::<Vec<_>>().join(", ")
    }

    pub fn read_seconds(&mut self, text: &str) {
        for word in text.split(',') {
            let Some((name, s)) = word.trim().split_once(' ') else { continue };
            let (Some(i), Ok(s)) = (KIND_NAMES.iter().position(|n| *n == name), s.trim().parse::<f32>()) else { continue };
            let (least, most, _) = Self::range(KINDS[i]);
            self.halves[i] = (s * 2.0).round().clamp(least as f32, most as f32) as u8;
        }
    }
}

/// "2.5" or "3".
pub fn seconds(ms: u32) -> String {
    if ms % 1000 == 0 { (ms / 1000).to_string() } else { format!("{}.{}", ms / 1000, ms % 1000 / 100) }
}

/// Everything that is arranged on Settings > Customise and isn't an older setting.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Custom {
    pub menu: Line<5>,
    pub menu_parts: Line<6>,
    pub tray: Line<4>,
    pub strip: Line<3>,
    /// The readouts only on the taskbar of the main screen.
    pub main_taskbar: bool,
    pub pages: Line<7>,
    pub messages: Messages,
}

impl Custom {
    /// Tile `n` of the board is there (the last is General's).
    pub fn tile_shown(&self, n: usize) -> bool {
        TILE_PAGES.get(n).is_none_or(|p| self.pages.is_shown(p - 1))
    }

    pub fn to_text(&self) -> String {
        format!(
            "menu = {}\nmenu_parts = {}\ntray_menu = {}\ntaskbar = {}\ntaskbar_main_only = {}\nsettings_pages = {}\nmessages_off = {}\nmessage_seconds = {}\nmessage_place = {}\n",
            self.menu.to_text(&MENU),
            self.menu_parts.to_text(&MENU_PARTS),
            self.tray.to_text(&TRAY),
            self.strip.to_text(&STRIP),
            self.main_taskbar,
            self.pages.to_text(&PAGES),
            self.messages.off_text(),
            self.messages.seconds_text(),
            PLACES[(self.messages.place as usize).min(PLACES.len() - 1)],
        )
    }

    /// Takes one line of settings.ini if it is one of these.
    pub fn read(&mut self, key: &str, v: &str) -> bool {
        match key {
            "menu" => self.menu = Line::from_text(v, &MENU),
            "menu_parts" => self.menu_parts = Line::from_text(v, &MENU_PARTS),
            "tray_menu" => self.tray = Line::from_text(v, &TRAY),
            "taskbar" => self.strip = Line::from_text(v, &STRIP),
            "taskbar_main_only" => self.main_taskbar = v == "true",
            "settings_pages" => self.pages = Line::from_text(v, &PAGES),
            "messages_off" => self.messages.read_off(v),
            "message_seconds" => self.messages.read_seconds(v),
            "message_place" => {
                if let Some(i) = PLACES.iter().position(|p| *p == v) {
                    self.messages.place = i as u8;
                }
            }
            _ => return false,
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_order_is_kept_as_one_line() {
        let mut l = Line::<5>::default();
        assert_eq!(l.to_text(&MENU), "sound, display, batteries, switches, buttons");
        l.show(DISPLAY, false);
        l.step(SWITCHES, -2);
        assert_eq!(l.to_text(&MENU), "sound, switches, -display, batteries, buttons");
        assert_eq!(Line::from_text(&l.to_text(&MENU), &MENU), l);
        assert_eq!(l.shown().collect::<Vec<_>>(), [SOUND, SWITCHES, BATTERIES, BUTTONS]);
        l.step(SOUND, 9);
        assert_eq!(l.all().last(), Some(SOUND));
        l.step(SOUND, -9);
        assert_eq!(l.all().next(), Some(SOUND));
    }

    #[test]
    fn a_line_edited_by_hand_still_has_everything_once() {
        // Unknown and doubled names go; what is missing comes back shown, in its usual company.
        let l = Line::from_text("switches, nonsense, -Sound, switches,, display", &MENU);
        assert_eq!(l.to_text(&MENU), "switches, buttons, -sound, display, batteries");
        assert_eq!(Line::from_text("", &MENU), Line::default());
        assert_eq!(Line::from_text("- apps", &MENU_PARTS).to_text(&MENU_PARTS), "setups, outputs, -apps, awake, apollo, close");
    }

    #[test]
    fn the_sidebar_keeps_its_groups_until_it_is_rearranged() {
        let mut p = Line::<7>::default();
        assert_eq!(sidebar(&p), [1, 2, 3, -1, 4, 5, -1, 6, 7]);
        p.show(3, false);
        p.show(4, false);
        assert_eq!(sidebar(&p), [1, 2, 3, -1, 6, 7]);
        p.step(6, -6);
        assert_eq!(sidebar(&p), [7, 1, 2, 3, 6]);
        (0..7).for_each(|i| p.show(i, false));
        assert!(sidebar(&p).is_empty());
    }

    #[test]
    fn the_board_as_it_came() {
        let p = Line::default();
        let at = |which| {
            let b = board(which, &p);
            let t: Vec<_> = b.tiles.iter().map(|t| t.map(|t| (t.col, t.row, t.span))).collect();
            (b.cols, t)
        };
        assert_eq!(at(0), (3, vec![Some((0, 0, 2)), Some((2, 0, 1)), Some((0, 1, 2)), Some((2, 1, 1)), Some((0, 2, 1)), Some((1, 2, 1)), Some((2, 2, 1)), None]));
        assert_eq!(at(1), (4, (0..8).map(|i| Some((i % 4, i / 4, 1))).collect()));
        assert_eq!(at(2), (3, vec![Some((0, 0, 2)), Some((2, 0, 1)), Some((0, 1, 1)), Some((1, 1, 1)), Some((2, 1, 1)), Some((0, 2, 1)), Some((1, 2, 1)), Some((2, 2, 1))]));
        assert_eq!(at(3), (2, (0..8).map(|i| Some((i % 2, i / 2, 1))).collect()));
    }

    /// Whatever is hidden and in whatever order: every tile that shows is there once, and the board
    /// has neither holes nor overlaps, nor more rows than it came with.
    #[test]
    fn no_board_has_a_hole() {
        for hidden in 0..128u32 {
            for turn in 0..7 {
                let mut p = Line::<7>::default();
                (0..7).for_each(|i| p.show(i, hidden >> i & 1 == 0));
                p.step(turn, if turn % 2 == 0 { 6 } else { -6 });
                for which in 0..BOARDS {
                    let b = board(which, &p);
                    let shown = p.shown().count() + (which > 0) as usize;
                    assert_eq!(b.tiles.iter().flatten().count(), shown);
                    assert!(b.share.len() <= [3, 2, 3, 4][which], "{which} {p:?}: {b:?}");
                    assert!(b.share.is_empty() || (b.share.iter().sum::<f32>() - 1.0).abs() < 0.001);
                    let mut cells = vec![0; b.cols * b.share.len()];
                    for t in b.tiles.iter().flatten() {
                        (t.col..t.col + t.span).for_each(|c| cells[t.row * b.cols + c] += 1);
                    }
                    assert!(shown == 0 || cells.iter().all(|c| *c == 1), "{which} {p:?}: {b:?}");
                }
            }
        }
    }

    #[test]
    fn messages_stay_as_long_as_before() {
        let m = Messages::default();
        assert_eq!(KINDS.map(|k| m.ms(k)), [2500, 2500, 2500, 3000, 20_000, 6000, 6000, 2500, 2500]);
        assert!(KINDS.iter().enumerate().all(|(i, k)| *k as usize == i && m.is_on(*k)));
        assert_eq!(seconds(2500), "2.5");
        assert_eq!(seconds(20_000), "20");
    }

    #[test]
    fn a_messages_time_has_its_ends() {
        let mut m = Messages::default();
        m.stay(Kind::Brightness, -2);
        assert_eq!(m.ms(Kind::Brightness), 1500);
        m.stay(Kind::Brightness, -9);
        assert_eq!((m.ms(Kind::Brightness), m.is_shortest(Kind::Brightness)), (1000, true));
        m.stay(Kind::Brightness, 99);
        assert_eq!((m.ms(Kind::Brightness), m.is_longest(Kind::Brightness)), (20_000, true));
        m.stay(Kind::Pomodoro, 1);
        assert_eq!(m.ms(Kind::Pomodoro), 25_000);
    }

    #[test]
    fn what_is_arranged_comes_back_from_the_file() {
        let mut c = Custom::default();
        let back = |c: &Custom| {
            let mut b = Custom::default();
            for l in c.to_text().lines() {
                let (k, v) = l.split_once('=').unwrap();
                assert!(b.read(k.trim(), v.trim()), "{l}");
            }
            b
        };
        assert_eq!(back(&c), c);
        c.menu.step(BATTERIES, -2);
        c.menu_parts.show(AWAKE, false);
        c.tray.show(TRAY_STARTUP, false);
        c.strip.step(0, 2);
        c.main_taskbar = true;
        c.pages.show(4, false);
        c.messages.turn(Kind::Brightness, false);
        c.messages.stay(Kind::Battery, 3);
        c.messages.place = 1;
        assert_eq!(back(&c), c);
        // The prayer's message has its own switch, which this can't turn off behind its back.
        c.messages.read_off("prayer, mute");
        assert!(c.messages.is_on(Kind::Prayer) && !c.messages.is_on(Kind::Mute));
        c.messages.read_seconds("prayer 4, battery x, sound 0.1, mute 99, nothing 2");
        assert_eq!([Kind::Prayer, Kind::Battery, Kind::Sound, Kind::Mute].map(|k| c.messages.ms(k)), [4000, 7500, 1000, 20_000]);
    }
}
