//! The recovery's own lock screen and the always-on clock behind it: the
//! panel locks as it goes off, the pages wait behind a blurred view of
//! themselves until the slide is made and any code is typed, and, with the
//! always-on clock on, a dark panel keeps showing the time, the day and the
//! battery instead of nothing at all.

use super::*;

impl App {
    /// The light the always-on clock sits at, or none with the clock turned
    /// off: the dark panel then goes off as it always did.
    pub(super) fn aod_level(&self) -> Option<f32> {
        self.state.aod.then_some(AOD_LEVEL)
    }

    /// The day the always-on clock shows under its time, as
    /// [`fmt::aod_date`](crate::fmt::aod_date) wrote it.
    pub fn set_day(&mut self, day: String) {
        if self.aod_day != day {
            self.aod_day = day;
            if !self.display_on {
                self.dirty = true;
            }
        }
    }

    /// Whether the lock screen stands between the finger and the pages.
    pub fn locked(&self) -> bool {
        self.locked
    }

    /// Lock the panel now, as going off does, for a page that wants to show
    /// the lock screen without waiting for the screen-off time. It is the
    /// panel that locks, not the setting: what the settings page keeps is
    /// left as it is.
    pub fn lock_now(&mut self, now: u64) {
        self.lock_put();
        self.dirty = true;
        self.stir(now);
    }

    /// The lock screen put back to how it is first met: the slide at its
    /// foot, nothing typed, no words said, and the page under it to be
    /// drawn again for what is seen through it.
    pub(super) fn lock_put(&mut self) {
        self.locked = true;
        self.pulled = 0.0;
        self.lock_from = None;
        self.lock_typed.clear();
        self.lock_wrong = None;
        self.lock_pressed = None;
        self.lock_asking = false;
        self.lock_backdrop = None;
        self.lock_words_set = false;
    }

    /// A tap of the motor, where the settings have it on.
    pub(super) fn buzz(&self) -> Vec<Effect> {
        if self.state.vibrate {
            vec![Effect::Haptic]
        } else {
            Vec::new()
        }
    }

    /// What a finger on the lock screen does: pull the slide up, and once a
    /// code is set and the slide is made, type it on the keypad.
    pub(super) fn lock_touch(&mut self, ev: Touch, now: u64) -> Vec<Effect> {
        self.stir(now);
        match ev {
            Touch::Down(_, x, y) if self.lock_asking => {
                let t = self.theme();
                let top = t.m.h as f32 - widgets::keypad_height(&t);
                let key = widgets::keypad_rects(&t, top).into_iter().find(|(rect, _)| rect.contains(x, y)).map(|(_, cap)| cap);
                if let Some(cap) = key {
                    self.lock_pressed = Some(cap);
                    self.dirty = true;
                }
                Vec::new()
            }
            Touch::Down(_, _, y) => {
                self.lock_from = Some(y);
                self.pulled = 0.0;
                Vec::new()
            }
            Touch::Move(_, _, y) => {
                if let Some(from) = self.lock_from {
                    let span = self.theme().m.dp(LOCK_PULL_DP).max(1.0);
                    let pulled = ((from - y) / span).clamp(0.0, 1.0);
                    if (pulled - self.pulled).abs() > f32::EPSILON {
                        self.pulled = pulled;
                        self.dirty = true;
                    }
                }
                Vec::new()
            }
            Touch::Up(_) if self.lock_asking => {
                let pressed = self.lock_pressed.take();
                self.dirty = true;
                match pressed {
                    Some(cap) => self.lock_key(cap),
                    None => Vec::new(),
                }
            }
            Touch::Up(_) => {
                let pulled = std::mem::take(&mut self.pulled);
                let pulled_up = self.lock_from.take().is_some_and(|_| pulled >= LOCK_SLID);
                self.dirty = true;
                if !pulled_up {
                    return Vec::new();
                }
                let fx = self.buzz();
                // A code set is asked for after the slide, as on a phone,
                // where the slide brings up the keypad rather than opening
                // the page; without one the slide is the whole way in.
                if self.state.lock_code.is_empty() {
                    self.unlock_panel(now);
                } else {
                    self.ask_code(now);
                }
                fx
            }
        }
    }

