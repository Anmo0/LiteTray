"""Puts demo.rs into the app. `apply.py old` for a tree without Customise."""
import sys,os
here=os.path.dirname(os.path.abspath(__file__)); a="crates/app/src/"
def sub(f,*p):
    s=open(a+f,encoding="utf-8").read().replace("\r\n","\n")
    for x,y in p:
        assert s.count(x)==1,(f,x,s.count(x)); s=s.replace(x,y)
    open(a+f,"w",encoding="utf-8",newline="\n").write(s)
d=open(here+"/demo.rs",encoding="utf-8").read()
if sys.argv[1:]==["old"]: d="\n".join(l for l in d.split("\n") if not l.endswith("//NEW"))
open(a+"app/demo.rs","w",encoding="utf-8").write(d)
sub("app/mod.rs",("mod tray;\n","mod tray;\npub(crate) mod demo;\n"))
sub("app/sound.rs",("            Event::Snapshot(s) => {\n","            Event::Snapshot(s) => {\n                let s = demo::snap(s);\n"),('        paths::log(&format!("sonar {s:?}"));\n','        let s = demo::sonar(s);\n'))
sub("app/battery.rs",("    pub(crate) fn on_batteries(&mut self, mut v: Vec<batteries::Status>) {\n","    pub(crate) fn on_batteries(&mut self, v: Vec<batteries::Status>) { self.demo_low(demo::batteries(v)) }\n    pub(crate) fn demo_low(&mut self, mut v: Vec<batteries::Status>) {\n"))
sub("app/display.rs",("        if self.monitors.is_empty() && self.pending_bright_delta != 0 {","        self.demo_monitors();\n        if self.monitors.is_empty() && self.pending_bright_delta != 0 {"))
sub("main.rs",("    paths::log(\"start: event loop\");\n","    let demo = pump::Timer::default();\n    if demo::on() { demo.every(Duration::from_millis(100), || with_app(|a| a.demo_cmd())); }\n    paths::log(\"start: event loop\");\n"),
 ("    with_app(|a| a.rest());\n","    with_app(|a| a.rest());\n    let demo = slint::Timer::default();\n    if demo::on() { demo.start(slint::TimerMode::Repeated, Duration::from_millis(100), || with_app(|a| a.demo_cmd())); }\n"))
sub("app/settings_glass.rs",("    pub(crate) fn tile_placed(&mut self, n: usize, at: (f32, f32, f32, f32)) {\n","    pub(crate) fn tile_placed(&mut self, n: usize, at: (f32, f32, f32, f32)) {\n        crate::app::demo::note(format!(\"tile {n} {at:?} glass {}\", self.glass.is_some()));\n"),
 ("        let _ = g.tx.send(Ask {","        crate::app::demo::note(format!(\"ask {gen} page {} panes {}\", p.get_page(), panes.len()));\n        let _ = g.tx.send(Ask {"),
 ("            g.shown_gen = gen;\n","            g.shown_gen = gen;\n            crate::app::demo::note(format!(\"shown {gen}\"));\n"))

if sys.argv[1:]!=["old"] and os.path.exists(a+"app/settings_frame.rs"):
    # An experiment: the ways to a window that is clear where its picture is.
    sub("live_glass.rs",("    accent(hwnd, SEE_THROUGH, 2)\n","""    match std::env::var("LITETRAY_CLEAR").unwrap_or_default().as_str() {
        "b" | "e" => unsafe {
            use windows::Win32::Graphics::{Dwm::*, Gdi::*};
            let r = CreateRectRgn(0, 0, -1, -1);
            let b = DWM_BLURBEHIND { dwFlags: DWM_BB_ENABLE | DWM_BB_BLURREGION, fEnable: true.into(), hRgnBlur: r, fTransitionOnMaximized: false.into() };
            let ok = DwmEnableBlurBehindWindow(hwnd, &b).is_ok();
            let _ = DeleteObject(r.into());
            crate::paths::log(&format!("clear by region {ok}"));
            accent(hwnd, 0, 0)
        },
        "c" => accent_in(hwnd, SEE_THROUGH, 2, 0x0100_0000),
        "d" => accent(hwnd, 0, 0),
        _ => accent(hwnd, SEE_THROUGH, 2),
    }
"""),("fn accent(hwnd: HWND, state: u32, flags: u32) -> bool {","fn accent(hwnd: HWND, state: u32, flags: u32) -> bool { accent_in(hwnd, state, flags, 0) }\nfn accent_in(hwnd: HWND, state: u32, flags: u32, colour: u32) -> bool {"),
    ("let mut policy = Policy { state, flags, colour: 0, animation: 0 };","let mut policy = Policy { state, flags, colour, animation: 0 };"))
