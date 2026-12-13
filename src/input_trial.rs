//! App-local integration check. Exercise the live AppKit responder, winit's
//! event queue, physical-key dispatcher, game and layout. Never post to the OS
//! event tap, change focus, simulate user cursor movement or read other windows.
use crate::{
    client::Client,
    sim::{Action, Pane},
};
use anyhow::{Context, Result, bail, ensure};
use objc2::encode::{Encoding, RefEncode};
use objc2::{ClassType, msg_send};
use objc2_app_kit::{NSEvent, NSEventModifierFlags, NSEventType, NSView};
use objc2_foundation::{NSPoint, NSString};
use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};
use winit::{
    keyboard::KeyCode::{self, *},
    raw_window_handle::{HasWindowHandle, RawWindowHandle},
    window::Window,
};
// NSEvent's CGEvent bridge is typed as CGEventRef, not void*. Keep the
// handle borrowed and opaque; objc2 checks both selectors in debug builds.
#[repr(C)]
struct EventRef {
    _opaque: [u8; 0],
}
// SAFETY: CoreGraphics declares CGEventRef as a pointer to __CGEvent
// (Objective-C encoding ^{__CGEvent=}); no Rust value is constructed.
unsafe impl RefEncode for EventRef {
    const ENCODING_REF: Encoding = Encoding::Pointer(&Encoding::Struct("__CGEvent", &[]));
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGEventSetIntegerValueField(event: *mut EventRef, field: u32, value: i64);
}

