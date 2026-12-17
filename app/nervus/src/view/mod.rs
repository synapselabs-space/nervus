//! The window: layout, pages, clicks and movement. Everything is in logical pixels.

mod discord;
mod history;
mod mouse;
mod network;
mod overview;
mod parts;
mod ranking;
mod reports;
mod settings;
mod setup;
mod speed;

use crate::gfx::*;
use crate::motion::Motion;
use crate::splash;
use crate::state::{Options, Snapshot, report};
use crate::store::Entry;
use crate::update::Update;
use crate::waves::{Area, Waves, cross_fade};
use nervus_core::{Limits, LinkKind, Method, Status};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const FOOT: f32 = 51.0;
const GAP: f32 = 14.0;
/// How quickly things move, see `Motion`.
const QUICK: f32 = 30.0;
const SOFT: f32 = 20.0;
/// Part of a page change in which the old page disappears.
const LEAVES: f32 = 0.3;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Page {
    Overview,
    Network,
    Speed,
    History,
    Reports,
    Apps,
    Keyboard,
    Mouse,
    Settings,
    /// Belongs to the settings.
    Discord,
    /// The very first start, without the rail.
    Setup,
}

/// The rail. Settings stand apart from the rest.
const PAGES: [(Page, u16); 9] = [
    (Page::Overview, 0xE80F),
    (Page::Network, 0xE839),
    (Page::Speed, 0xEC4A),
    (Page::History, 0xE81C),
    (Page::Reports, 0xE9F9),
    (Page::Apps, 0xE71D),
    (Page::Keyboard, 0xE765),
    (Page::Mouse, 0xE962),
    (Page::Settings, 0xE713),
];

#[derive(Clone, Copy, PartialEq)]
enum Switch {
    Games,
    Apps,
    Keys,
    Mouse,
    Alerts,
    Discord,
    Autostart,
    CardTimer,
    CardButton,
    Updates,
}

impl Switch {
    fn is_on(self, s: &Snapshot) -> bool {
        if self == Switch::Autostart { s.autostart } else { *self.place(&mut s.options.clone()) }
    }

