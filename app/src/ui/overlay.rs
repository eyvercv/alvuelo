//! The recording overlay: a small layered window drawn with Direct2D and
//! DirectWrite on its own thread. It never takes the focus and costs nothing
//! while hidden: the thread sleeps in `GetMessage`.

use super::anim::{animations_on, Anim};
use super::i18n::{self, t};
use super::notice_text;
use crate::managers::transcription::{
    ModelStateEvent, StreamPhase, StreamPhaseEvent, StreamTextEvent, StreamWorkKind,
};
use crate::notices::{Notice, NoticeLevel};
use std::cell::RefCell;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::{mpsc, Mutex, OnceLock};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Listener};
use windows::core::{w, Interface, Result, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows_numerics::{Matrix3x2, Vector2};

/// A window rectangle in physical pixels and what it needs to draw.
#[derive(Clone, Copy, Debug)]
pub struct Placement {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub scale: f32,
    pub top: bool,
    pub live: bool,
}

pub enum Msg {
    Show(&'static str, Placement),
    Move(Placement),
    Notice(Notice),
    Hide,
    Ready,
    Levels(Vec<f32>),
    Text(StreamTextEvent),
    Pasted(String),
    Phase(StreamPhaseEvent),
    /// Whether a model is loading.
    Model(bool),
    /// The theme or the language changed.
    Look,
}

static SENDER: OnceLock<Mutex<mpsc::Sender<Msg>>> = OnceLock::new();
static WINDOW: AtomicIsize = AtomicIsize::new(0);

pub fn send(msg: Msg) {
    let Some(sender) = SENDER.get() else { return };
    let _ = sender.lock().unwrap_or_else(|e| e.into_inner()).send(msg);
    let window = WINDOW.load(Ordering::Acquire);
    if window != 0 {
        unsafe {
            let _ = PostMessageW(Some(HWND(window as _)), WM_APP, WPARAM(0), LPARAM(0));
        }
    }
}

pub fn init(app: &AppHandle) {
    let (tx, rx) = mpsc::channel();
    if SENDER.set(Mutex::new(tx)).is_err() {
        return;
    }
    fn on<T: serde::de::DeserializeOwned + 'static>(app: &AppHandle, name: &str, f: fn(T) -> Option<Msg>) {
        app.listen(name.to_string(), move |event| {
            if let Some(msg) = serde_json::from_str(event.payload()).ok().and_then(f) {
                send(msg);
            }
        });
    }
    on::<StreamTextEvent>(app, "stream-text-event", |e| Some(Msg::Text(e)));
    on::<StreamPhaseEvent>(app, "stream-phase-event", |e| Some(Msg::Phase(e)));
    // Every `loading_started` ends in exactly one of completed or failed. Others
    // aren't ordered against a load in flight and must not clear it.
    on::<ModelStateEvent>(app, "model-state-changed", |e| match e.event_type.as_str() {
        "loading_started" => Some(Msg::Model(true)),
        "loading_completed" | "loading_failed" => Some(Msg::Model(false)),
        _ => None,
    });
    let app = app.clone();
    std::thread::Builder::new()
        .name("overlay".into())
        .spawn(move || {
            if let Err(e) = run(app, rx) {
                log::error!("The recording overlay stopped: {e}");
            }
        })
        .expect("the overlay thread starts");
}

const BARS: usize = 9;
const ROW: f32 = 40.0;
const TEXT_MAX: f32 = 64.0;
const OPEN_WIDTH: f32 = 392.0;
/// Above the text (or below, for a top overlay), and beside it.
const TEXT_PAD: (f32, f32) = (18.0, 12.0);
const MORPH_MS: u64 = 200;
/// Only call out a load in the Live preview once it has run this long.
const SLOW_LOAD: Duration = Duration::from_millis(2000);

#[derive(Clone, Copy)]
struct Colors {
    surface: u32,
    border: u32,
    text: u32,
    muted: u32,
    primary: u32,
    warning: u32,
    danger: u32,
}

const LIGHT: Colors = Colors {
    surface: 0xffffff,
    border: 0xe9e5e4,
    text: 0x251815,
    muted: 0x716361,
    primary: 0xbf2508,
    warning: 0x9a5b00,
    danger: 0xc22a33,
};
const DARK: Colors = Colors {
    surface: 0x251815,
    border: 0x4c3d3a,
    text: 0xf5f2f2,
    muted: 0xaa9f9c,
    primary: 0xf9674d,
    warning: 0xe59b37,
    danger: 0xfe8281,
};

fn color(rgb: u32, a: f32) -> D2D1_COLOR_F {
    let c = |shift: u32| ((rgb >> shift) & 0xff) as f32 / 255.0;
    D2D1_COLOR_F {
        r: c(16),
        g: c(8),
        b: c(0),
        a,
    }
}

fn rect(x: f32, y: f32, w: f32, h: f32) -> D2D_RECT_F {
    D2D_RECT_F {
        left: x,
        top: y,
        right: x + w,
        bottom: y + h,
    }
}

/// The pixels the window shows, remade when its size changes.
struct Canvas {
    dc: HDC,
    bitmap: HBITMAP,
    old: HGDIOBJ,
    size: (i32, i32),
}

impl Canvas {
    fn new(size: (i32, i32)) -> Result<Self> {
        unsafe {
            let dc = CreateCompatibleDC(None);
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: size.0,
                    biHeight: -size.1,
                    biPlanes: 1,
                    biBitCount: 32,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits = std::ptr::null_mut();
            let bitmap = match CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0)
            {
                Ok(bitmap) => bitmap,
                Err(e) => {
                    let _ = DeleteDC(dc);
                    return Err(e);
                }
            };
            let old = SelectObject(dc, bitmap.into());
            Ok(Self {
                dc,
                bitmap,
                old,
                size,
            })
        }
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            let _ = DeleteObject(self.bitmap.into());
            let _ = DeleteDC(self.dc);
        }
    }
}

