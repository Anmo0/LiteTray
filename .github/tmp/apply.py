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
    # An experiment: with the pane there, the window's own blur is off.
    sub("app/settings_frame.rs",("                    f.there = true;\n","                    f.there = true;\n                    if std::env::var_os(\"LITETRAY_ONE\").is_some() { litetray::live_glass::behind_state(HWND(f.hwnd as _), 2); }\n"),
     ("        if std::mem::take(&mut self.there) {\n","        if std::mem::take(&mut self.there) {\n            if std::env::var_os(\"LITETRAY_ONE\").is_some() { litetray::live_glass::behind_state(HWND(self.hwnd as _), 3); }\n"))
    sub("live_glass.rs",("pub fn behind_window(hwnd: HWND, on: bool) -> bool {","pub fn behind_window(hwnd: HWND, on: bool) -> bool { behind_state(hwnd, on as u32 * 3) }\npub fn behind_state(hwnd: HWND, want: u32) -> bool {\n    let on = want > 0;"),
     ("state: if on { BLUR_BEHIND } else { 0 }","state: if on { want.min(BLUR_BEHIND) } else { 0 }"))