    fn place(self, o: &mut Options) -> &mut bool {
        match self {
            Switch::Games => &mut o.games,
            Switch::Apps => &mut o.apps,
            Switch::Keys => &mut o.keys,
            Switch::Mouse => &mut o.mouse,
            Switch::Alerts | Switch::Autostart => &mut o.alerts,
            Switch::Discord => &mut o.discord,
            Switch::CardTimer => &mut o.discord_card.timer,
            Switch::CardButton => &mut o.discord_card.button,
            Switch::Updates => &mut o.updates,
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Action {
    /// Only lights up, for example a bar that shows its number.
    Look,
    Page(Page),
    Period(usize),
    Pause,
    Website,
    Language(bool),
    Edit(usize),
    Slide(usize),
    Switch(Switch),
    /// Line of a value in the Discord profile, 0 hides it.
    CardLine(usize, u8),
    CardPeriod(usize),
    Speed,
    Update,
    Restart,
    Report,
    Folder,
    TestNotice,
    NoticeSettings,
    /// Leaves the page of the first start.
    Begin,
}

/// What the window wants from the rest of the app.
pub enum Wish {
    Pause,
    Website,
    Language(bool),
    Limits(Limits),
    Options(Box<dyn FnOnce(&mut Options)>),
    Autostart(bool),
    Speed,
    /// Looks for a new version.
    Update,
    /// Starts the new version.
    Restart,
    /// The report for a period as a PDF.
    Report(usize),
    Folder,
    TestNotice,
    NoticeSettings,
}

/// How far the report for the provider is.
#[derive(Clone, Copy, PartialEq)]
pub enum Pdf {
    None,
    Working,
    Done,
    Empty,
    Failed,
}

/// A slider that is being moved.
struct Drag {
    value: usize,
    now: u32,
    left: f32,
    span: f32,
}

/// A place that reacts to the mouse. Two elements never share a `key`, even if they do the same:
/// only the element under the mouse lights up.
struct Hit {
    key: u32,
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
    action: Action,
}

// Numbers of elements and moving values. The lower bits count within a group.
const NAV: u32 = 0x100;
const PERIOD: u32 = 0x200;
const PAUSE: u32 = 0x300;
const MAKER: u32 = 0x301;
const STRIP: u32 = 0x302;
const FACT: u32 = 0x400;
const MORE: u32 = 0x500;
const LIMIT: u32 = 0x600;
const SLIDER: u32 = 0x700;
const LANGUAGE: u32 = 0x800;
const SWITCH: u32 = 0x900;
const CARD_LINE: u32 = 0xA00;
const CARD_PERIOD: u32 = 0xB00;
/// Buttons: 0 to 9 reports and history, 10 to 19 settings, 20 to 29 Discord, 30 to 39 first start, 40 to 49 the rest.
const BUTTON: u32 = 0xC00;
/// Bars of charts.
const BAR: u32 = 0xD00;
const WARNING: u32 = 0x303;
const RESTART: u32 = 0x304;
const HOVER: u32 = 0x1_0000;
const CHOSEN: u32 = 0x2_0000;
const NAV_PILL: u32 = 0x3_0001;
const PERIOD_LEFT: u32 = 0x3_0002;
const PERIOD_WIDTH: u32 = 0x3_0003;
const SCROLL: u32 = 0x3_0004;
const PING: u32 = 0x3_0005;
const GRAPH_SHIFT: u32 = 0x3_0006;
const GRAPH_TOP: u32 = 0x3_0007;
const FADE: u32 = 0x3_0008;
const LANGUAGE_LEFT: u32 = 0x3_0009;
const TONE: u32 = 0x3_000A;
const CARD_PERIOD_LEFT: u32 = 0x3_000B;
const CARD_PERIOD_WIDTH: u32 = 0x3_000C;
const LANGUAGE_WIDTH: u32 = 0x3_000D;
const SHARE: u32 = 0x4_0000;
/// Free for the pages: 0x5_0000 ranking, 0x6_0000 mouse, 0x7_0000 reports, 0x8_0000 network, 0x9_0000 speed test, 0xA_0000 Discord.
const PAGE_VALUES: u32 = 0x5_0000;
/// The slider also reacts this far beside its ends.
const SLIDER_EDGE: f32 = 11.0;

/// The card with the live ping. Between full pictures only its waves are drawn again.
struct Hero {
    height: f32,
    origin: (f32, f32),
    waves: Waves,
    area: Area,
    back: Vec<u32>,
    /// The card left of the waves and what it looks like without the text.
    side: Area,
    side_back: Vec<u32>,
    /// The text reaches into the waves, so it has to be drawn again with them.
    covered: bool,
}

/// The picture before a change, it disappears softly over the new one.
struct Fade {
    before: Vec<u32>,
    area: Area,
    rise: f32,
}

#[derive(Default, Clone, Copy)]
struct Layout {
    width: f32,
    height: f32,
    rail: f32,
    left: f32,
    content: f32,
    head: f32,
    body: f32,
}

pub struct View {
    page: Page,
    period: usize,
    layout: Layout,
    scroll: f32,
    scroll_max: f32,
    mouse: Option<(f32, f32)>,
    hover: Option<u32>,
    hits: Vec<Hit>,
    in_body: bool,
    edit: Option<(usize, String)>,
    drag: Option<Drag>,
    /// The last change could not be saved.
    pub failed: bool,
    pub pdf: Pdf,
    /// The test notification was sent.
    pub tested: bool,
    motion: Motion,
    hero: Option<Hero>,
    /// The moving part of the live graph, in pixels.
    plot: Option<Area>,
    wave_time: f32,
    fade: Option<Fade>,
    splash: Option<splash::Splash>,
    /// The opening animation moves the logo to its place, the rail leaves it out meanwhile.
    logo_flies: bool,
    /// Place and size of the logo.
    logo: (f32, f32, f32),
    dirty: bool,
}

impl View {
    pub fn new(calm: bool, opening: bool, s: &Snapshot) -> Self {
        Self {
            page: if s.options.ready { Page::Overview } else { Page::Setup },
            period: s.options.period.min(3),
            layout: Layout::default(),
            scroll: 0.0,
            scroll_max: 0.0,
            mouse: None,
            hover: None,
            hits: Vec::new(),
            in_body: false,
            edit: None,
            drag: None,
            failed: false,
            pdf: Pdf::None,
            tested: false,
            motion: Motion::new(calm),
            hero: None,
            plot: None,
            wave_time: 0.0,
            fade: None,
            splash: (opening && !calm).then(splash::Splash::default),
            logo_flies: false,
            logo: (0.0, 0.0, 36.0),
            dirty: true,
        }
    }

    // ---- What happens ---------------------------------------------------------------------------

    pub fn redraw(&mut self) {
        self.dirty = true;
    }

    /// The picture has to be drawn again before it is shown.
    pub fn stale(&self) -> bool {
        self.dirty
    }

    /// New measurements arrived.
    pub fn update(&mut self, g: &mut Gfx, old: &Snapshot, new: &Snapshot) {
        if let (Some(a), Some(b)) = (old.samples.last(), new.samples.last()) {
            let passed = (b.at - a.at) as f32;
            if self.page == Page::Network && passed > 0.0 && passed < 10.0 {
                self.motion.jump(GRAPH_SHIFT, passed);
            }
        }
        let other = old.status != new.status || old.paused != new.paused || old.texts != new.texts || old.options != new.options || old.update != new.update || old.warning.is_some() != new.warning.is_some() || old.events.first().map(|e| &e.at) != new.events.first().map(|e| &e.at);
        if other {
            self.soften(g, 0.0);
        }
        self.dirty = true;
    }

    /// Keeps the current picture, so the next one can appear softly. `rise` moves the new page up.
    fn soften(&mut self, g: &mut Gfx, rise: f32) {
        if self.motion.calm || self.splash.is_some() {
            return;
        }
        let whole = g.whole();
        let px = |v: f32| (v * g.scale).round() as i32;
        // The rail and the choice of the period move on their own. The title only changes with the page.
        let top = if rise > 0.0 { 0 } else { px(self.layout.head).min(whole.bottom) };
        let area = Area { left: px(self.layout.rail), top, ..whole };
        let (pixels, stride) = g.pixels();
        self.fade = Some(Fade { before: copy(pixels, stride, area), area, rise });
        self.motion.to(FADE, 1.0, 16.0);
        self.motion.jump(FADE, 0.0);
    }

    /// The page counts seconds.
    pub fn counts(&self) -> bool {
        self.page == Page::Discord
    }

    pub fn show(&mut self, g: &mut Gfx, page: Page) {
        if page != self.page && self.page != Page::Setup {
            self.soften(g, 12.0);
            self.page = page;
            self.scroll = 0.0;
            self.motion.forget(SCROLL);
            self.hero = None;
            self.dirty = true;
        }
    }

    pub fn mouse_move(&mut self, place: Option<(f32, f32)>) {
        self.mouse = place;
        match place {
            Some((x, _)) if self.drag.is_some() => self.slide(x),
            _ => self.find_hover(),
        }
    }

    fn find_hover(&mut self) {
        let hover = self.hit_at(self.mouse).map(|h| h.key);
        if hover != self.hover {
            self.hover = hover;
            self.dirty = true;
        }
    }

    fn hit_at(&self, place: Option<(f32, f32)>) -> Option<&Hit> {
        let (x, y) = place.filter(|_| self.splash.is_none())?;
        self.hits.iter().rev().find(|h| x >= h.left && x < h.right && y >= h.top && y < h.bottom)
    }

    /// Whether the mouse is over something to click.
    pub fn over_something(&self) -> bool {
        self.drag.is_some() || self.hits.iter().any(|h| Some(h.key) == self.hover && h.action != Action::Look)
    }

    pub fn press(&mut self, g: &mut Gfx, place: (f32, f32), s: &Snapshot) -> Vec<Wish> {
        if let Some(splash) = &mut self.splash {
            splash.skip();
            return Vec::new();
        }
        let hit = self.hit_at(Some(place)).map(|h| (h.action, h.left + SLIDER_EDGE, h.right - h.left - 2.0 * SLIDER_EDGE));
        self.dirty = true;
        let mut wishes = Vec::new();
        let action = hit.map(|h| h.0);
        if !matches!((action, &self.edit), (Some(Action::Edit(i)), Some((now, _))) if i == *now) {
            wishes.extend(self.finish_edit(s));
        }
        let Some((action, left, span)) = hit else { return wishes };
        match action {
            Action::Look => {}
            Action::Page(page) => self.show(g, page),
            Action::Period(period) if period != self.period => {
                self.soften(g, 0.0);
                self.period = period;
                self.scroll = 0.0;
                wishes.push(Wish::Options(Box::new(move |o| o.period = period)));
            }
            Action::Period(_) => {}
            Action::Pause => wishes.push(Wish::Pause),
            Action::Website => wishes.push(Wish::Website),
            Action::Language(german) if german != s.texts.german => wishes.push(Wish::Language(german)),
            Action::Language(_) => {}
            Action::Edit(i) if self.edit.is_none() => self.edit = Some((i, value(s, i).to_string())),
            Action::Edit(_) => {}
            Action::Slide(i) => {
                self.drag = Some(Drag { value: i, now: value(s, i), left, span });
                self.slide(place.0);
            }
            Action::Switch(Switch::Autostart) => wishes.push(Wish::Autostart(!s.autostart)),
            Action::Switch(which) => {
                let on = !which.is_on(s);
                wishes.push(Wish::Options(Box::new(move |o| *which.place(o) = on)));
            }
            Action::CardLine(part, line) => wishes.push(Wish::Options(Box::new(move |o| o.discord_card.lines[part] = line))),
            Action::CardPeriod(period) => wishes.push(Wish::Options(Box::new(move |o| o.discord_card.period = period))),
            Action::Speed => wishes.push(Wish::Speed),
            Action::Update => wishes.push(Wish::Update),
            Action::Restart => wishes.push(Wish::Restart),
            Action::Report if self.pdf != Pdf::Working => {
                self.pdf = Pdf::Working;
                wishes.push(Wish::Report(self.period));
            }
            Action::Report => {}
            Action::Folder => wishes.push(Wish::Folder),
            Action::TestNotice => {
                self.tested = true;
                wishes.push(Wish::TestNotice);
            }
            Action::NoticeSettings => wishes.push(Wish::NoticeSettings),
            Action::Begin => {
                self.soften(g, 12.0);
                self.page = Page::Overview;
                self.scroll = 0.0;
                self.motion.forget(SCROLL);
                wishes.push(Wish::Options(Box::new(|o| o.ready = true)));
            }
        }
        wishes
    }

    pub fn release(&mut self, s: &Snapshot) -> Option<Wish> {
        let drag = self.drag.take()?;
        self.dirty = true;
        self.find_hover();
        set_value(s, drag.value, drag.now)
    }

    fn slide(&mut self, x: f32) {
        let Some(drag) = &mut self.drag else { return };
        let most = slider_end(drag.value);
        let share = ((x - drag.left) / drag.span.max(1.0)).clamp(0.0, 1.0);
        let now = (share * most as f32).round() as u32;
        drag.now = if most > 500 { (now + 5) / 10 * 10 } else { now };
        self.dirty = true;
    }

    pub fn wheel(&mut self, steps: f32) {
        self.scroll = (self.scroll - steps * 90.0).clamp(0.0, self.scroll_max);
        self.dirty = true;
    }

    /// Typed characters, 8 is backspace, 13 enter and 27 escape.
    pub fn key(&mut self, code: u32, s: &Snapshot) -> Option<Wish> {
        if let Some(splash) = &mut self.splash {
            splash.skip();
            return None;
        }
        let (_, text) = self.edit.as_mut()?;
        self.dirty = true;
        match code {
            8 => drop(text.pop()),
            13 => return self.finish_edit(s),
            27 => self.edit = None,
            48..=57 if text.len() < 5 => text.push(char::from(code as u8)),
            _ => {}
        }
        None
    }

    fn finish_edit(&mut self, s: &Snapshot) -> Option<Wish> {
        let (i, text) = self.edit.take()?;
        set_value(s, i, text.parse().unwrap_or(0))
    }

    // ---- Pictures -------------------------------------------------------------------------------

    /// Whether the next picture will look different.
    pub fn moves(&self, s: &Snapshot) -> bool {
        self.dirty || self.splash.is_some() || self.fade.is_some() || self.motion.moving() || self.waves_run(s)
    }

    /// Only the card with the live ping moves, so nothing is lost if nobody can see it.
    pub fn only_waves(&self) -> bool {
        !self.dirty && self.splash.is_none() && self.fade.is_none() && !self.motion.moving_besides(if self.hero.is_some() { &[PING, TONE] } else { &[] })
    }

    fn waves_run(&self, s: &Snapshot) -> bool {
        !s.paused && !self.motion.calm && self.page == Page::Overview && self.hero.as_ref().is_some_and(|h| h.area.height() > 0)
    }

    /// Draws the next picture and returns the part of it that changed.
    pub fn frame(&mut self, g: &mut Gfx, s: &Snapshot, seconds: f32) -> Area {
        self.wave_time += seconds;
        if let Some(mut opening) = self.splash.take() {
            if opening.needs_window() {
                self.logo_flies = true;
                self.draw(g, s);
                self.logo_flies = false;
            }
            if opening.frame(g, seconds, self.logo) {
                self.splash = Some(opening);
                return g.whole();
            }
            self.dirty = true;
        }
        self.motion.step(seconds);
        if self.only_waves() {
            return self.draw_waves(g, s);
        }
        // While new rounds slide in, only the graph changes.
        let calm = !self.dirty && self.fade.is_none() && !self.motion.moving_besides(&[GRAPH_SHIFT, GRAPH_TOP]);
        if let Some(plot) = self.plot.filter(|_| calm) {
            g.limit = Some(g.logical(plot));
            self.draw(g, s);
            g.limit = None;
            return plot;
        }
        self.draw(g, s);
        g.whole()
    }

    fn draw(&mut self, g: &mut Gfx, s: &Snapshot) {
        self.dirty = false;
        self.arrange(g);
        g.prepare_synapse(40.0);
        self.hits.clear();
        self.hero = None;
        self.plot = None;
        let appear = self.fade.is_some().then(|| self.motion.to(FADE, 1.0, 16.0));
        let rise = self.fade.as_ref().map_or(0.0, |f| f.rise * (1.0 - appear.unwrap_or(1.0)));
        let l = self.layout;
        let drawn = g.paint(|g| {
            g.origin = (0.0, 0.0);
            g.fill(0.0, 0.0, l.width, l.height, BG, 0.0);
            if self.page != Page::Setup {
                self.rail(g, s);
                self.head(g, s);
                self.foot(g, s);
            }
            let scrolled = self.motion.to(SCROLL, self.scroll, SOFT);
            g.clip(l.rail, l.head, l.width - l.rail, l.body);
            g.origin = (l.left, l.head - (scrolled * g.scale).round() / g.scale + rise);
            self.in_body = true;
            let height = match self.page {
                Page::Overview => self.overview(g, s),
                Page::Network => self.network(g, s),
                Page::History => self.history(g, s),
                Page::Speed => self.speed(g, s),
                Page::Reports => self.reports(g, s),
                Page::Apps => self.apps(g, s),
                Page::Keyboard => self.keyboard(g, s),
                Page::Mouse => self.mouse_page(g, s),
                Page::Settings => self.settings(g, s),
                Page::Discord => self.discord(g, s),
                Page::Setup => self.setup(g, s),
            };
            self.in_body = false;
            g.unclip();
            self.scroll_max = (height - l.body).max(0.0);
            if self.scroll > self.scroll_max {
                self.scroll = self.scroll_max;
                self.dirty = true;
            }
        });
        if let Err(e) = drawn {
            report("drawing", e);
        }
        self.draw_waves(g, s);
        g.origin = (0.0, 0.0);
        if let (Some(fade), Some(appear)) = (&self.fade, appear) {
            let scale = g.scale;
            let (pixels, stride) = g.pixels();
            // After a change of size the old picture does not fit any more.
            if appear < 1.0 && fade.area.right as usize == stride && fade.area.bottom as usize * stride == pixels.len() {
                let width = fade.area.width();
                let ground = vec![0xFF00_0000 | BG; width];
                let body = (l.head * scale).round() as i32..((l.head + l.body) * scale).round() as i32;
                for (row, before) in (fade.area.top..).zip(fade.before.chunks_exact(width)) {
                    let start = row as usize * stride + fade.area.left as usize;
                    let line = &mut pixels[start..start + width];
                    if fade.rise == 0.0 || !body.contains(&row) {
                        cross_fade(line, before, 1.0 - appear);
                    } else if appear < LEAVES {
                        // Two pages never lie on top of each other: the old one goes, then the new one comes.
                        line.copy_from_slice(before);
                        cross_fade(line, &ground, appear / LEAVES);
                    } else {
                        cross_fade(line, &ground, (1.0 - appear) / (1.0 - LEAVES));
                    }
                }
            } else {
                self.fade = None;
            }
        }
        // What moved under the mouse may be something else now.
        let hover = self.hover;
        if self.drag.is_none() {
            self.find_hover();
        }
        self.dirty |= hover != self.hover;
    }

    /// The live ping: background, waves and text on top of them.
    fn draw_waves(&mut self, g: &mut Gfx, s: &Snapshot) -> Area {
        let Some(hero) = &mut self.hero else { return Area::default() };
        let (area, side) = (hero.area, hero.side);
        let (pixels, stride) = g.pixels();
        let first = hero.back.is_empty();
        // The number counts to its new value.
        let text = first || hero.covered || self.motion.moves(PING) || self.motion.moves(TONE);
        if first {
            hero.back = copy(pixels, stride, area);
            hero.side_back = copy(pixels, stride, side);
        } else {
            paste(pixels, stride, area, &hero.back);
            if text {
                paste(pixels, stride, side, &hero.side_back);
            }
        }
        hero.waves.draw(pixels, stride, area, self.wave_time);
        if text {
            let l = self.layout;
            let (height, origin) = (hero.height, hero.origin);
            let mut covered = false;
            let drawn = g.paint(|g| {
                g.origin = (0.0, 0.0);
                g.clip(l.rail, l.head, l.width - l.rail, l.body);
                g.origin = origin;
                covered = self.hero_text(g, s, height);
                g.origin = (0.0, 0.0);
                g.unclip();
            });
            if let Err(e) = drawn {
                report("drawing the live ping", e);
            }
            if let Some(hero) = &mut self.hero {
                hero.covered = covered;
            }
            return Area { left: side.left, ..area };
        }
        area
    }

    fn arrange(&mut self, g: &Gfx) {
        let (width, height) = g.size();
        if self.page == Page::Setup {
            let margin = if width >= 700.0 { ((width - 820.0) / 2.0).max(24.0) } else { 14.0 };
            self.layout = Layout { width, height, rail: 0.0, left: margin, content: width - 2.0 * margin, head: 0.0, body: height };
            return;
        }
        let rail = if width >= 1000.0 { 206.0 } else { 64.0 };
        let margin = if width - rail >= 600.0 { 24.0 } else { 14.0 };
        let content = width - rail - 2.0 * margin;
        let head = if content < 660.0 && self.has_periods() { 148.0 } else { 95.0 };
        self.layout = Layout { width, height, rail, left: rail + margin, content, head, body: (height - head - FOOT).max(0.0) };
        self.logo = if rail > 100.0 { (23.0, if height < 690.0 { 18.0 } else { 31.0 }, 36.0) } else { (14.0, 18.0, 36.0) };
    }

    fn has_periods(&self) -> bool {
        !matches!(self.page, Page::Speed | Page::Settings | Page::Discord | Page::Setup)
    }

    fn hit(&mut self, g: &Gfx, key: u32, x: f32, y: f32, w: f32, h: f32, action: Action) {
        let (x, y) = (x + g.origin.0, y + g.origin.1);
        let l = self.layout;
        let (top, bottom) = if self.in_body { (y.max(l.head), (y + h).min(l.head + l.body)) } else { (y, y + h) };
        if bottom > top {
            self.hits.push(Hit { key, left: x, top, right: x + w, bottom, action });
        }
    }

    /// How strongly this one element is lit, from 0 to 1.
    fn lit(&mut self, key: u32) -> f32 {
        let on = self.hover == Some(key);
        self.motion.to(HOVER + key, f32::from(u8::from(on)), QUICK)
    }

    fn chosen(&mut self, key: u32, on: bool) -> f32 {
        self.motion.to(CHOSEN + key, f32::from(u8::from(on)), SOFT)
    }

    // ---- Frame ----------------------------------------------------------------------------------

    fn rail(&mut self, g: &Gfx, s: &Snapshot) {
        let Layout { rail, height, .. } = self.layout;
        let (full, low) = (rail > 100.0, height < 690.0);
        let t = s.texts;
        g.fill(0.0, 0.0, rail, height, SIDE, 0.0);
        g.fill(rail - 1.0, 0.0, 1.0, height, LINE, 0.0);
        let (x, y, size) = self.logo;
        if !self.logo_flies {
            g.emblem(x + size / 2.0, y + size / 2.0, size, 1.0, (1.0, 1.0), 1.0, 1.0);
        }
        if full {
            g.text(x + 46.0, y + 3.0, 130.0, "Nervus", 22.0, Font::Bold, WHITE, Align::Left);
        }

        let top = if low || !full { 84.0 } else { 127.0 };
        let (x, w) = if full { (13.0, 179.0) } else { (9.0, 46.0) };
        let shown = if self.page == Page::Discord { Page::Settings } else { self.page };
        let row = |i: usize| 42.0 * i as f32 + if i + 1 == PAGES.len() { 13.0 } else { 0.0 };
        let pill = self.motion.to(NAV_PILL, row(PAGES.iter().position(|p| p.0 == shown).unwrap_or(0)), SOFT);
        g.fill(x + 6.0, top + row(PAGES.len() - 1) - 8.0, w - 12.0, 1.0, LINE, 0.0);
        for i in 0..PAGES.len() {
            let lit = self.lit(NAV + i as u32);
            g.fill_faded(x, top + row(i), w, 40.0, PANEL, 20.0, lit * 0.85);
        }
        g.fill(x, top + pill, w, 40.0, ACCENT, 20.0);
        for (i, (page, icon)) in PAGES.into_iter().enumerate() {
            let key = NAV + i as u32;
            let y = top + row(i);
            let on = self.chosen(key, page == shown);
            let lit = self.lit(key);
            let ink = blend(blend(DIM, WHITE, lit), MINT, on);
            g.icon(if full { 36.0 } else { 32.0 }, y + 20.0, icon, 17.0, ink);
            if full {
                let name = page_name(page, s);
                g.text(59.0, y + 9.5, 125.0, name, 15.0, Font::Bold, ink, Align::Left);
            }
            self.hit(g, key, x, y, w, 41.0, Action::Page(page));
        }

        let (label, icon) = if s.paused { (t.pick("Resume", "Fortsetzen"), 0xE768) } else { (t.pick("Pause", "Pausieren"), 0xE769) };
        let y = height - 126.0;
        let (x, w) = if full { (19.0, 167.0) } else { (12.0, 40.0) };
        let lit = self.lit(PAUSE);
        g.fill(x, y, w, 38.0, blend(CARD, PANEL, lit), 19.0);
        g.outline(x, y, w, 38.0, blend(LINE, MINT, lit * 0.35), 1.0, 19.0, 1.0);
        g.icon(if full { 42.0 } else { 32.0 }, y + 19.0, icon, 15.0, if s.paused { GOLD } else { MINT });
        if full {
            g.text(60.0, y + 9.0, 120.0, label, 14.0, Font::Bold, WHITE, Align::Left);
        }
        self.hit(g, PAUSE, x, y, w, 38.0, Action::Pause);

        g.fill(if full { 19.0 } else { 12.0 }, height - 74.0, if full { 167.0 } else { 40.0 }, 1.0, LINE, 0.0);
        g.synapse(if full { 22.0 } else { 12.0 }, height - 60.0);
        let lit = self.lit(MAKER);
        if full {
            g.text(73.0, height - 59.0, 120.0, "MADE BY", 10.0, Font::Bold, FAINT, Align::Left);
            g.text(73.0, height - 44.0, 128.0, "Synapse Labs", 16.0, Font::Bold, blend(WHITE, MINT, lit), Align::Left);
        }
        self.hit(g, MAKER, 12.0, height - 66.0, rail - 24.0, 54.0, Action::Website);
    }

    fn head(&mut self, g: &mut Gfx, s: &Snapshot) {
        let l = self.layout;
        g.origin = (l.left, 0.0);
        g.text(0.0, 20.0, l.content, page_name(self.page, s), 32.0, Font::Bold, WHITE, Align::Left);
        g.text(1.0, 64.0, l.content, "SYNAPSE LABS   /   NERVUS", 11.0, Font::Mono, FAINT, Align::Left);
        if self.has_periods() {
            let names: [&str; 4] = std::array::from_fn(|i| s.texts.period(i));
            let space = if l.content < 500.0 { 12.0 } else { 22.0 };
            let widths: Vec<f32> = names.iter().map(|n| g.text_width(n, 13.0, Font::Bold) + 2.0 * space).collect();
            let total = widths.iter().sum::<f32>() + 10.0;
            let (x, y) = if l.head < 120.0 { (l.content - total, 27.0) } else { (0.0, 92.0) };
            self.choices(g, x, y, &names, &widths, self.period, PERIOD, (PERIOD_LEFT, PERIOD_WIDTH), Action::Period);
        }
        g.origin = (0.0, 0.0);
    }

    fn foot(&mut self, g: &Gfx, s: &Snapshot) {
        let l = self.layout;
        let (t, y) = (s.texts, l.height - 36.0);
        if let Some((rule, value)) = s.warning {
            let lit = self.lit(WARNING);
            g.fill(l.left, y - 10.0, l.content, 38.0, blend(CARD, GOLD, 0.13 + 0.07 * lit), 19.0);
            g.dot(l.left + 20.0, y + 9.0, 4.0, GOLD);
            let text = t.warning(rule, value);
            let mut letters = text.chars();
            let text: String = letters.next().into_iter().flat_map(char::to_uppercase).chain(letters).collect();
            g.text(l.left + 34.0, y, l.content - 190.0, &text, 14.0, Font::Bold, GOLD, Align::Left);
            if l.content >= 560.0 {
                g.text(l.left, y, l.content - 42.0, t.pick("Open history", "Verlauf öffnen"), 14.0, Font::Bold, WHITE, Align::Right);
            }
            g.icon(l.left + l.content - 24.0 + 3.0 * lit, y + 9.0, 0xE72A, 14.0, WHITE);
            self.hit(g, WARNING, l.left, y - 10.0, l.content, 38.0, Action::Page(Page::History));
            return;
        }
        g.dot(l.left + 5.0, y + 9.0, 4.0, if s.paused { GOLD } else { MINT });
        let mut parts = vec![if s.paused { t.pick("Paused", "Pausiert") } else { t.pick("Active", "Aktiv") }.to_string()];
        if l.content >= 760.0 {
            for (name, on) in [(t.pick("Keys", "Tasten"), s.options.keys), (t.pick("Mouse", "Maus"), s.options.mouse), ("Apps", s.options.apps)] {
                parts.push(format!("{name} {}", if on { t.pick("on", "an") } else { t.pick("off", "aus") }));
            }
        }
        let room = if matches!(s.update, Update::Ready(_)) { l.content - 270.0 } else { 360.0 };
        g.text(l.left + 19.0, y, room, &parts.join("   ·   "), 13.0, Font::Text, DIM, Align::Left);
        if let Update::Ready(version) = &s.update {
            let label = if t.german { format!("Nervus {version} ist da  ·  Neu starten") } else { format!("Nervus {version} is ready  ·  Restart") };
            let w = g.text_width(&label, 13.0, Font::Bold) + 32.0;
            let x = l.left + l.content - w;
            let lit = self.lit(RESTART);
            g.fill(x, y - 6.0, w, 32.0, blend(MINT, WHITE, lit * 0.3), 16.0);
            g.text(x, y + 1.0, w, &label, 13.0, Font::Bold, BG, Align::Center);
            self.hit(g, RESTART, x, y - 6.0, w, 32.0, Action::Restart);
            return;
        }
        let version = format!("Nervus {VERSION}");
        let right = if l.content >= 560.0 { format!("{}  {}   ·   {version}", t.pick("Awake since system start", "Wach seit Systemstart"), t.duration(s.uptime)) } else { version };
        g.text(l.left, y, l.content, &right, 13.0, Font::Text, DIM, Align::Right);
    }

    fn events<'a>(&self, s: &'a Snapshot) -> impl Iterator<Item = &'a Entry> + use<'a> {
        let start = s.starts[self.period].clone();
        s.events.iter().take_while(move |e| e.at >= start)
    }
}

/// Highest values of the limits in their order in the settings, then the DPI of the mouse and the booked
/// speed of the line.
const HIGHEST: [u32; 7] = [1000, 100, 2500, 100, 300, 32_000, 10_000];
/// Number of the DPI in this list.
const DPI: usize = 5;
/// Number of the booked speed.
const PLAN: usize = 6;

/// Nearly every mouse runs below 3200 DPI, so the slider ends there. More can be typed.
fn slider_end(i: usize) -> u32 {
    if i == DPI { 3200 } else { HIGHEST[i] }
}

fn limit_mut(limits: &mut Limits, i: usize) -> &mut u32 {
    match i {
        0 => &mut limits.latency_ms,
        1 => &mut limits.loss_percent,
        2 => &mut limits.lan_mbit,
        3 => &mut limits.wifi_percent,
        _ => &mut limits.wait_seconds,
    }
}

fn value(s: &Snapshot, i: usize) -> u32 {
    match i {
        DPI => s.options.dpi,
        PLAN => s.options.plan,
        _ => *limit_mut(&mut s.limits.clone(), i),
    }
}

/// The wish that changes a value, if it really is another one.
fn set_value(s: &Snapshot, i: usize, new: u32) -> Option<Wish> {
    let new = new.min(HIGHEST[i]).max(if i == DPI { 100 } else { 0 });
    if new == value(s, i) {
        return None;
    }
    match i {
        DPI => return Some(Wish::Options(Box::new(move |o| o.dpi = new))),
        PLAN => return Some(Wish::Options(Box::new(move |o| o.plan = new))),
        _ => {}
    }
    let mut limits = s.limits.clone();
    *limit_mut(&mut limits, i) = new;
    Some(Wish::Limits(limits))
}

fn page_name(page: Page, s: &Snapshot) -> &'static str {
    let (english, german) = match page {
        Page::Overview => ("Overview", "Übersicht"),
        Page::Network => ("Network", "Netzwerk"),
        Page::History => ("History", "Verlauf"),
        Page::Speed => ("Speed test", "Speedtest"),
        Page::Reports => ("Reports", "Berichte"),
        Page::Apps => ("Apps & games", "Apps & Spiele"),
        Page::Keyboard => ("Keyboard", "Tastatur"),
        Page::Mouse => ("Mouse", "Maus"),
        Page::Settings => ("Settings", "Einstellungen"),
        Page::Discord => ("Discord status", "Discord-Status"),
        Page::Setup => ("Welcome", "Willkommen"),
    };
    if s.texts.german { german } else { english }
}

fn method(s: &Snapshot) -> &'static str {
    if s.method == Method::Tcp { "TCP" } else { "Ping" }
}