struct Fonts {
    factory: IDWriteFactory5,
    label: IDWriteTextFormat,
    timer: IDWriteTextFormat,
    speech: IDWriteTextFormat,
}

impl Fonts {
    fn new() -> Result<Self> {
        unsafe {
            let factory: IDWriteFactory5 = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let loader = factory.CreateInMemoryFontFileLoader()?;
            factory.RegisterFontFileLoader(&loader)?;
            let set = factory.CreateFontSetBuilder()?;
            for bytes in [super::theme::TEXT_FONT, super::theme::STRONG_FONT] {
                let file = loader.CreateInMemoryFontFileReference(
                    &factory,
                    bytes.as_ptr() as *const _,
                    bytes.len() as u32,
                    None,
                )?;
                set.AddFontFile(&file)?;
            }
            let fonts = factory.CreateFontCollectionFromFontSet(&set.CreateFontSet()?)?;
            let format = |family: PCWSTR, style, size: f32| -> Result<IDWriteTextFormat> {
                let format = factory.CreateTextFormat(
                    family,
                    &fonts,
                    DWRITE_FONT_WEIGHT_NORMAL,
                    style,
                    DWRITE_FONT_STRETCH_NORMAL,
                    size,
                    w!(""),
                )?;
                Ok(format)
            };
            let label = format(w!("Alvuelo Texto Fuerte"), DWRITE_FONT_STYLE_NORMAL, 13.0)?;
            label.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            let timer = format(w!("Alvuelo Texto"), DWRITE_FONT_STYLE_NORMAL, 12.0)?;
            timer.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            let speech = format(w!("Alvuelo Texto"), DWRITE_FONT_STYLE_NORMAL, 16.0)?;
            speech.SetLineSpacing(DWRITE_LINE_SPACING_METHOD_UNIFORM, 20.25, 15.5)?;
            Ok(Self {
                factory: factory.clone(),
                label,
                timer,
                speech,
            })
        }
    }

    fn layout(&self, text: &str, format: &IDWriteTextFormat, width: f32) -> Result<IDWriteTextLayout> {
        let text: Vec<u16> = text.encode_utf16().collect();
        unsafe { self.factory.CreateTextLayout(&text, format, width, 10_000.0) }
    }
}

fn size_of_layout(layout: &IDWriteTextLayout) -> (f32, f32) {
    let mut metrics = DWRITE_TEXT_METRICS::default();
    unsafe {
        let _ = layout.GetMetrics(&mut metrics);
    }
    (metrics.widthIncludingTrailingWhitespace, metrics.height)
}

struct Speech {
    layout: IDWriteTextLayout,
    height: f32,
    caret: (f32, f32),
}

// DirectWrite indexes UTF-16, while the recognizer can revise a partial word.
fn stable_units(previous: &StreamTextEvent, next: &StreamTextEvent) -> u32 {
    fn chars(e: &StreamTextEvent) -> impl Iterator<Item = char> + '_ {
        e.committed.chars().chain(e.tentative.chars())
    }
    chars(previous)
        .zip(chars(next))
        .take_while(|(a, b)| a == b)
        .map(|(c, _)| c.len_utf16() as u32)
        .sum()
}

enum Input {
    Click(f32, f32),
    Wheel(f32),
    Settings,
}

thread_local! {
    static INPUT: RefCell<Vec<Input>> = const { RefCell::new(Vec::new()) };
}

struct Overlay {
    app: AppHandle,
    hwnd: HWND,
    target: ID2D1DCRenderTarget,
    brush: ID2D1SolidColorBrush,
    soft: ID2D1SolidColorBrush,
    fresh: ID2D1SolidColorBrush,
    reveal: Anim,
    sweep: Option<ID2D1LinearGradientBrush>,
    fonts: Fonts,
    canvas: Option<Canvas>,
    colors: Colors,
    place: Placement,
    on_screen: bool,
    state: &'static str,
    notice: Option<Notice>,
    ready: Option<Instant>,
    loading: Option<Instant>,
    load_shown: bool,
    levels: [f32; BARS],
    text: StreamTextEvent,
    speech: Option<Speech>,
    phase: StreamPhase,
    work: StreamWorkKind,
    born: Instant,
    show: Anim,
    width: Anim,
    radius: Anim,
    /// Height of the text block.
    open: Anim,
    scroll: Anim,
    pinned: bool,
}