    /// A boot into the pages starts behind the lock, so a code kept from
    /// the starts before is not something a restart walks past. Special
    /// work (fastboot, sideload, a wipe) is not held up by it; the runtime
    /// asks for this only where a person is coming in.
    pub fn lock_on_boot(&mut self, now: u64) {
        if self.state.lock && !self.keys {
            self.lock_put();
            self.boot_lock = true;
            self.dirty = true;
            self.stir(now);
        }
    }

    /// The slide made on a lock screen with a code: the keypad comes up in
    /// its place, with nothing typed yet.
    fn ask_code(&mut self, now: u64) {
        self.lock_asking = true;
        self.pulled = 0.0;
        self.lock_from = None;
        self.lock_typed.clear();
        self.lock_wrong = None;
        self.lock_pressed = None;
        self.dirty = true;
        self.stir(now);
    }

    /// A key of the lock screen's keypad: a digit typed, one erased, or the
    /// code given to be checked. Every key answers with a tap of the motor,
    /// as the phone's own keypad does — even one that changes nothing, such
    /// as a ninth digit or an erase with nothing typed.
    pub fn lock_key(&mut self, cap: Cap) -> Vec<Effect> {
        let mut fx = self.buzz();
        match cap {
            Cap::Char(ch) => {
                if self.lock_typed.chars().count() < CODE_MAX {
                    self.lock_typed.push(ch);
                    self.lock_wrong = None;
                    self.dirty = true;
                }
            }
            Cap::Backspace => {
                if self.lock_typed.pop().is_some() {
                    self.lock_wrong = None;
                } else {
                    // Nothing to erase: the key is a way back to the slide,
                    // as the hardware back key is on this page.
                    self.lock_asking = false;
                    self.lock_wrong = None;
                    self.lock_pressed = None;
                }
                self.dirty = true;
            }
            Cap::Enter => {
                let typed = std::mem::take(&mut self.lock_typed);
                self.dirty = true;
                if typed.chars().count() >= CODE_MIN {
                    fx.push(Effect::CheckCode { recorded: self.state.lock_code.clone(), typed });
                } else {
                    self.lock_typed = typed;
                }
            }
            _ => {}
        }
        fx
    }

    /// The runtime checked what was typed against the code kept: the panel
    /// opens for the right one, and says so for a wrong one.
    pub fn code_checked(&mut self, right: bool, now: u64) {
        if right {
            self.unlock_panel(now);
        } else {
            self.lock_typed.clear();
            self.lock_wrong = Some(now);
            self.dirty = true;
        }
    }

    /// Open the lock screen: the page under it takes the finger again.
    fn unlock_panel(&mut self, now: u64) {
        self.locked = false;
        self.boot_lock = false;
        self.pulled = 0.0;
        self.lock_from = None;
        self.lock_typed.clear();
        self.lock_wrong = None;
        self.lock_pressed = None;
        self.lock_asking = false;
        self.lock_backdrop = None;
        self.lock_words_set = false;
        self.dirty = true;
        self.stir(now);
        self.refresh();
    }

    /// The runtime kept the code typed on the code page, or could not: the
    /// lock screen is opened with it from now on.
    pub fn code_saved(&mut self, hashed: Result<String, String>, now: u64) {
        match hashed {
            Ok(hashed) => {
                self.state.lock_code = hashed;
                let said = self.state.lang.pick(texts::lock::CODE_SAVED);
                self.say(said, now);
                self.back(now);
            }
            Err(why) => self.say(&why, now),
        }
        self.refresh();
    }

    /// Forget the code, so a slide alone opens the lock screen.
    pub fn forget_code(&mut self, now: u64) {
        self.state.lock_code.clear();
        self.lock_typed.clear();
        let said = self.state.lang.pick(texts::lock::CODE_FORGOTTEN);
        self.say(said, now);
        self.refresh();
    }