/// Mint while everything is fine, gold if something needs attention.
fn tone(s: &Snapshot) -> u32 {
    let fine = matches!(s.status, Status::Stable | Status::PingFiltered | Status::OneTargetSilent | Status::Starting | Status::Connecting);
    if fine && !s.paused { MINT } else { GOLD }
}

fn copy(pixels: &[u32], stride: usize, area: Area) -> Vec<u32> {
    let mut part = Vec::with_capacity(area.width() * area.height());
    for row in area.top as usize..area.bottom as usize {
        let start = row * stride;
        part.extend_from_slice(&pixels[start + area.left as usize..start + area.right as usize]);
    }
    part
}

fn paste(pixels: &mut [u32], stride: usize, area: Area, part: &[u32]) {
    for (row, line) in (area.top as usize..).zip(part.chunks_exact(area.width().max(1))) {
        let start = row * stride + area.left as usize;
        pixels[start..start + line.len()].copy_from_slice(line);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::example;

    const ALL: [Page; 11] = [Page::Overview, Page::Network, Page::Speed, Page::History, Page::Reports, Page::Apps, Page::Keyboard, Page::Mouse, Page::Settings, Page::Discord, Page::Setup];

    fn canvas(width: i32, height: i32) -> Gfx {
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
        }
        Gfx::new(width, height, 1.0).unwrap()
    }

    fn open(page: Page, s: &Snapshot) -> View {
        let mut view = View::new(true, false, s);
        view.page = page;
        view
    }

    /// Writes a picture as BMP if the folder NERVUS_PICTURES is set.
    fn keep(g: &mut Gfx, name: &str) {
        let Some(folder) = std::env::var_os("NERVUS_PICTURES") else { return };
        let (w, h) = (g.whole().right, g.whole().bottom);
        let mut file = b"BM".to_vec();
        for n in [54 + w * h * 4, 0, 54, 40, w, -h, 1 | 32 << 16, 0, w * h * 4, 0, 0, 0, 0] {
            file.extend(n.to_le_bytes());
        }
        file.extend(g.pixels().0.iter().flat_map(|p| p.to_le_bytes()));
        std::fs::write(std::path::Path::new(&folder).join(name), file).unwrap();
    }

    /// Drawing only what moves must look exactly like drawing everything.
    #[test]
    fn a_partial_picture_equals_a_whole_one() {
        for (width, height) in [(1172, 708), (480, 620)] {
            for (page, spring) in [(Page::Overview, PING), (Page::Network, GRAPH_SHIFT)] {
                let mut g = canvas(width, height);
                let mut s = example(true);
                let mut view = open(page, &s);
                view.motion.calm = false;
                view.frame(&mut g, &s, 0.0);
                for _ in 0..200 {
                    view.frame(&mut g, &s, 0.02);
                }
                if page == Page::Network {
                    view.motion.jump(spring, 2.0);
                } else {
                    s.latency = Some(148);
                }
                view.dirty = true;
                view.frame(&mut g, &s, 0.02);
                for _ in 0..12 {
                    let area = view.frame(&mut g, &s, 0.02);
                    assert!(view.motion.moves(spring) && area.height() < height as usize / 2 + 60, "{page:?} at {width} draws {area:?}");
                }
                let partial = g.pixels().0.to_vec();
                view.dirty = true;
                assert_eq!(view.frame(&mut g, &s, 0.0), g.whole());
                let other = partial.iter().zip(g.pixels().0.iter()).filter(|(a, b)| (0..24).step_by(8).any(|i| ((**a >> i) & 255).abs_diff((**b >> i) & 255) > 1)).count();
                assert_eq!(other, 0, "{page:?} at {width}");
            }
        }
    }

    /// Every page in both languages and from the smallest to a large window. Also checks that two
    /// elements never share a key, otherwise both would light up at once.
    #[test]
    fn every_page_draws_and_lights_up_one_element() {
        for (width, height) in [(1172, 708), (480, 620), (800, 620), (1700, 1000)] {
            let mut g = canvas(width, height);
            for german in [false, true] {
                let s = example(german);
                for page in ALL {
                    let mut view = open(page, &s);
                    view.frame(&mut g, &s, 0.0);
                    view.frame(&mut g, &s, 0.02);
                    if page == Page::Overview {
                        let ready = Snapshot { update: Update::Ready("2.2.0".into()), ..s.clone() };
                        let mut view = open(page, &ready);
                        view.frame(&mut g, &ready, 0.0);
                        assert!(view.hits.iter().any(|h| h.action == Action::Restart));
                        keep(&mut g, &format!("Update-{width}-{}.bmp", if german { "de" } else { "en" }));
                        view = open(page, &s);
                        view.frame(&mut g, &s, 0.0);
                    }
                    let mut keys: Vec<u32> = view.hits.iter().map(|h| h.key).collect();
                    keys.sort();
                    let all = keys.len();
                    keys.dedup();
                    assert_eq!(keys.len(), all, "{page:?} shares a key");
                    let l = view.layout;
                    for h in &view.hits {
                        assert!(h.left >= 0.0 && h.right <= l.width + 0.5, "{page:?} at {width}: key {:x} leaves the window", h.key);
                    }
                    keep(&mut g, &format!("{page:?}-{width}-{}.bmp", if german { "de" } else { "en" }));
                    // The lower part of long pages.
                    if view.scroll_max > 0.0 {
                        view.wheel(-100.0);
                        view.frame(&mut g, &s, 1.0);
                        view.frame(&mut g, &s, 0.02);
                        keep(&mut g, &format!("{page:?}-{width}-{}-end.bmp", if german { "de" } else { "en" }));
                    }
                }
            }
        }
    }

    #[test]
    fn empty_pages_draw_too() {
        let mut s = example(true);
        s.options = Options { ready: true, ..Options::default() };
        s.activity = Default::default();
        s.totals = Default::default();
        s.rhythm = Default::default();
        (s.days, s.events, s.sessions, s.speeds, s.speed) = Default::default();
        s.samples.clear();
        s.latency = None;
        let mut g = canvas(1172, 708);
        for page in ALL {
            open(page, &s).frame(&mut g, &s, 0.0);
            keep(&mut g, &format!("{page:?}-empty.bmp"));
        }
    }

    /// The logo has to travel from the middle to its place instead of jumping there.
    #[test]
    fn the_logo_flies_to_its_place() {
        let s = example(false);
        let mut g = canvas(900, 640);
        let mut view = View::new(false, true, &s);
        let mut flight = 0;
        for i in 0.. {
            assert!(i < 400, "the opening never ends");
            view.frame(&mut g, &s, 0.016);
            let Some(splash) = &view.splash else { break };
            if splash.flies() {
                flight += 1;
                if flight % 8 == 0 {
                    keep(&mut g, &format!("flight-{flight:02}.bmp"));
                }
            }
        }
        assert!(flight > 30, "only {flight} pictures of the flight");
    }

    #[test]
    fn typing_and_sliding_change_one_value() {
        let s = example(false);
        let mut g = canvas(1172, 708);
        let mut view = open(Page::Settings, &s);
        view.edit = Some((0, "250".into()));
        assert!(matches!(view.key(13, &s), Some(Wish::Limits(l)) if l.latency_ms == 250));
        view.edit = Some((DPI, "5".into()));
        let Some(Wish::Options(change)) = view.key(13, &s) else { panic!("no wish") };
        let mut options = s.options.clone();
        change(&mut options);
        assert_eq!(options.dpi, 100);
        view.drag = Some(Drag { value: 2, now: 0, left: 100.0, span: 200.0 });
        view.mouse_move(Some((200.0, 0.0)));
        assert!(matches!(view.release(&s), Some(Wish::Limits(l)) if l.lan_mbit == 1250));
        view.frame(&mut g, &s, 0.0);
    }
}