impl Overlay {
    fn live(&self) -> bool {
        matches!(self.state, "streaming" | "live_notice" | "pasted")
    }

    fn notice_shown(&self) -> Option<&Notice> {
        self.notice
            .as_ref()
            .filter(|_| matches!(self.state, "notice" | "live_notice"))
    }

    fn handle(&mut self, msg: Msg) {
        match msg {
            Msg::Show(state, place) => {
                let starts = matches!(state, "recording" | "streaming");
                let was_live = self.live();
                let was_hidden = !self.on_screen || self.show.target() == 0.0;
                self.state = state;
                self.place = place;
                if !matches!(state, "notice" | "live_notice") {
                    self.notice = None;
                }
                if starts {
                    self.ready = None;
                    self.scroll.jump(0.0);
                    self.levels = [0.0; BARS];
                    self.set_text(StreamTextEvent {
                        committed: String::new(),
                        tentative: String::new(),
                    });
                }
                if state == "streaming" {
                    self.phase = StreamPhase::Listening;
                    self.work = StreamWorkKind::Transcribing;
                    self.load_shown = false;
                    self.pinned = true;
                }
                self.refresh_look();
                let (width, radius, open) = self.shape();
                if starts || was_hidden || was_live != self.live() {
                    self.born = Instant::now();
                    self.width.jump(width);
                    self.radius.jump(radius);
                    self.open.jump(open);
                    if !self.on_screen {
                        self.show.jump(0.0);
                    }
                }
                self.show.go(1.0, 200);
            }
            Msg::Move(place) if place.live == self.place.live => self.place = place,
            Msg::Move(_) => {}
            Msg::Notice(notice) => self.notice = Some(notice),
            Msg::Hide => {
                self.ready = None;
                self.show.go(0.0, if self.state == "pasted" { 320 } else { 180 });
            }
            Msg::Ready => {
                self.ready = Some(Instant::now());
                if self.state == "streaming" && !self.has_text() {
                    self.speech = self.lay_out_speech(0);
                }
            }
            Msg::Levels(levels) => {
                for (bar, level) in self.levels.iter_mut().zip(levels) {
                    let gain = if level > *bar { 0.72 } else { 0.25 };
                    *bar += (level.clamp(0.0, 1.0) - *bar) * gain;
                }
            }
            Msg::Text(text) if self.state == "streaming" && self.show.target() > 0.0 => {
                self.set_text(text);
            }
            Msg::Pasted(committed) if self.state == "streaming" && self.working() => {
                self.state = "pasted";
                self.set_text(StreamTextEvent { committed, tentative: String::new() });
            }
            Msg::Text(_) | Msg::Pasted(_) => {}
            Msg::Phase(event) => {
                self.phase = event.phase;
                if let Some(kind) = event.kind {
                    self.work = kind;
                }
            }
            Msg::Model(loading) => self.loading = loading.then(Instant::now),
            Msg::Look => self.refresh_look(),
        }
    }

    fn refresh_look(&mut self) {
        self.colors = if super::is_dark(&self.app) {
            DARK
        } else {
            LIGHT
        };
        self.sweep = self.voice_gradient().ok();
        self.speech = self.lay_out_speech(u32::MAX);
    }

    fn set_text(&mut self, text: StreamTextEvent) {
        if self.text.committed == text.committed && self.text.tentative == text.tentative {
            return;
        }
        let stable = stable_units(&self.text, &text);
        self.text = text;
        self.speech = self.lay_out_speech(stable);
        self.reveal.jump(0.0);
        self.reveal.go(1.0, 115);
    }

    fn has_text(&self) -> bool {
        !self.text.committed.is_empty() || !self.text.tentative.is_empty()
    }

    fn working(&self) -> bool {
        match self.state {
            "streaming" => self.phase == StreamPhase::Working,
            state => matches!(state, "transcribing" | "processing"),
        }
    }

    /// Listening, a slow load or a notice before the first words.
    fn stand_in(&self) -> Option<String> {
        if self.has_text() {
            return None;
        }
        if self.state == "live_notice" {
            return self.notice_shown().and_then(|n| notice_text::text(n).1);
        }
        let slow = self.loading.is_some_and(|since| since.elapsed() >= SLOW_LOAD);
        if self.state != "streaming" || self.working() {
            return None;
        }
        if slow {
            return Some(t("overlay.loadingModel").to_string());
        }
        self.ready.map(|_| t("overlay.listening").to_string())
    }