#[path = "launch_trial.rs"]
mod launch_trial;
#[derive(Default)]
pub(super) struct Trial {
    boot: Option<launch_trial::Boot>,
    phase: usize,
    pending: VecDeque<(KeyCode, bool)>,
    began: Option<Instant>,
    mouse: VecDeque<(winit::event::MouseButton, bool)>,
    mouse_count: usize,
    before: f32,
    count: usize,
    shifted: bool,
    controlled: bool,
}
impl Trial {
    pub fn accepts(&mut self, code: KeyCode, down: bool) -> bool {
        if self.pending.front() == Some(&(code, down)) {
            self.count += 1;
            self.pending.pop_front();
            true
        } else {
            false
        }
    }
    pub fn awaits_pointer(&self) -> bool {
        !self.mouse.is_empty()
    }
    pub fn accepts_button(&mut self, button: winit::event::MouseButton, down: bool) -> bool {
        if self.mouse.front() == Some(&(button, down)) {
            self.mouse.pop_front();
            self.mouse_count += 1;
            true
        } else {
            false
        }
    }
    fn click(&mut self, w: &Window, c: &Client, action: Action, right: bool) -> Result<()> {
        self.stroke(w, c, &[action], right)
    }
    fn stroke(&mut self, w: &Window, c: &Client, path: &[Action], right: bool) -> Result<()> {
        let points = path
            .iter()
            .map(|&action| {
                c.journal
                    .hits
                    .iter()
                    .find(|h| h.1 == action)
                    .map(|h| h.0.center())
                    .context("No action to click")
            })
            .collect::<Result<Vec<_>>>()?;
        self.stroke_at(w, c, &points, right)
    }
    // Probe fixed coordinates from the reference 1280 × 720 drawable,
    // re-centred on the hidden window. Never look up or inject a hit.
    fn chart_at(&mut self, w: &Window, c: &Client, x: f32, y: f32, right: bool) -> Result<()> {
        let [width, height] = c.journal.size;
        let p = egui::pos2(width * 0.5 + x - 640., height * 0.5 + y - 360.);
        self.stroke_at(w, c, &[p], right)
    }
    // The enamel plate is drawn on the physical pixel grid, not the
    // chart's scale. Independent fixed points measured from the 1280×720
    // plate are 3× there, 1× on the 640×380 smoke drawable. This still
    // posts through the real view and doesn't read the hit list.
    fn tray_at(&mut self, w: &Window, c: &Client, x: f32, y: f32, right: bool) -> Result<()> {
        let [width, height] = c.journal.size;
        let native = c.journal.scale;
        let factor = match (width * native).round() as u32 {
            640 => 1.,
            1280 => 3.,
            other => bail!("Unexpected hidden drawable width: {other}"),
        } / (3. * native);
        let point = egui::pos2(
            width * 0.5 + (x - 640.) * factor,
            height * 0.5 + (y - 360.) * factor,
        );
        self.stroke_at(w, c, &[point], right)
    }
    fn stroke_at(
        &mut self,
        w: &Window,
        c: &Client,
        path: &[egui::Pos2],
        right: bool,
    ) -> Result<()> {
        use winit::event::MouseButton;
        ensure!(!path.is_empty());
        for (i, &point) in path.iter().chain(path.last()).enumerate() {
            let down = i == 0;
            let drag = !down && i < path.len();
            let scale = c.journal.scale as f64 / w.scale_factor();
            let loc = NSPoint::new(point.x as f64 * scale, point.y as f64 * scale);
            let RawWindowHandle::AppKit(raw) = w.window_handle()?.as_raw() else {
                bail!("Not an AppKit window")
            };
            // SAFETY: use only our own hidden game's view and its content coordinates.
            // No cursor warp, system-wide posting, host desktop or other apps.
            unsafe {
                let view = &*raw.ns_view.cast::<NSView>().as_ptr();
                let p = view.convertPoint_toView(loc, None);
                let n = view
                    .window()
                    .context("Detached integration view")?
                    .windowNumber();
                let kind = if drag {
                    if right {
                        NSEventType::RightMouseDragged
                    } else {
                        NSEventType::LeftMouseDragged
                    }
                } else {
                    match (right, down) {
                        (true, true) => NSEventType::RightMouseDown,
                        (true, false) => NSEventType::RightMouseUp,
                        (false, true) => NSEventType::LeftMouseDown,
                        (false, false) => NSEventType::LeftMouseUp,
                    }
                };
                let event=NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
                    kind,p,NSEventModifierFlags::empty(),1.+self.phase as f64/30.,n,None,1,1,if down{1.}else{0.}
                ).context("Unable to create local AppKit pointer event")?;
                if right {
                    // The convenience initializer sometimes leaves buttonNumber
                    // at zero even for .rightMouseDown. Round-trip a privately
                    // constructed event through the documented local CGEvent
                    // bridge. Never post, warp the pointer or synthesize input
                    // for any view other than this game's own hidden responder.
                    let local = if event.buttonNumber() == 1 {
                        &*event
                    } else {
                        let raw: *mut EventRef = msg_send![&*event, CGEvent];
                        ensure!(!raw.is_null(), "No local CGEvent backing");
                        const BUTTON_NUMBER: u32 = 3;
                        CGEventSetIntegerValueField(raw, BUTTON_NUMBER, 1);
                        let ptr: *const NSEvent = msg_send![NSEvent::class(),eventWithCGEvent:raw];
                        ptr.as_ref().context("No right-click bridge")?
                    };
                    ensure!(
                        local.buttonNumber() == 1,
                        "Wrong button in AppKit right-click event"
                    );
                    if drag {
                        view.rightMouseDragged(local);
                        continue;
                    }
                    self.mouse.push_back((MouseButton::Right, down));
                    if down {
                        view.rightMouseDown(local);
                    } else {
                        view.rightMouseUp(local);
                    }
                } else {
                    if drag {
                        view.mouseDragged(&event);
                        continue;
                    }
                    self.mouse.push_back((MouseButton::Left, down));
                    if down {
                        view.mouseDown(&event);
                    } else {
                        view.mouseUp(&event);
                    }
                }
            }
        }
        Ok(())
    }
    fn emit(&mut self, w: &Window, key: KeyCode, down: bool) -> Result<()> {
        let (scancode, ch) = match key {
            KeyB => (11, "b"),
            Digit0 => (29, "0"),
            Digit1 => (18, "1"),
            Digit2 => (19, "2"),
            Digit9 => (25, "9"),
            KeyV => (9, "v"),
            KeyC => (8, "c"),
            KeyO => (31, "o"),
            KeyI => (34, "i"),
            KeyL => (37, "l"),
            KeyP => (35, "p"),
            KeyX => (7, "x"),
            KeyZ => (6, "z"),
            KeyG => (5, "g"),
            KeyF => (3, "f"),
            Backspace => (51, "\x08"),
            KeyE => (14, "e"),
            KeyT => (17, "t"),
            KeyJ => (38, "j"),
            KeyM => (46, "m"),
            KeyN => (45, "n"),
            KeyW => (13, "w"),
            Tab => (48, "\t"),
            Enter => (36, "\r"),
            Escape => (53, "\x1b"),
            Space => (49, " "),
            ArrowRight => (124, "\u{f703}"),
            ArrowDown => (125, "\u{f701}"),
            BracketRight => (30, "]"),
            ShiftLeft => (56, ""),
            ControlLeft => (59, ""),
            _ => bail!("Unmapped integration key: {key:?}"),
        };
        let RawWindowHandle::AppKit(raw) = w.window_handle()?.as_raw() else {
            bail!("Not an AppKit window")
        };
        let modifier = matches!(key, ShiftLeft | ControlLeft);
        if key == ShiftLeft {
            self.shifted = down;
        }
        if key == ControlLeft {
            self.controlled = down;
        }
        let kind = if modifier {
            NSEventType::FlagsChanged
        } else if down {
            NSEventType::KeyDown
        } else {
            NSEventType::KeyUp
        };
        let mut flags = NSEventModifierFlags::empty();
        if self.shifted {
            flags |= NSEventModifierFlags::NSEventModifierFlagShift;
        }
        if self.controlled {
            flags |= NSEventModifierFlags::NSEventModifierFlagControl;
        }
        let text = NSString::from_str(ch);
        // SAFETY: this is our own winit window's NSView, alive and borrowed
        // synchronously from the main-thread event-loop callback. AppKit
        // retains the strings for the lifetime of the event. Only that view
        // receives the event; there is no accessibility permission involved.
        unsafe {
            let view = &*raw.ns_view.cast::<NSView>().as_ptr();
            let window = view.window().context("Detached integration view")?;
            let n = window.windowNumber();
            let event=NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
                kind,NSPoint::new(0.,0.),flags,1.0+self.phase as f64/30.,n,None,&text,&text,false,scancode
            ).context("Unable to create local AppKit event")?;
            self.pending.push_back((key, down));
            if modifier {
                view.flagsChanged(&event);
            } else if down {
                view.keyDown(&event);
            } else {
                view.keyUp(&event);
            }
        }
        Ok(())
    }
    fn tap(&mut self, w: &Window, key: KeyCode) -> Result<()> {
        self.emit(w, key, true)?;
        self.emit(w, key, false)
    }
    fn chord(&mut self, w: &Window, modifier: KeyCode, key: KeyCode) -> Result<()> {
        self.emit(w, modifier, true)?;
        self.tap(w, key)?;
        self.emit(w, modifier, false)
    }
    pub fn advance(&mut self, w: &Window, c: &mut Client) -> Result<bool> {
        let start = *self.began.get_or_insert_with(Instant::now);
        ensure!(
            start.elapsed() < Duration::from_secs(8),
            "No AppKit response at stage {}, waiting for key {:?}, mouse {:?}",
            self.phase,
            self.pending.front(),
            self.mouse.front()
        );
        if !self.pending.is_empty() || self.awaits_pointer() {
            return Ok(false);
        }
        if let Some(b) = self.boot.take() {
            return self.takeoff(w, c, b);
        }
        // Fixed-step and in-memory only, with the same renderer as the main window.
        c.update(1. / 30.);
        let buffer = c.r.picture();
        c.draw(&buffer.create_view(&Default::default()));
        use crate::recipes::Command as Book;
        // For this app-local smoke, mouse-look is an ordinary relative
        // motion at the client boundary. All keys, including the gift,
        // come from the AppKit responder rather than direct game commands.
        let aim = |c: &mut Client, target: glam::Vec3| {
            let mut eye = c.g.player.clone();
            eye.face(target);
            let scale = c.g.prefs.sensitivity as f32 * 0.000023;
            c.g.look(
                (eye.yaw - c.g.player.yaw) / scale,
                (c.g.player.pitch - eye.pitch) / scale,
            );
        };
        use crate::{
            catalogue::Kind::{Berry, Boards, Ivory, Oilcap, Pick, Reel},
            leaf::{Offer, Order},
            pack::Stack,
            sim::first_light::Cmd,
        };
        match self.phase {
            0 => {
                ensure!(c.g.pane == Pane::Title);
                self.tap(w, ArrowRight)?;
                self.tap(w, KeyB)?;
            }
            1 => {
                ensure!(c.g.pane == Pane::Play && c.g.creative && c.g.shelf == 1);
                self.emit(w, KeyW, true)?;
            }
            2 => {
                for _ in 1..15 {
                    c.update(1. / 30.);
                }
                self.before = c.g.player.p.z;
                self.tap(w, KeyE)?;
            }
            3 => {
                ensure!(c.g.pane == Pane::Pack);
                ensure!(c.g.player.p.z == self.before);
                self.tap(w, KeyE)?;
            }
            4 => {
                ensure!(c.g.pane == Pane::Play);
                for _ in 1..30 {
                    c.update(1. / 30.);
                }
                let distance = self.before - c.g.player.p.z;
                ensure!(distance > 3.9, "Coasted only {distance} blocks after E/E");
                println!("Held W crossed E/E: {distance:.3} blocks in the next simulated second");
                self.emit(w, KeyW, false)?;
                self.tap(w, Tab)?;
            }
            5 => {
                ensure!(c.g.nav == Some(Action::Slot(9)));
                self.tap(w, Tab)?;
                for _ in 0..3 {
                    self.tap(w, ArrowRight)?;
                }
                self.tap(w, Space)?;
            }
            6 => {
                ensure!(c.g.pack.hand.n == 6);
                self.chord(w, ShiftLeft, Tab)?;
            }
            7 => {
                ensure!(c.g.nav == Some(Action::Slot(9)));
                self.tap(w, Space)?;
            }
            8 => {
                ensure!(c.g.pack.slots[9].n == 1 && c.g.pack.hand.n == 5);
                self.tap(w, KeyZ)?;
            }
            9 => {
                ensure!(c.g.pack.hand.n == 12);
                self.tap(w, Enter)?;
                self.chord(w, ShiftLeft, Enter)?;
            }
            10 => {
                ensure!(c.g.pack.slots[3].n == 12 && c.g.pack.hand.empty());
                self.tap(w, Tab)?;
                self.tap(w, Tab)?;
                self.tap(w, BracketRight)?;
                self.tap(w, ArrowDown)?;
            }
            11 => {
                ensure!(c.g.nav == Some(Action::Craft(7)));
                ensure!(c.journal.hits.iter().any(|a| Some(a.1) == c.g.nav));
                self.tap(w, Enter)?;
            }
            12 => {
                ensure!(c.g.toast.contains("materials"));
                self.tap(w, KeyB)?;
                self.tap(w, BracketRight)?;
            }
            13 => {
                ensure!(matches!(c.g.nav, Some(Action::Get(_))));
                self.tap(w, Enter)?;
            }
            14 => {
                ensure!(c.g.pane == Pane::Play);
                let idx = crate::sim::Game::palette()
                    .iter()
                    .position(|k| *k == crate::catalogue::Kind::Cedar)
                    .context("Cedar not listed")?;
                self.tap(w, KeyB)?;
                for _ in 0..3 {
                    self.tap(w, Tab)?
                }
                for _ in 0..idx / 28 {
                    self.tap(w, BracketRight)?
                }
                for _ in 0..(idx % 28) / 7 {
                    self.tap(w, ArrowDown)?
                }
                for _ in 0..idx % 7 {
                    self.tap(w, ArrowRight)?
                }
                self.tap(w, Enter)?;
            }
            15 => {
                ensure!(c.g.pack.active().kind == crate::catalogue::Kind::Cedar);
                self.tap(w, KeyE)?;
                for _ in 0..3 {
                    self.tap(w, Tab)?
                }
                self.tap(w, Enter)?;
            }
            16 => {
                ensure!(c.g.pack.slots[3].n == 16);
                self.click(w, c, Action::Slot(3), false)?;
            }
            17 => {
                ensure!(c.g.nav.is_none() && c.g.pack.hand.n == 16);
                self.click(w, c, Action::Slot(8), false)?;
            }
            18 => {
                ensure!(c.g.pack.hand.empty() && c.g.pack.slots[8].n == 16);
                self.click(w, c, Action::Slot(8), true)?;
            }
            19 => {
                ensure!(
                    c.g.pack.hand.n == 8 && c.g.pack.slots[8].n == 8,
                    "Right split failed. Hover {:?}",
                    c.g.hover
                );
                self.click(w, c, Action::Slot(9), true)?;
            }
            20 => {
                ensure!(
                    c.g.pack.hand.n == 7 && c.g.pack.slots[9].n == 1,
                    "Right deposit failed. Hover {:?}",
                    c.g.hover
                );
                self.click(w, c, Action::Slot(8), false)?;
            }
            21 => {
                ensure!(c.g.pack.hand.empty() && c.g.pack.slots[8].n == 15);
                self.stroke(
                    w,
                    c,
                    &[
                        Action::Slot(8),
                        Action::Slot(16),
                        Action::Slot(17),
                        Action::Slot(18),
                    ],
                    false,
                )?;
            }
            22 => {
                ensure!(
                    c.g.pack.hand.empty() && c.g.pack.slots[16..=18].iter().all(|s| s.n == 5),
                    "Left equal share failed: {:?} / {:?}",
                    &c.g.pack.slots[16..=18],
                    c.g.pack.hand
                );
                self.stroke(
                    w,
                    c,
                    &[Action::Slot(16), Action::Slot(24), Action::Slot(25)],
                    true,
                )?;
            }
            23 => {
                ensure!(
                    c.g.pack.hand.n == 1
                        && c.g.pack.slots[16].n == 2
                        && c.g.pack.slots[24].n == 1
                        && c.g.pack.slots[25].n == 1,
                    "Right paint failed: {:?} / {:?}",
                    &c.g.pack.slots[24..=25],
                    c.g.pack.hand
                );
                self.tap(w, KeyE)?;
            }
            24 => {
                ensure!(
                    c.g.pane == Pane::Play
                        && c.g.pack.hand.empty()
                        && c.g.pack.count(crate::catalogue::Kind::Boards) == 16
                );
                self.tap(w, KeyM)?;
            }
            25 => {
                ensure!(c.g.pane == Pane::Chart);
                self.click(w, c, Action::Pin([11, -36]), false)?;
            }
            26 => {
                ensure!(c.g.log.pin == Some([11, -36]));
                self.chart_at(w, c, 404., 263., false)?;
            }
            27 => {
                ensure!(
                    c.g.log.pin == Some([-12, -64]),
                    "Map pin missed the Narrows"
                );
                self.chart_at(w, c, 404., 263., true)?;
            }
            28 => {
                ensure!(
                    c.g.log.pin.is_none(),
                    "Right-click on a signal did not clear"
                );
                self.chart_at(w, c, 488., 331., false)?;
            }
            29 => {
                ensure!(
                    c.g.log.pin == Some([9, -47]),
                    "Free map cell missed: {:?}",
                    c.g.log.pin
                );
                self.tap(w, ArrowRight)?;
                self.tap(w, Enter)?;
            }
            30 => {
                ensure!(c.g.log.pin == Some([10, -47]));
                self.chart_at(w, c, 488., 331., true)?;
            }
            31 => {
                ensure!(
                    c.g.log.pin.is_none() && c.g.wake.cursor.is_none(),
                    "Physical clear after keys failed"
                );
                self.chart_at(w, c, 409., 263., false)?;
            }
            32 => {
                ensure!(
                    c.g.log.pin == Some([-12, -64]),
                    "Medallion lost to the underlying square"
                );
                self.tap(w, Tab)?;
                self.tap(w, Enter)?;
            }
            33 => {
                ensure!(c.g.log.pin == Some([-34, -42]));
                self.tap(w, KeyM)?;
            }
            34 => {
                ensure!(c.g.pane == Pane::Play);
                self.tap(w, KeyJ)?;
            }
            35 => {
                ensure!(c.g.pane == Pane::Journal && c.g.page == 2);
                self.tap(w, Tab)?;
            }
            36 => {
                ensure!(c.g.pane == Pane::Journal && c.g.page == 2 && c.g.choir.selected.is_none());
                self.click(w, c, Action::Journal, false)?;
            }
            37 => {
                ensure!(c.g.pane == Pane::Journal && c.g.page == 0);
                self.click(w, c, Action::Plans, false)?;
            }
            38 => {
                ensure!(c.g.pane == Pane::Journal && c.g.page == 2);
                self.tap(w, KeyJ)?;
            }
            39 => {
                ensure!(c.g.pane == Pane::Play);
                self.tap(w, KeyE)?;
            }
            40 => {
                ensure!(c.g.pane == Pane::Pack);
                self.tray_at(w, c, 842., 128., false)?;
            }
            41 => {
                ensure!(c.g.pane == Pane::Atlas);
                self.chart_at(w, c, 270., 180., false)?;
            }
            42 => {
                ensure!(c.g.atlas.editing);
                for key in [KeyC, KeyO, KeyI, KeyL, Enter] {
                    self.tap(w, key)?;
                }
            }
            43 => {
                ensure!(
                    c.g.atlas.query() == "coil" && !c.g.atlas.editing,
                    "Typed query: {}",
                    c.g.atlas.query()
                );
                ensure!(c.g.atlas.selected(&c.g.atlas_rows()) == Some(33));
                self.chart_at(w, c, 990., 191., false)?;
            }
            44 => {
                ensure!(c.g.atlas.selected(&c.g.atlas_rows()) == Some(42));
                self.tap(w, KeyP)?;
            }
            45 => {
                ensure!(c.g.atlas.pin == Some(42));
                self.chart_at(w, c, 690., 305., false)?;
            }
            46 => {
                ensure!(c.g.atlas.selected(&c.g.atlas_rows()) == Some(16));
                self.tap(w, Backspace)?;
            }
            47 => {
                ensure!(c.g.atlas.selected(&c.g.atlas_rows()) == Some(42));
                self.click(w, c, Action::Atlas(Book::Close), false)?;
            }
            48 => {
                ensure!(c.g.pane == Pane::Pack && c.g.nav == Some(Action::Craft(42)));
                self.tap(w, KeyE)?;
                self.tap(w, KeyL)?;
            }
            49 => {
                ensure!(
                    c.g.pane == Pane::Atlas && c.g.atlas.selected(&c.g.atlas_rows()) == Some(42)
                );
                self.tap(w, KeyP)?;
                self.tap(w, KeyL)?;
            }
            50 => {
                ensure!(c.g.pane == Pane::Play && c.g.atlas.pin.is_none());
                self.tap(w, KeyN)?;
            }
            51 => {
                ensure!(c.g.pane == Pane::Almanac && c.g.passage_status().is_err());
                self.tap(w, Enter)?;
            }
            52 => {
                ensure!(c.g.pane == Pane::Almanac && !c.g.bearings.abroad);
                self.click(w, c, Action::Resume, false)?;
            }
            53 => {
                ensure!(c.g.pane == Pane::Play);
                self.tap(w, Escape)?;
            }
            54 => {
                ensure!(c.g.pane == Pane::Pause && c.g.keys.down.is_empty());
                self.click(w, c, Action::Return, false)?;
            }
            55 => {
                ensure!(c.g.pane == Pane::Title && c.g.shelf == 1);
                self.tap(w, KeyV)?;
            }
            56 => {
                ensure!(c.g.pane == Pane::Desk && c.g.desk.as_ref().is_some_and(|d| d.creative));
                for k in [
                    Digit9,
                    Digit1,
                    Digit0,
                    Digit1,
                    Tab,
                    KeyP,
                    KeyI,
                    KeyP,
                    BracketRight,
                    ArrowDown,
                ] {
                    self.tap(w, k)?;
                }
            }
            57 => {
                let d = c.g.desk.as_ref().context("No custom chart")?;
                ensure!(
                    d.seed() == Some(9101) && d.name == "pip" && d.turn == 1 && d.zoom == 0,
                    "Editing {}, {}, turn {} zoom {}",
                    d.seed_text,
                    d.name,
                    d.turn,
                    d.zoom
                );
                self.tap(w, Escape)?;
            }
            58 => {
                ensure!(c.g.pane == Pane::Title && c.g.desk.is_none() && c.g.shelf == 1);
                self.click(
                    w,
                    c,
                    Action::Desk(crate::chart_house::Cmd::Begin(false)),
                    false,
                )?;
            }
            59 => {
                ensure!(c.g.pane == Pane::Desk);
                for k in [
                    Digit1, Digit9, Digit1, Digit0, Tab, KeyP, KeyI, KeyN, KeyL, Backspace, KeyE,
                ] {
                    self.tap(w, k)?;
                }
            }
            60 => {
                let d = c.g.desk.as_ref().context("No survey")?;
                ensure!(
                    d.seed() == Some(1910) && d.name == "pine" && !d.creative,
                    "Editing {} / {}",
                    d.seed_text,
                    d.name
                );
                if !d.visible {
                    return Ok(false);
                }
                self.click(
                    w,
                    c,
                    Action::Desk(crate::chart_house::Cmd::Rotate(-1)),
                    false,
                )?;
            }
            61 => {
                ensure!(c.g.desk.as_ref().is_some_and(|d| d.turn == 3 && d.visible));
                self.click(w, c, Action::Desk(crate::chart_house::Cmd::Confirm), false)?;
            }
            62 => {
                ensure!(c.g.pane == Pane::Play && c.g.post.is_none());
                self.tap(w, KeyP)?;
            }
            63 => {
                ensure!(c.g.post.is_none() && c.g.toast.contains("roseberry"));
                ensure!(
                    c.g.pane == Pane::Play
                        && !c.g.creative
                        && c.g.world.seed == 1910
                        && c.g.name == "pine"
                        && c.g.keys.down.is_empty()
                );
                ensure!(c.g.pack.slots.iter().all(|s| s.n == 0));
                self.emit(w, KeyW, true)?;
            }
            64 => {
                for _ in 1..23 {
                    c.update(1. / 30.);
                }
                self.emit(w, KeyW, false)?;
            }
            65 => {
                for _ in 1..10 {
                    c.update(1. / 30.);
                }
                let berry =
                    crate::terrain::focus_box(glam::ivec3(2, 16, 0), crate::catalogue::Kind::Bush)
                        .0;
                aim(c, berry);
                self.tap(w, KeyF)?;
            }
            66 => {
                ensure!(c.g.pack.count(Berry) == 3);
                self.tap(w, Digit1)?;
            }
            67 => {
                for _ in 0..90 {
                    c.update(1. / 30.);
                }
                let p = c.g.player.p;
                let candidate =
                    c.g.fauna
                        .iter()
                        .filter(|a| a.style == 0 && !a.resting)
                        .min_by(|a, b| {
                            a.pos
                                .distance_squared(p)
                                .total_cmp(&b.pos.distance_squared(p))
                        })
                        .context("No wild skipper in field")?
                        .pos;
                aim(c, candidate + glam::Vec3::Y * 0.36);
                ensure!(
                    matches!(c.g.offer(), Some(Offer::Meet(_))),
                    "Not in reach: {:?} at {:?}",
                    c.g.offer(),
                    candidate
                );
                self.tap(w, KeyP)?;
            }
            68 => {
                ensure!(
                    c.g.pack.count(Berry) == 2 && c.g.post.is_some_and(|s| s.order == Order::Heel)
                );
                self.chord(w, ShiftLeft, KeyP)?;
            }
            69 => {
                ensure!(c.g.post.is_some_and(|s| s.order == Order::Stay));
                self.chord(w, ShiftLeft, KeyP)?;
            }
            70 => {
                ensure!(
                    c.g.keys.down.is_empty()
                        && c.g.pack.count(Berry) == 2
                        && c.g.post.is_some_and(|s| s.order == Order::Heel)
                );
                // The following isolated control fixture is NOT the earned
                // voyage. Its purpose is testing native press-up boundaries,
                // look, focus and wheel/kit coexistence without a user save.
                c.g = crate::sim::Game::new(crate::terrain::SEED, false);
                c.g.fauna.clear();
                c.g.pack.slots[0] = crate::pack::Stack::new(Reel, 1);
                c.g.pack.slots[1] = crate::pack::Stack::new(Boards, 4);
                aim(c, glam::vec3(0.5, 15.99, 4.5));
                self.tap(w, KeyF)?;
                self.tap(w, BracketRight)?;
                self.tap(w, KeyX)?;
            }
            71 => {
                ensure!(
                    c.g.has_reel()
                        && c.g.spindle.stock() == Ivory
                        && c.g.spindle.len == 4
                        && c.g.spindle.heading == 1,
                    "Reel adjustment"
                );
                self.tap(w, KeyX)?;
                self.tap(w, KeyX)?;
                self.chord(w, ShiftLeft, KeyF)?;
            }
            72 => {
                ensure!(c.g.spindle.heading == 4 && c.g.spindle.stock() == Boards);
                self.tap(w, KeyF)?;
                self.tap(w, KeyF)?;
                self.tap(w, KeyG)?;
            }
            73 => {
                ensure!(c.g.pane == Pane::Journal && c.g.spindle.heading == 1);
                self.tap(w, KeyG)?;
            }
            74 => {
                ensure!(
                    c.g.line_view().is_some_and(|p| p.warning.is_none()),
                    "No valid joinery target {:?}",
                    c.g.line_view()
                );
                self.emit(w, Enter, true)?;
            }
            75 => {
                ensure!(c.g.spindle.held() && c.g.pack.count(Boards) == 4);
                self.tap(w, KeyE)?;
                self.emit(w, Enter, false)?;
            }
            76 => {
                ensure!(c.g.pane == Pane::Pack && !c.g.spindle.held() && c.g.joinery.is_empty());
                self.tap(w, KeyE)?;
            }
            77 => {
                ensure!(c.g.has_reel() && c.g.pack.count(Boards) == 4);
                self.emit(w, Enter, true)?;
            }
            78 => {
                ensure!(c.g.spindle.held() && c.g.joinery.is_empty());
                self.emit(w, Enter, false)?;
            }
            79 => {
                ensure!(c.g.joinery.len() == 1 && c.g.pack.count(Boards) == 0);
                aim(c, glam::vec3(0.5, 16.5, 4.5));
                self.tap(w, Backspace)?;
            }
            80 => {
                ensure!(c.g.joinery.is_empty() && c.g.pack.count(Boards) == 4);
                aim(c, glam::vec3(0.5, 15.99, 4.5));
                self.chart_at(w, c, 640., 360., true)?;
            }
            81 => {
                ensure!(c.g.joinery.len() == 1 && c.g.pack.count(Boards) == 0);
                aim(c, glam::vec3(0.5, 16.5, 4.5));
                self.emit(w, ShiftLeft, true)?;
            }
            82 => {
                ensure!(c.g.recovering() && c.g.line_view().is_some_and(|p| p.warning.is_none()));
                self.chart_at(w, c, 640., 360., true)?;
            }
            83 => {
                ensure!(c.g.joinery.is_empty() && c.g.pack.count(Boards) == 4);
                self.emit(w, ShiftLeft, false)?;
            }
            84 => {
                ensure!(
                    c.g.keys.down.is_empty()
                        && !c.g.spindle.held()
                        && c.g.world.get(glam::ivec3(3, 16, 4)) == crate::catalogue::Kind::Air
                );
                // A second isolated control fixture. No earned/story claims:
                // the separate First Light voyage does its own construction.
                c.g = crate::sim::Game::new(crate::terrain::SEED, false);
                c.g.fauna.clear();
                use crate::catalogue::Kind::{Bunk, Lamp};
                for (p, b) in [
                    (glam::ivec3(0, 16, 4), Bunk),
                    (glam::ivec3(-1, 16, 4), Lamp),
                    (glam::ivec3(0, 18, 4), Boards),
                    (glam::ivec3(0, 18, 5), Boards),
                ] {
                    ensure!(c.g.world.edit(p, b));
                }
                aim(c, glam::vec3(0.5, 16.5, 4.5));
                self.tap(w, KeyF)?;
            }
            85 => {
                ensure!(
                    c.g.proposed_berth().is_some_and(|(_, s)| s.good()),
                    "Ready: {:?}",
                    c.g.proposed_berth()
                );
                self.click(w, c, Action::Watch(Cmd::Moor), false)?;
            }
            86 => {
                ensure!(
                    c.g.berth.is_some_and(|b| b.feet() == glam::ivec3(0, 16, 5))
                        && c.g.pane == Pane::Play
                );
                self.tap(w, KeyF)?;
            }
            87 => {
                ensure!(c.g.marked_here() && c.g.pane == Pane::Watch);
                self.before = c.g.clock;
                self.tap(w, KeyN)?;
            }
            88 => {
                ensure!(c.g.watch.turn == Some(Cmd::Dusk));
                for _ in 0..55 {
                    c.update(1. / 30.);
                }
                ensure!(c.g.watch_clock() != self.before && c.g.clock == self.before);
                self.tap(w, Escape)?;
            }
            89 => {
                ensure!(
                    c.g.pane == Pane::Play
                        && c.g.berth.is_some()
                        && (c.g.clock - self.before).abs() < 0.002
                );
                self.tap(w, KeyF)?;
            }
            90 => {
                self.click(w, c, Action::Watch(Cmd::Dawn), false)?;
            }
            91 => {
                ensure!(c.g.watch.turn == Some(Cmd::Dawn));
                for _ in 0..185 {
                    c.update(1. / 30.);
                }
                ensure!(c.g.pane == Pane::Play && (0.27..0.272).contains(&c.g.clock));
                self.tap(w, KeyF)?;
            }
            92 => {
                ensure!(c.g.pane == Pane::Watch && c.g.marked_here());
                self.tap(w, Backspace)?;
            }
            93 => {
                ensure!(c.g.pane == Pane::Play && c.g.keys.down.is_empty() && c.g.berth.is_none());
                // Separate real-input layout fixture. The film below uses
                // earned timber; here we test an exact three-log budget.
                c.g = crate::sim::Game::new(crate::terrain::SEED, false);
                c.g.pack.slots[9] = crate::pack::Stack::new(crate::catalogue::Kind::Cedar, 3);
                self.tap(w, KeyE)?;
            }
            94 => {
                ensure!(c.g.pane == Pane::Pack);
                self.tap(w, Tab)?;
                self.chord(w, ControlLeft, Enter)?;
            }
            95 => {
                ensure!(c.g.pack.hand.n == 2 && c.g.pack.slots[9].n == 1);
                // Lower right personal well at a measured 720p coordinate.
                self.tray_at(w, c, 757., 246., true)?;
            }
            96 => {
                ensure!(
                    c.g.pack.grid[4].n == 1
                        && c.g.pack.hand.n == 1
                        && c.g.pack.product() == Some(0)
                );
                self.tray_at(w, c, 874., 216., false)?;
            }
            97 => {
                ensure!(
                    c.g.pack.hand.n == 1
                        && c.g.pack.grid[4].n == 1
                        && c.g.pack.count(Boards) == 0
                        && c.g.toast.contains("hand")
                );
                self.click(w, c, Action::Slot(9), false)?;
            }
            98 => {
                ensure!(c.g.pack.hand.empty() && c.g.pack.slots[9].n == 2);
                self.tray_at(w, c, 874., 216., false)?;
            }
            99 => {
                ensure!(
                    c.g.pack.hand.n == 4
                        && c.g.pack.hand.kind == Boards
                        && c.g.pack.product().is_none()
                );
                self.click(w, c, Action::Slot(10), false)?;
            }
            100 => {
                ensure!(c.g.pack.hand.empty() && c.g.pack.slots[10].n == 4);
                self.tap(w, Tab)?;
                self.tap(w, ArrowRight)?;
                self.tap(w, Digit9)?;
                self.tap(w, KeyT)?;
            }
            101 => {
                ensure!(c.g.pack.slots[8].n == 4 && c.g.pack.slots[10].empty());
                self.click(w, c, Action::Craft(0), true)?;
            }
            102 => {
                ensure!(c.g.pack.grid[0].n == 1 && c.g.pack.slots[9].n == 1);
                self.click(w, c, Action::ClearTable, false)?;
            }
            103 => {
                ensure!(
                    c.g.pack.product().is_none()
                        && c.g.pack.count(crate::catalogue::Kind::Cedar) == 2
                        && c.g.pack.count(Boards) == 4
                );
                self.tap(w, KeyE)?;
                self.tap(w, Digit9)?;
            }
            104 => {
                ensure!(
                    c.g.pane == Pane::Play
                        && c.g.pack.active() == crate::pack::Stack::new(Boards, 4)
                );
                // Interact with an actual coffer, not a crafted UI action.
                let bin = glam::ivec3(0, 16, 3);
                ensure!(c.g.world.edit(bin, crate::catalogue::Kind::Store));
                aim(c, bin.as_vec3() + glam::Vec3::splat(0.5));
                self.chart_at(w, c, 640., 360., true)?;
            }
            105 => {
                ensure!(c.g.pane == Pane::Storage && c.g.pack.count(Boards) == 4);
                self.click(w, c, Action::Slot(8), true)?;
            }
            106 => {
                ensure!(c.g.pack.hand.n == 2);
                self.click(w, c, Action::Slot(crate::pack::CAPACITY + 26), false)?;
            }
            107 => {
                ensure!(
                    c.g.pack.hand.empty()
                        && c.g.pack.count(Boards) == 2
                        && c.g.lockers[&c.g.locker.unwrap()][26].n == 2
                );
                self.tap(w, KeyE)?;
            }
            108 => {
                ensure!(c.g.pane == Pane::Play && c.g.pack.count(Boards) == 2);
                self.before = c.g.player.yaw;
                c.g.look(43., 0.);
                ensure!((c.g.player.yaw - self.before).abs() > 0.05);
                aim(c, glam::vec3(0.5, 15.99, 4.5));
                self.chart_at(w, c, 640., 360., true)?;
            }
            109 => {
                ensure!(c.g.pane == Pane::Play && c.g.keys.down.is_empty() && c.g.berth.is_none());
                ensure!(
                    c.g.world.get(glam::ivec3(0, 16, 4)) == Boards && c.g.pack.count(Boards) == 1
                );
                // New, separate budget for fitting, casting off and returning
                // to play. No state intervention after the opening key.
                c.g = crate::sim::Game::new(crate::terrain::SEED, false);
                c.g.pack.slots[1] = Stack::new(Pick, 1);
                c.g.pack.slots[2] = Stack::new(Oilcap, 1);
                c.g.pack.slots[3] = Stack::new(Berry, 3);
                self.tap(w, Digit2)?;
                self.tap(w, KeyE)?;
            }
            110 => {
                ensure!(c.g.pane == Pane::Pack && c.g.pack.active().kind == Pick);
                self.tray_at(w, c, 520., 582., false)?;
            }
            111 => {
                ensure!(c.g.pack.hand.kind == Oilcap);
                self.tray_at(w, c, 400., 318., false)?;
            }
            112 => {
                ensure!(c.g.pack.hand.kind == Oilcap && c.g.pack.gear[3].empty());
                self.tray_at(w, c, 400., 138., false)?;
            }
            113 => {
                ensure!(
                    c.g.pack.hand.empty()
                        && c.g.pack.gear[0].kind == Oilcap
                        && c.g.pack.protection() == 2
                );
                self.tray_at(w, c, 580., 582., false)?;
            }
            114 => {
                ensure!(c.g.pack.hand == Stack::new(Berry, 3));
                self.tray_at(w, c, 304., 210., true)?;
            }
            115 => {
                ensure!(
                    c.g.pack.hand == Stack::new(Berry, 2)
                        && c.g.drops.iter().any(|d| d.stack == Stack::new(Berry, 1))
                );
                self.tray_at(w, c, 634., 318., false)?;
            }
            116 => {
                ensure!(c.g.pack.hand.empty() && c.g.pack.gear[4] == Stack::new(Berry, 2));
                self.tap(w, KeyE)?;
                self.tap(w, KeyX)?;
            }
            _ => {
                ensure!(c.g.pane == Pane::Play && c.g.keys.down.is_empty() && c.g.pack.fitted());
                ensure!(c.g.pack.active() == Stack::new(Berry, 2) && c.g.pack.gear[4].kind == Pick);
                ensure!(
                    c.g.pack.gear[0].kind == Oilcap
                        && c.g.drops.iter().any(|d| d.stack == Stack::new(Berry, 1))
                );
                c.r.wait()?;
                println!(
                    "AppKit → winit: {} key, {} mouse-button events through {} phases; shelf, move, kit, split, deposit, gather, quick transfer, page, recipe failure, successful craft, library, left pick + drop, right split + deposit, left share, right paint, chart row + marker + bare square + right-clear + overlap + keyboard pin, plans + empty survey + field notes + return, atlas query + alternative + pin + ingredient + previous + kit + resume + unpin, almanac + blocked departure + pointer resume, pause, title, workshop seed + name + cancel, expedition seed + name + backspace + rotate + measured create, empty kit cannot recruit a skipper, earned F harvest + P gift + Shift-P wait/call passed; separate joinery fixture: F/Shift-F, ] and X, contextual guide, Enter down interrupted by kit, Enter/release + Backspace and right-click + Shift-right paid return passed; separate berth fixture: F, pointer mark, N preview + Escape, pointer dawn and Backspace clear passed; separate field kit fixture: Ctrl+Enter split, fixed-pixel one-unit well, rejected then funded output, ninth-pocket digit transfer, recipe fill and clear, ninth-slot select, RMB open, coffer last cell split transfer, resume, look and placement passed; separate fixed-pixel outfit fixture: rejected feet, accepted cap, outside-one, off-hand and X swap passed; scripted relative look; hidden window, no display test.",
                    self.count,
                    self.mouse_count,
                    self.phase + 1
                );
                return Ok(true);
            }
        }
        self.phase += 1;
        Ok(false)
    }
}