    /// A key of the code page's keypad: a digit typed, one erased, or an
    /// entry given over to the second, which saves the code once both are
    /// the same.
    pub(super) fn code_typed(&mut self, cap: Cap) -> Vec<Effect> {
        let l = self.state.lang;
        let too_short = l.pick(texts::lock::TOO_SHORT);
        let differs = l.pick(texts::lock::DIFFERS);
        let mut save = None;
        if let Some(entry) = self.state.code_entry.as_mut() {
            match cap {
                Cap::Char(ch) if ch.is_ascii_digit() => {
                    if entry.typed.chars().count() < CODE_MAX {
                        entry.typed.push(ch);
                        entry.error = None;
                    }
                }
                Cap::Backspace => {
                    entry.typed.pop();
                    entry.error = None;
                }
                Cap::Enter => {
                    let typed = std::mem::take(&mut entry.typed);
                    if typed.chars().count() < CODE_MIN {
                        entry.typed = typed;
                        entry.error = Some(too_short);
                    } else {
                        match entry.first.clone() {
                            None => {
                                entry.first = Some(typed);
                                entry.error = None;
                            }
                            Some(first) if first == typed => save = Some(typed),
                            Some(_) => {
                                entry.first = None;
                                entry.error = Some(differs);
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        self.refresh();
        save.map(|code| vec![Effect::SaveCode(code)]).unwrap_or_default()
    }

    /// Whether the pane under the lock screen is a dark one, and so takes
    /// the light words rather than the dark — or, where the settings hold
    /// one colour, whether that colour is the light one.
    pub(super) fn words_for(&self, luma: f32) -> bool {
        match self.state.lock_ink {
            LOCK_INK_LIGHT => false,
            LOCK_INK_DARK => true,
            _ => luma < LOCK_LIGHT,
        }
    }

    /// A page that keeps moving under the lock screen is frosted again on
    /// every frame; a still one keeps the pane it was locked with.
    pub(super) fn live_backdrop(&self) -> bool {
        self.glowing()
    }

    /// When the always-on clock's hint or the words a wrong code is met
    /// with should go: the lock screen's own deadlines.
    pub(super) fn screen_lock_deadline(&self, now: u64) -> Option<u64> {
        // Asleep with the always-on clock up, the frame turns over once more
        // as the hint at waking goes.
        let hint = self
            .aod_since
            .filter(|_| !self.display_on && self.state.aod)
            .map(|since| since + AOD_HINT_MS)
            .filter(|&at| at > now);
        // The words a wrong code is met with go on their own too.
        let wrong = self.lock_wrong.filter(|_| self.locked).map(|at| at + LOCK_WRONG_MS).filter(|&at| at > now);
        [hint, wrong].into_iter().flatten().min()
    }

    /// Whether the panel is dark with the always-on clock up.
    pub(super) fn aod_showing(&self, now: u64) -> bool {
        !self.display_on && self.state.aod && self.curtain.level(now) <= 0.0
    }

    /// The always-on clock the sleeping panel shows: the time, the day under
    /// it, the battery, and for a moment how to wake the panel, on the black
    /// an OLED shows as nothing at all.
    pub(super) fn compose_aod(&mut self, out: &mut Canvas, f: &Fonts, info: &DeviceInfo, clock: &str, now: u64) {
        let t = self.theme();
        let m = &t.m;
        out.clear(Rgba::rgb(0, 0, 0));
        // The clock steps to another spot each minute, so the panel shows
        // nothing in the same place for long.
        let (dx, dy) = AOD_SPOTS[(now / 60_000 % AOD_SPOTS.len() as u64) as usize];
        let cx = out.w as f32 / 2.0 + m.dp(dx);
        let cy = out.h as f32 * 0.46 + m.dp(dy);
        out.text_center(&f.title, clock, cx, cy, m.dp(104.0), AOD_INK);
        if !self.aod_day.is_empty() {
            out.text_center(&f.body, &self.aod_day, cx, cy + m.dp(86.0), m.dp(17.0), AOD_DIM);
        }
        if let Some(battery) = &info.battery {
            // The same reading the lock screen gives, a step under the day:
            // the battery and its level in the blue this clock keeps — or
            // in the bar's green and red, and with the bolt, once the
            // battery has something to say that a colour says better.
            let plugged = battery.charging();
            if self.state.lock_battery {
                self.compose_battery(out, &t, f, battery.level, plugged, (cx, cy + m.dp(126.0)));
            } else {
                let level = format!("{}%", battery.level);
                let ink = Self::battery_ink(battery.level, plugged);
                out.text_center(&f.label, &level, cx, cy + m.dp(126.0), m.dp(14.0), ink);
            }
        }
        // For a moment after the screen goes off, the clock says how to
        // bring the pages back.
        if self.aod_since.is_some_and(|since| now < since + AOD_HINT_MS) {
            let hint = self.state.lang.pick(texts::lock::TOUCH_WAKE);
            let cx = out.w as f32 / 2.0;
            out.text_center(&f.label, hint, cx, out.h as f32 - m.dp(110.0), m.dp(14.0), AOD_FAINT);
        }
    }

    /// The ink the lock screen writes in: light over a dark pane, dark over
    /// a light one.
    fn lock_ink(&self) -> Rgba {
        if self.lock_dark { LOCK_INK } else { LOCK_MARK }
    }

    /// The same, gone quiet, for the day under the clock and the arrow.
    fn lock_dim(&self) -> Rgba {
        if self.lock_dark { LOCK_DIM } else { LOCK_MARK_DIM }
    }

    /// The lock screen: the time over the page it covers, seen through a
    /// blur, and under it the slide that brings up the pages, or the keypad
    /// the code is typed on once the slide has been made. Its inks go light
    /// or dark with the pane under them, so nothing is laid over the page to
    /// make room for the words.
    pub(super) fn compose_lock(&mut self, out: &mut Canvas, f: &Fonts, info: &DeviceInfo, clock: &str, now: u64, over_glass: bool) {
        let dark = Theme::dark(self.w, self.h, self.px_per_dp);
        let m = dark.m;
        let cx = out.w as f32 / 2.0;
        // A page that keeps moving has just been frosted straight onto this
        // very canvas; a still one is laid from the pane it was locked with.
        if !over_glass {
            match &self.lock_backdrop {
                Some(seen) => out.lay(seen, 0, 0, 1.0),
                None => out.clear(Rgba::rgb(0, 0, 0)),
            }
        }
        // With a keypad under it the clock stands higher, above the dots.
        let cy = out.h as f32 * if self.lock_asking { 0.20 } else { 0.26 };
        let ink = self.lock_ink();
        out.text_center(&f.title, clock, cx, cy, m.dp(96.0), ink);
        if !self.aod_day.is_empty() {
            out.text_center(&f.body, &self.aod_day, cx, cy + m.dp(74.0), m.dp(17.0), ink.with_alpha(0xB4));
        }
        if let Some(battery) = info.battery.as_ref() {
            // The battery and its level stand together under the day: the
            // battery to the left of the figures, the two centred as one
            // line, so the reading is the battery's own rather than a
            // number that could be anything.
            let plugged = battery.charging();
            if self.state.lock_battery {
                self.compose_battery(out, &dark, f, battery.level, plugged, (cx, cy + m.dp(112.0)));
            } else {
                let level = format!("{}%", battery.level);
                let ink = Self::battery_ink(battery.level, plugged);
                out.text_center(&f.label, &level, cx, cy + m.dp(112.0), m.dp(14.0), ink);
            }
        }
        if self.lock_asking {
            self.compose_lock_code(out, f, &dark, cx, now);
        } else {
            self.compose_lock_slide(out, f, &dark, cx);
        }
    }

    /// The battery and the level it holds, standing round `at`: the battery
    /// to the left, the level's figures after it, the two read as one line
    /// and centred on it. The lock screen and the always-on clock show the
    /// same reading, so they draw it with the same hand and the same three
    /// colours — only where it stands differs.
    fn compose_battery(&self, out: &mut Canvas, t: &Theme, f: &Fonts, level: u8, plugged: bool, at: (f32, f32)) {
        let m = &t.m;
        let (cx, cy) = at;
        let ink = Self::battery_ink(level, plugged);
        let (bw, nw) = (m.dp(LOCK_BATTERY_W_DP), m.dp(LOCK_BATTERY_NUB_DP.0));
        let text = format!("{level}%");
        let px = m.dp(14.0);
        let gap = m.dp(LOCK_BATTERY_GAP_DP);
        let tw = out.text_width(&f.label, &text, px);
        // The two stand as one line: the battery's body, its cap, the room
        // between, and the figures, all centred on `cx`.
        let left = cx - (bw + nw + gap + tw) / 2.0;
        self.battery_body(out, t, level, plugged, ink, (left + (bw + nw) / 2.0, cy));
        out.text_center(&f.label, &text, left + bw + nw + gap + tw / 2.0, cy, px, ink);
    }

    /// The colour a battery and its figures take, as the stock bar takes it:
    /// the red it warns with once the level is low and no charger is, the
    /// green it fills while a charger is on, and otherwise the clock's blue —
    /// the same blue on the lock screen as on the always-on clock, so the
    /// reading is one thing wherever it is read, and the glass behind it
    /// changes nothing about it.
    fn battery_ink(level: u8, plugged: bool) -> Rgba {
        if !plugged && level < LOCK_BATTERY_LOW_LEVEL {
            LOCK_BATTERY_LOW
        } else if plugged {
            LOCK_BATTERY_GREEN
        } else {
            AOD_BLUE
        }
    }

    /// The battery `level` full, centred on `at`: its body, the inside
    /// filled as far as the level reaches, the cap past it, and, with a
    /// charger on, the bolt inside that says the level is climbing.
    fn battery_body(&self, out: &mut Canvas, t: &Theme, level: u8, plugged: bool, ink: Rgba, at: (f32, f32)) {
        let m = &t.m;
        let (cx, cy) = at;
        let (bw, bh) = (m.dp(LOCK_BATTERY_W_DP), m.dp(LOCK_BATTERY_H_DP));
        let (nw, nh) = (m.dp(LOCK_BATTERY_NUB_DP.0), m.dp(LOCK_BATTERY_NUB_DP.1));
        let (stroke, pad) = (m.dp(LOCK_BATTERY_STROKE_DP), m.dp(LOCK_BATTERY_PAD_DP));
        let left = cx - (bw + nw) / 2.0;
        let (top, r) = (cy - bh / 2.0, m.dp(3.2));
        // One shape in the colour the figures keep, so the two are read as
        // one reading: the inside filled as far as the level reaches, the
        // empty part a trace of the same colour, and a line round it all.
        // With a charger on, the empty part is filled in a little more
        // solidly: the bolt stands on it as well as on the fill, and a
        // yellow bolt needs something to stand on that is not the pane.
        let (rim, trail) = if plugged {
            (ink.with_alpha(0xC0), ink.with_alpha(0x52))
        } else {
            (ink.with_alpha(0xAA), ink.with_alpha(0x30))
        };
        out.fill_round_rect(left, top, bw, bh, r, trail);
        let room = (bw - pad * 2.0) * level.min(100) as f32 / 100.0;
        if room > 0.5 {
            out.fill_round_rect(left + pad, top + pad, room, bh - pad * 2.0, (r - pad).max(m.dp(1.2)), ink);
        }
        out.stroke_round_rect(left, top, bw, bh, r, stroke, rim);
        // The cap sits past the body, half a line into it so the two meet.
        out.fill_round_rect(left + bw - stroke * 0.6, cy - nh / 2.0, nw + stroke * 0.6, nh, m.dp(1.2), rim);
        // The bolt is not cut out of the fill: it keeps one colour of its
        // own, so the reading says three things at once — how much is left,
        // whether it is filling, and whether the level is worth a word.
        if plugged {
            // On the body's middle rather than the whole shape's: the cap
            // would push it towards the right of what the eye reads as the
            // battery.
            let (w, h) = (m.dp(LOCK_BOLT_W_DP), m.dp(LOCK_BOLT_H_DP));
            let (x, y) = (left + bw / 2.0 - w / 2.0, cy - h / 2.0);
            let at = |(u, v): (f32, f32)| (x + u * w, y + v * h);
            out.fill_convex(&LOCK_BOLT_TOP.map(at), LOCK_BOLT_YELLOW);
            out.fill_convex(&LOCK_BOLT_FOOT.map(at), LOCK_BOLT_YELLOW);
        }
    }

    /// The slide that opens a lock screen with no code: a track up the
    /// middle of the panel's foot, its knob travelling with the finger.
    fn compose_lock_slide(&self, out: &mut Canvas, f: &Fonts, t: &Theme, cx: f32) {
        let m = &t.m;
        let h = out.h as f32;
        let (track_w, track_h) = (m.dp(56.0), m.dp(168.0));
        let track = Rect::new(cx - track_w / 2.0, h - m.dp(96.0) - track_h, track_w, track_h);
        // What is under it shows through the track, as it does on a phone's
        // own lock screen: the shape is the panel's, not a colour of its own,
        // so it is drawn in whichever of the two inks the pane takes.
        let (ink, quiet) = (self.lock_ink(), self.lock_dim());
        out.fill_round_rect(track.x, track.y, track.w, track.h, track_w / 2.0, Rgba::rgb(0x00, 0x00, 0x00).with_alpha(0x18));
        // A pane keeps an edge where it is cut: a line of light along the
        // groove is what tells the eye it is a groove rather than a smudge.
        out.stroke_round_rect(track.x, track.y, track.w, track.h, track_w / 2.0, m.dp(1.0), Rgba::rgb(0xFF, 0xFF, 0xFF).with_alpha(0x38));
        // An arrow at the top of the track brightens as the pull nears its
        // end, as the page's own swipe cue does.
        let arrow = crate::color::mix(quiet, ink, self.pulled);
        let (ax, ay) = (cx, track.y + m.dp(22.0));
        let s = m.dp(7.0);
        out.line(ax - s, ay + s * 0.4, ax, ay - s * 0.6, m.dp(2.0), arrow);
        out.line(ax, ay - s * 0.6, ax + s, ay + s * 0.4, m.dp(2.0), arrow);
        let knob_r = m.dp(24.0);
        let travel = track.h - knob_r * 2.0 - m.dp(8.0);
        let knob_cy = track.y + track.h - knob_r - m.dp(4.0) - self.pulled * travel;
        // The knob sits over the pane rather than on it: a soft shadow
        // under it keeps it off the page it is seen through.
        out.shadow_round_rect(cx - knob_r, knob_cy - knob_r, knob_r * 2.0, knob_r * 2.0, knob_r, m.dp(9.0), Rgba::rgb(0, 0, 0).with_alpha(0x55));
        out.fill_circle(cx, knob_cy, knob_r, Rgba::rgb(0xF6, 0xF6, 0xF6));
        // The words stand above the track until the finger carries it up.
        if self.pulled < 0.05 {
            let hint = self.state.lang.pick(texts::lock::SWIPE_UP);
            out.text_center(&f.label, hint, cx, track.y - m.dp(24.0), m.dp(14.0), ink.with_alpha(0xC8));
        }
    }

    /// The keypad a lock screen with a code is opened on, the dots of what
    /// has been typed above it, and the words a wrong code is met with.
    fn compose_lock_code(&mut self, out: &mut Canvas, f: &Fonts, t: &Theme, cx: f32, now: u64) {
        let m = &t.m;
        let l = self.state.lang;
        // The keys are panes of their own rather than cards: the page shows
        // through them, as a phone's own keypad lies over its wallpaper.
        // Over a dark page they are dark glass with light digits; over a
        // light one they are white glass with dark digits, and a shade under
        // each of them lifts it off the page it lies on.
        let mut glass = *t;
        let top = out.h as f32 - widgets::keypad_height(t);
        if self.lock_dark {
            glass.pal.card = Rgba::rgb(0x00, 0x00, 0x00).with_alpha(0x66);
        } else {
            glass.pal.card = Rgba::rgb(0xFF, 0xFF, 0xFF).with_alpha(0x86);
            glass.pal.text = LOCK_MARK;
            // Every key gets the same shade: the twelve are one set of keys,
            // whatever colour the one on the right is given.
            for (r, _) in widgets::keypad_rects(t, top) {
                out.shadow_round_rect(r.x, r.y, r.w, r.h, r.w / 2.0, m.dp(7.0), Rgba::rgb(0, 0, 0).with_alpha(LOCK_KEY_SHADE));
            }
        }
        // The dots and the keys that carry words keep the blue of the page
        // that asks for a decryption, not the ink of the glass: a code is
        // the same code wherever it is typed.
        glass.pal.accent = self.theme().pal.accent;
        // With nothing typed that key is a way back to the slide; once a
        // digit is down it erases, as the phone's own keypad does.
        let back = if self.lock_typed.is_empty() { l.pick(texts::lock::BACK) } else { l.pick(texts::keyboard::DELETE) };
        // The very same key as the digit beside it, with only its face
        // coloured: nothing else about its shape or shade changes.
        let enter_face = Some((glass.pal.accent, Rgba::rgb(255, 255, 255)));
        widgets::keypad(out, &glass, f, top, self.lock_pressed.as_slice(), l.pick(texts::lock::UNLOCK), back, enter_face);
        let dots_cy = top - m.dp(52.0);
        widgets::code_dots(out, &glass, cx, dots_cy, self.lock_typed.chars().count());
        // One line over the dots: what this keypad is for, or the words a
        // wrong code is met with. They take turns, so neither overlaps.
        let wrong = self.lock_wrong.is_some_and(|at| now < at + LOCK_WRONG_MS);
        let (text, ink) = if wrong {
            (l.pick(texts::lock::WRONG_CODE), Rgba::rgb(0xE0, 0x5A, 0x4E))
        } else {
            (l.pick(texts::lock::ENTER_CODE), self.lock_dim())
        };
        out.text_center(&f.body, text, cx, dots_cy - m.dp(46.0), m.dp(15.0), ink);
    }
}