    fn lay_out_speech(&self, stable: u32) -> Option<Speech> {
        let (settled, text) = match self.stand_in() {
            Some(text) => (0, text),
            None if self.has_text() => (
                self.text.committed.encode_utf16().count() as u32,
                format!("{}{}", self.text.committed, self.text.tentative),
            ),
            None => return None,
        };
        let total = text.encode_utf16().count() as u32;
        let layout = self
            .fonts
            .layout(&text, &self.fonts.speech, OPEN_WIDTH - 2.0 * TEXT_PAD.0 - 4.0)
            .ok()?;
        let (mut x, mut y) = (0.0, 0.0);
        let mut hit = DWRITE_HIT_TEST_METRICS::default();
        unsafe {
            if i18n::is_rtl() {
                let _ = layout.SetReadingDirection(DWRITE_READING_DIRECTION_RIGHT_TO_LEFT);
            }
            // Attach each effect once. Only brush opacity changes between frames.
            let fresh = stable.max(settled).min(total);
            for (brush, from, to) in [(&self.soft, settled, fresh), (&self.fresh, fresh, total)] {
                if from < to {
                    let effect: windows::core::IUnknown = brush.cast().ok()?;
                    layout.SetDrawingEffect(&effect, DWRITE_TEXT_RANGE {
                        startPosition: from,
                        length: to - from,
                    }).ok()?;
                }
            }
            let _ = layout.HitTestTextPosition(total, false, &mut x, &mut y, &mut hit);
        }
        Some(Speech {
            height: size_of_layout(&layout).1,
            layout,
            caret: (x, y),
        })
    }

    fn label(&self) -> &'static str {
        if let Some(notice) = self.notice_shown() {
            return notice_text::text(notice).0;
        }
        let processing = match self.state {
            "streaming" => self.work == StreamWorkKind::Polishing,
            state => state == "processing",
        };
        if processing {
            t("overlay.processing")
        } else if self.loading.is_some() {
            t("overlay.loadingModel")
        } else {
            t("overlay.transcribing")
        }
    }

    fn label_width(&self) -> f32 {
        self.fonts
            .layout(self.label(), &self.fonts.label, 1000.0)
            .map(|l| size_of_layout(&l).0)
            .unwrap_or_default()
    }

    /// Card width, radius and text height for what it shows now.
    fn shape(&self) -> (f32, f32, f32) {
        if self.live() {
            if let Some(speech) = &self.speech {
                return (OPEN_WIDTH, 16.0, speech.height.min(TEXT_MAX) + TEXT_PAD.1);
            }
        }
        let limit = self.place.width as f32 / self.place.scale - 8.0;
        let closed = if self.notice_shown().is_some() {
            (self.label_width().ceil() + 49.0).min(limit)
        } else if self.working() {
            // Long labels in some languages need more than the usual 216.
            (self.label_width() + 92.0).clamp(216.0, limit.max(216.0))
        } else if self.live() {
            184.0
        } else {
            172.0
        };
        if !self.live() {
            return (closed, 24.0, 0.0);
        }
        if self.working() {
            (closed, 18.0, 0.0)
        } else {
            (closed, 24.0, 0.0)
        }
    }

    fn step(&mut self) {
        if self.state == "streaming" && !self.has_text() {
            let slow = self.loading.is_some_and(|since| since.elapsed() >= SLOW_LOAD);
            if self.load_shown != slow || (self.working() && self.speech.is_some()) {
                self.load_shown = slow;
                self.speech = self.lay_out_speech(0);
            }
        }
        let (width, radius, open) = self.shape();
        self.width.go(width, MORPH_MS);
        self.radius.go(radius, MORPH_MS);
        self.open.go(open, if self.open.target() > 0.0 { 120 } else { MORPH_MS });
        let over = self.overflow();
        if self.pinned {
            self.scroll.go(over, 150);
        } else if self.scroll.target() > over {
            self.scroll.jump(over);
        }
    }

    fn overflow(&self) -> f32 {
        self.speech
            .as_ref()
            .map_or(0.0, |s| (s.height - TEXT_MAX).max(0.0))
    }

    /// Where the card is, in the window's logical units.
    fn card(&self) -> D2D_RECT_F {
        let (w, h) = (
            self.place.width as f32 / self.place.scale,
            self.place.height as f32 / self.place.scale,
        );
        let width = self.width.value();
        let height = ROW + self.open.value();
        let y = if self.place.top { 1.0 } else { h - height - 1.0 };
        rect((w - width) / 2.0, y, width, height)
    }

    fn input(&mut self, input: Input) {
        match input {
            Input::Settings => {
                crate::tray::refresh_tray_icon(&self.app);
                self.refresh_look();
                super::repaint();
            }
            Input::Wheel(delta) => {
                let y = (self.scroll.value() - delta * 40.0).clamp(0.0, self.overflow());
                self.pinned = self.overflow() - y <= 16.0;
                self.scroll.jump(y);
            }
            Input::Click(x, y) => {
                let (x, y) = (x / self.place.scale, y / self.place.scale);
                let card = self.card();
                if self.notice_shown().is_some() {
                    crate::overlay::dismiss_overlay_notice(&self.app);
                    return;
                }
                let row = if self.place.top {
                    card.top
                } else {
                    card.bottom - ROW
                };
                let inside = if i18n::is_rtl() {
                    x < card.left + 38.0
                } else {
                    x > card.right - 38.0
                };
                if self.state != "pasted" && inside && y >= row && y <= row + ROW {
                    let app = self.app.clone();
                    // Cancelling can wait for the engine; don't hold the window.
                    std::thread::spawn(move || crate::utils::cancel_current_operation(&app));
                }
            }
        }
    }

    fn paint(&mut self) -> Result<()> {
        let size = (self.place.width.max(1), self.place.height.max(1));
        if self.canvas.as_ref().is_none_or(|c| c.size != size) {
            self.canvas = Some(Canvas::new(size)?);
        }
        let dc = self.canvas.as_ref().map(|c| c.dc).unwrap_or_default();
        let mut shown = self.show.value();
        if self.state == "pasted" {
            // Keep the check visible during the fade without delaying the paste.
            shown = shown.powf(0.25);
        }
        unsafe {
            self.target.BindDC(
                dc,
                &RECT {
                    left: 0,
                    top: 0,
                    right: size.0,
                    bottom: size.1,
                },
            )?;
            self.target.BeginDraw();
            self.target.Clear(Some(&color(0, 0.0)));
            let s = self.place.scale;
            let pop = if !self.live() {
                1.0
            } else if self.show.target() > 0.5 {
                0.95 + 0.05 * shown
            } else {
                0.96 + 0.04 * shown
            };
            let card = self.card();
            let (cx, cy) = (
                (card.left + card.right) / 2.0,
                if self.place.top { card.top } else { card.bottom },
            );
            self.target.SetTransform(&Matrix3x2 {
                M11: s * pop,
                M12: 0.0,
                M21: 0.0,
                M22: s * pop,
                M31: cx * s * (1.0 - pop),
                M32: cy * s * (1.0 - pop),
            });
            self.draw(card)?;
            self.target.EndDraw(None, None)?;

            let at = POINT {
                x: self.place.x,
                y: self.place.y,
            };
            UpdateLayeredWindow(
                self.hwnd,
                None,
                Some(&at),
                Some(&SIZE {
                    cx: size.0,
                    cy: size.1,
                }),
                Some(dc),
                Some(&POINT::default()),
                COLORREF(0),
                Some(&BLENDFUNCTION {
                    BlendOp: AC_SRC_OVER as u8,
                    BlendFlags: 0,
                    SourceConstantAlpha: (shown * 255.0).round() as u8,
                    AlphaFormat: AC_SRC_ALPHA as u8,
                }),
                ULW_ALPHA,
            )?;
            if !self.on_screen {
                self.on_screen = true;
                SetWindowPos(
                    self.hwnd,
                    Some(HWND_TOPMOST),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
                )?;
            }
        }
        Ok(())
    }

    fn fill(&self, area: D2D_RECT_F, radius: f32, rgb: u32, alpha: f32) {
        unsafe {
            self.brush.SetColor(&color(rgb, alpha));
            self.target.FillRoundedRectangle(
                &D2D1_ROUNDED_RECT {
                    rect: area,
                    radiusX: radius,
                    radiusY: radius,
                },
                &self.brush,
            );
        }
    }

    fn line(&self, a: (f32, f32), b: (f32, f32), width: f32) {
        unsafe {
            self.target.DrawLine(
                Vector2 { X: a.0, Y: a.1 },
                Vector2 { X: b.0, Y: b.1 },
                &self.brush,
                width,
                None,
            );
        }
    }

    fn peak(&self) -> f32 {
        self.levels.iter().copied().fold(0.0, f32::max).min(1.0)
    }

    fn voice_gradient(&self) -> Result<ID2D1LinearGradientBrush> {
        let accent = self.colors.primary;
        let stops = [
            (0.0, accent, 0.0),
            (0.20, accent, 0.3),
            (0.34, 0xff9861, 0.9),
            (0.42, 0xfff5ec, 1.0),
            (0.49, accent, 1.0),
            (0.78, accent, 0.0),
            (0.94, 0xffffff, 0.7),
            (1.0, 0xffffff, 0.2),
        ].map(|(position, rgb, alpha)| D2D1_GRADIENT_STOP {
            position,
            color: color(rgb, alpha),
        });
        unsafe {
            let stops = self.target.CreateGradientStopCollection(
                &stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_MIRROR,
            )?;
            self.target.CreateLinearGradientBrush(
                &D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                    startPoint: Vector2::default(),
                    endPoint: Vector2 { X: OPEN_WIDTH, Y: 0.0 },
                },
                None,
                &stops,
            )
        }
    }

    fn draw(&self, card: D2D_RECT_F) -> Result<()> {
        let c = self.colors;
        let radius = self.radius.value().min((card.bottom - card.top) / 2.0);
        self.fill(card, radius, c.surface, if self.live() { 0.88 } else { 0.96 });
        let edge = rect(
            card.left + 0.5,
            card.top + 0.5,
            card.right - card.left - 1.0,
            card.bottom - card.top - 1.0,
        );
        unsafe {
            self.brush.SetColor(&color(c.border, 1.0));
            let outline = D2D1_ROUNDED_RECT {
                rect: edge,
                radiusX: radius - 0.5,
                radiusY: radius - 0.5,
            };
            self.target.DrawRoundedRectangle(&outline, &self.brush, 1.0, None);
            if self.state == "streaming" && self.ready.is_some() && !self.working() {
                if let Some(sweep) = &self.sweep {
                    let moving = animations_on();
                    let level = self.peak();
                    let phase = if moving { (self.born.elapsed().as_secs_f32() / 1.8) % 2.0 } else { 0.0 };
                    let x = card.left + (phase - 0.36) * OPEN_WIDTH;
                    sweep.SetStartPoint(Vector2 { X: x, Y: card.top });
                    sweep.SetEndPoint(Vector2 { X: x + OPEN_WIDTH, Y: card.top + 84.0 });
                    // Reuse the rim's brush for a softer reflection across the glass.
                    sweep.SetOpacity(0.065 + 0.055 * level);
                    self.target.FillRoundedRectangle(&outline, sweep);
                    self.brush.SetColor(&color(0xffffff, 0.14));
                    let inset = D2D1_ROUNDED_RECT {
                        rect: rect(edge.left + 1.5, edge.top + 1.5,
                            edge.right - edge.left - 3.0, edge.bottom - edge.top - 3.0),
                        radiusX: radius - 2.0,
                        radiusY: radius - 2.0,
                    };
                    self.target.DrawRoundedRectangle(&inset, &self.brush, 1.0, None);
                    sweep.SetOpacity(if moving { 0.72 + 0.28 * level } else { 0.6 });
                    self.target.DrawRoundedRectangle(&outline, sweep, 1.6, None);
                }
            }
        }
        let row = if self.place.top {
            card.top
        } else {
            card.bottom - ROW
        };
        self.draw_speech(card, row)?;
        self.draw_row(card, row)
    }

    fn draw_speech(&self, card: D2D_RECT_F, row: f32) -> Result<()> {
        let open = self.open.value();
        if open < 1.0 {
            return Ok(());
        }
        let c = self.colors;
        let middle = (card.left + card.right) / 2.0;
        let left = middle - OPEN_WIDTH / 2.0 + TEXT_PAD.0;
        let seen = (open - TEXT_PAD.1).max(0.0);
        let top = if self.place.top {
            row + ROW
        } else {
            card.top + TEXT_PAD.1
        };
        let clip = rect(
            card.left + 1.0,
            top,
            card.right - card.left - 2.0,
            seen.min(card.bottom - top),
        );
        let reading = self.state == "streaming" && !self.working();
        let scroll = self.scroll.value();
        unsafe {
            self.target
                .PushAxisAlignedClip(&clip, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
            let mut caret = (0.0, 0.0);
            if let Some(speech) = &self.speech {
                caret = speech.caret;
                self.brush.SetColor(&color(c.text, 1.0));
                let ink = if self.has_text() { c.primary } else { c.muted };
                self.soft.SetColor(&color(ink, 1.0));
                self.fresh.SetColor(&color(ink, 0.38 + 0.62 * self.reveal.value()));
                self.target.DrawTextLayout(
                    Vector2 {
                        X: left,
                        Y: top - scroll,
                    },
                    &speech.layout,
                    &self.brush,
                    D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT,
                );
            }
            let blink = self.born.elapsed().as_secs_f32() % 1.05 < 0.525 || !animations_on();
            if reading && self.has_text() && (blink || self.reveal.moving()) {
                self.fill(
                    rect(left + caret.0 + 1.0, top - scroll + caret.1 + 2.5, 2.0, 15.0),
                    1.0,
                    c.primary,
                    1.0,
                );
            }
            if scroll > 0.5 {
                // Older lines fade out under the top edge.
                let stops = self.target.CreateGradientStopCollection(
                    &[
                        D2D1_GRADIENT_STOP {
                            position: 0.0,
                            color: color(c.surface, 1.0),
                        },
                        D2D1_GRADIENT_STOP {
                            position: 1.0,
                            color: color(c.surface, 0.0),
                        },
                    ],
                    D2D1_GAMMA_2_2,
                    D2D1_EXTEND_MODE_CLAMP,
                )?;
                let fade = self.target.CreateLinearGradientBrush(
                    &D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                        startPoint: Vector2 { X: 0.0, Y: top },
                        endPoint: Vector2 {
                            X: 0.0,
                            Y: top + 18.0,
                        },
                    },
                    None,
                    &stops,
                )?;
                self.target
                    .FillRectangle(&rect(clip.left, top, clip.right - clip.left, 18.0), &fade);
            }
            self.target.PopAxisAlignedClip();
        }
        Ok(())
    }

    fn draw_text(&self, text: &str, format: &IDWriteTextFormat, at: (f32, f32), anchor: f32, rgb: u32) -> Result<()> {
        let layout = self.fonts.layout(text, format, 1000.0)?;
        let (w, h) = size_of_layout(&layout);
        unsafe {
            self.brush.SetColor(&color(rgb, 1.0));
            self.target.DrawTextLayout(
                Vector2 {
                    X: at.0 - w * anchor,
                    Y: at.1 - h / 2.0,
                },
                &layout,
                &self.brush,
                D2D1_DRAW_TEXT_OPTIONS_NONE,
            );
        }
        Ok(())
    }

    fn draw_row(&self, card: D2D_RECT_F, row: f32) -> Result<()> {
        let c = self.colors;
        let y = row + ROW / 2.0;
        let middle = (card.left + card.right) / 2.0;
        let rtl = i18n::is_rtl();
        // Distances from the reading side, so right-to-left languages mirror.
        let start = |d: f32| if rtl { card.right - d } else { card.left + d };
        let end = |d: f32| if rtl { card.left + d } else { card.right - d };
        let clock = if animations_on() {
            self.born.elapsed().as_secs_f32()
        } else {
            0.0
        };
        let dot = |x: f32, r: f32, rgb: u32, alpha: f32| {
            self.fill(rect(x - r, y - r, 2.0 * r, 2.0 * r), r, rgb, alpha)
        };

        if let Some(notice) = self.notice_shown() {
            let tone = match notice.level {
                NoticeLevel::Error => c.danger,
                NoticeLevel::Warning => c.warning,
            };
            let x = start(21.0);
            dot(x, 8.0, tone, 1.0);
            self.fill(rect(x - 0.9, y - 4.2, 1.8, 5.0), 0.9, c.surface, 1.0);
            self.fill(rect(x - 1.0, y + 2.2, 2.0, 2.0), 1.0, c.surface, 1.0);
            let anchor = if rtl { 1.0 } else { 0.0 };
            return self.draw_text(self.label(), &self.fonts.label, (start(36.0), y), anchor, c.text);
        }

        if self.state == "pasted" {
            dot(middle, 10.0, c.primary, 1.0);
            unsafe { self.brush.SetColor(&color(c.surface, 1.0)) };
            self.line((middle - 4.5, y), (middle - 1.0, y + 3.5), 2.0);
            self.line((middle - 1.5, y + 3.5), (middle + 5.0, y - 3.5), 2.0);
            return Ok(());
        }

        if self.working() {
            let (x, r) = (start(21.0), 5.5);
            let turn = clock / 0.7 * std::f32::consts::TAU;
            for i in 0..24 {
                let angle = turn + i as f32 / 24.0 * std::f32::consts::TAU * 0.75;
                let next = angle + std::f32::consts::TAU * 0.75 / 24.0 + 0.02;
                unsafe {
                    self.brush
                        .SetColor(&color(c.primary, (i + 1) as f32 / 24.0));
                }
                self.line(
                    (x + r * angle.cos(), y + r * angle.sin()),
                    (x + r * next.cos(), y + r * next.sin()),
                    2.0,
                );
            }
            self.draw_text(self.label(), &self.fonts.label, (middle, y), 0.5, c.text)?;
        } else {
            let ready = self.ready.is_some();
            let pulse = 0.5 + 0.5 * (clock / 1.9 * std::f32::consts::TAU).cos();
            if ready {
                let level = self.peak();
                let halo = if animations_on() { 6.0 + 5.0 * level + 2.0 * pulse } else { 6.0 };
                dot(start(20.0), halo + 3.0, c.primary, 0.045 + 0.045 * level);
                dot(start(20.0), halo, c.primary, 0.14 + 0.08 * pulse);
                dot(start(20.0), 3.5, c.primary, 0.65 + 0.35 * pulse);
            } else {
                dot(start(20.0), 3.5, c.muted, 0.6);
            }
            let left = middle - (BARS as f32 * 7.0 - 3.0) / 2.0;
            for (i, level) in self.levels.iter().enumerate() {
                let (h, rgb, alpha) = if ready {
                    let crest = (clock * 8.0 - i as f32 * 0.77).sin();
                    let amplitude = level.max(0.0).sqrt();
                    let h = 3.0 + amplitude * (18.0 + 3.0 * crest);
                    (h, c.primary, 0.72 + 0.28 * amplitude)
                } else {
                    // A pulse from the centre outwards until samples arrive.
                    let away = (i as f32 - (BARS / 2) as f32).abs() * 0.075;
                    let wave = ((clock - away) / 0.9 * std::f32::consts::TAU).sin().max(0.0);
                    (6.0, c.muted, 0.35 + 0.5 * wave)
                };
                let x = left + i as f32 * 7.0;
                if ready && self.live() {
                    self.fill(rect(x - 1.5, y - h / 2.0 - 2.0, 7.0, h + 4.0), 3.5, rgb, 0.11);
                }
                self.fill(rect(x, y - h / 2.0, 4.0, h), 2.0, rgb, alpha);
            }
            if self.live() && self.open.value() > 16.0 {
                let seconds = self.ready.map_or(0, |since| since.elapsed().as_secs());
                let anchor = if rtl { 0.0 } else { 1.0 };
                self.draw_text(
                    &format!("{}:{:02}", seconds / 60, seconds % 60),
                    &self.fonts.timer,
                    (end(38.0), y),
                    anchor,
                    c.muted,
                )?;
            }
        }

        let x = end(20.0);
        dot(x, 11.0, c.muted, 0.10);
        unsafe { self.brush.SetColor(&color(c.muted, 1.0)) };
        self.line((x - 4.0, y - 4.0), (x + 4.0, y + 4.0), 1.6);
        self.line((x + 4.0, y - 4.0), (x - 4.0, y + 4.0), 1.6);
        Ok(())
    }

    fn hide(&mut self) {
        self.on_screen = false;
        self.notice = None;
        self.canvas = None;
        self.set_text(StreamTextEvent {
            committed: String::new(),
            tentative: String::new(),
        });
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_HIDE);
        }
    }
}

extern "system" fn window_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let push = |input| INPUT.with(|queue| queue.borrow_mut().push(input));
    match msg {
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_LBUTTONUP => push(Input::Click(
            (l.0 & 0xffff) as i16 as f32,
            ((l.0 >> 16) & 0xffff) as i16 as f32,
        )),
        WM_MOUSEWHEEL => push(Input::Wheel(((w.0 >> 16) & 0xffff) as i16 as f32 / 120.0)),
        WM_SETTINGCHANGE => push(Input::Settings),
        _ => return unsafe { DefWindowProcW(hwnd, msg, w, l) },
    }
    LRESULT(0)
}

fn run(app: AppHandle, rx: mpsc::Receiver<Msg>) -> Result<()> {
    unsafe {
        let instance = GetModuleHandleW(None)?;
        let class = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: instance.into(),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            lpszClassName: w!("AlvueloOverlay"),
            ..Default::default()
        };
        RegisterClassW(&class);
        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            class.lpszClassName,
            w!("Alvuelo"),
            WS_POPUP,
            0,
            0,
            1,
            1,
            None,
            None,
            Some(instance.into()),
            None,
        )?;
        let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
        let target = factory.CreateDCRenderTarget(&D2D1_RENDER_TARGET_PROPERTIES {
            // A few shapes in a tiny window: the CPU draws them in well under a
            // millisecond, and the GPU stays free for the model.
            r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 96.0,
            dpiY: 96.0,
            ..Default::default()
        })?;
        target.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
        let brush = target.CreateSolidColorBrush(&color(0, 1.0), None)?;
        let soft = target.CreateSolidColorBrush(&color(0, 1.0), None)?;
        let fresh = target.CreateSolidColorBrush(&color(0, 1.0), None)?;
        let mut overlay = Overlay {
            app,
            hwnd,
            target,
            brush,
            soft,
            fresh,
            reveal: Anim::new(1.0),
            sweep: None,
            fonts: Fonts::new()?,
            canvas: None,
            colors: LIGHT,
            place: Placement {
                x: 0,
                y: 0,
                width: 1,
                height: 1,
                scale: 1.0,
                top: false,
                live: false,
            },
            on_screen: false,
            state: "recording",
            notice: None,
            ready: None,
            loading: None,
            load_shown: false,
            levels: [0.0; BARS],
            text: StreamTextEvent {
                committed: String::new(),
                tentative: String::new(),
            },
            speech: None,
            phase: StreamPhase::Listening,
            work: StreamWorkKind::Transcribing,
            born: Instant::now(),
            show: Anim::new(0.0),
            width: Anim::new(172.0),
            radius: Anim::new(24.0),
            open: Anim::new(0.0),
            scroll: Anim::new(0.0),
            pinned: true,
        };
        WINDOW.store(hwnd.0 as isize, Ordering::Release);

        let mut msg = MSG::default();
        let mut failed = false;
        loop {
            let frame = Instant::now();
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                if msg.message == WM_QUIT {
                    return Ok(());
                }
                DispatchMessageW(&msg);
            }
            while let Ok(msg) = rx.try_recv() {
                overlay.handle(msg);
            }
            for input in INPUT.with(|queue| std::mem::take(&mut *queue.borrow_mut())) {
                overlay.input(input);
            }
            let wanted = overlay.show.target() > 0.0 || overlay.show.moving();
            if wanted {
                overlay.step();
                // A failure here must never stop a dictation.
                if let Err(e) = overlay.paint() {
                    if !failed {
                        log::error!("Could not draw the recording overlay: {e}");
                    }
                    failed = true;
                }
                let _ = DwmFlush();
                // With the screen off, DwmFlush returns at once.
                if let Some(rest) = Duration::from_millis(6).checked_sub(frame.elapsed()) {
                    std::thread::sleep(rest);
                }
            } else {
                if overlay.on_screen {
                    overlay.hide();
                }
                let _ = WaitMessage();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn revisions_only_reveal_changed_utf16_units() {
        let text = |a: &str, b: &str| StreamTextEvent {
            committed: a.into(),
            tentative: b.into(),
        };
        let old = text("🪽", " café");
        assert_eq!(stable_units(&old, &text("🪽 café", " y té")), 7);
        assert_eq!(stable_units(&old, &text("🪽 ca", "sa")), 5);
        assert_eq!(stable_units(&old, &text("", "🎧")), 0);
        assert_eq!(stable_units(&text("你好", "。"), &text("你好。", "")), 3);
    }
}
