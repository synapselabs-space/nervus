//! The drawing surface: a plain picture in memory that Direct2D and the waves draw into.
//! Direct2D runs in software on purpose. A graphics driver alone takes more memory than all of Nervus.

use crate::waves::Area;
use std::cell::RefCell;
use std::collections::HashMap;
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::core::{BOOL, HSTRING, Interface, Result, w};
use windows_numerics::{Matrix3x2, Vector2};

pub const BG: u32 = 0x0C1011;
pub const SIDE: u32 = 0x101516;
pub const CARD: u32 = 0x171C1E;
pub const PANEL: u32 = 0x222B2C;
pub const LINE: u32 = 0x303A3A;
pub const MINT: u32 = 0x83F0CD;
pub const BLUE: u32 = 0x97CFE3;
pub const GOLD: u32 = 0xF5C78D;
pub const LILAC: u32 = 0xB3C5FF;
pub const RED: u32 = 0xFF9480;
pub const WHITE: u32 = 0xF6F8F5;
pub const DIM: u32 = 0xABB9B9;
pub const FAINT: u32 = 0x859995;
pub const ACCENT: u32 = 0x203D36;

static MANROPE: &[u8] = include_bytes!("../assets/Manrope.ttf");
static SYNAPSE: &[u8] = include_bytes!("../assets/synapse.png");

/// The colour between two others, `t` from 0 to 1.
pub fn blend(from: u32, to: u32, t: f32) -> u32 {
    let part = |shift: u32| {
        let (a, b) = (((from >> shift) & 255) as f32, ((to >> shift) & 255) as f32);
        ((a + (b - a) * t.clamp(0.0, 1.0)).round() as u32) << shift
    };
    part(16) | part(8) | part(0)
}

/// Weight and family of a text.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Font {
    Text,
    Bold,
    Mono,
    Icon,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Align {
    Left,
    Center,
    Right,
}

fn color(rgb: u32, alpha: f32) -> D2D1_COLOR_F {
    let part = |shift: u32| ((rgb >> shift) & 255) as f32 / 255.0;
    D2D1_COLOR_F { r: part(16), g: part(8), b: part(0), a: alpha }
}

fn at(x: f32, y: f32) -> Vector2 {
    Vector2 { X: x, Y: y }
}

/// Fonts and factories. They are created once per window and freed with it.
struct Tools {
    d2d: ID2D1Factory,
    write: IDWriteFactory5,
    loader: IDWriteInMemoryFontFileLoader,
    manrope: IDWriteFontCollection1,
    icons: &'static str,
    mono: &'static str,
    formats: RefCell<HashMap<(u32, Font, Align), IDWriteTextFormat>>,
}

impl Drop for Tools {
    fn drop(&mut self) {
        unsafe {
            let _ = self.write.UnregisterFontFileLoader(&self.loader);
        }
    }
}

impl Tools {
    fn new() -> Result<Self> {
        unsafe {
            let d2d = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let write: IDWriteFactory5 = DWriteCreateFactory(DWRITE_FACTORY_TYPE_ISOLATED)?;
            let loader = write.CreateInMemoryFontFileLoader()?;
            write.RegisterFontFileLoader(&loader)?;
            let file = loader.CreateInMemoryFontFileReference(&write, MANROPE.as_ptr().cast(), MANROPE.len() as u32, None)?;
            let set = write.CreateFontSetBuilder()?;
            set.AddFontFile(&file)?;
            let manrope = write.CreateFontCollectionFromFontSet(&set.CreateFontSet()?)?;
            let mut system = None;
            write.cast::<IDWriteFactory>()?.GetSystemFontCollection(&mut system, false)?;
            let has = |name: &str| {
                let (mut index, mut exists) = (0, BOOL(0));
                system.as_ref().is_some_and(|s| s.FindFamilyName(&HSTRING::from(name), &mut index, &mut exists).is_ok()) && exists.as_bool()
            };
            // Windows 10 has the older names of both.
            let icons = if has("Segoe Fluent Icons") { "Segoe Fluent Icons" } else { "Segoe MDL2 Assets" };
            let mono = if has("Cascadia Mono") { "Cascadia Mono" } else { "Consolas" };
            Ok(Self { d2d, write, loader, manrope, icons, mono, formats: RefCell::default() })
        }
    }

    fn format(&self, size: f32, font: Font, align: Align) -> Result<IDWriteTextFormat> {
        let key = ((size * 8.0) as u32, font, align);
        if let Some(format) = self.formats.borrow().get(&key) {
            return Ok(format.clone());
        }
        let own: Option<IDWriteFontCollection> = matches!(font, Font::Text | Font::Bold).then(|| self.manrope.cast()).transpose()?;
        let name = match font {
            Font::Text | Font::Bold => "Manrope",
            Font::Mono => self.mono,
            Font::Icon => self.icons,
        };
        let weight = match font {
            Font::Bold => DWRITE_FONT_WEIGHT_BOLD,
            Font::Icon => DWRITE_FONT_WEIGHT_NORMAL,
            Font::Text | Font::Mono => DWRITE_FONT_WEIGHT_MEDIUM,
        };
        unsafe {
            let factory: IDWriteFactory = self.write.cast()?;
            let format = factory.CreateTextFormat(&HSTRING::from(name), own.as_ref(), weight, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, size, w!("en-us"))?;
            format.SetTextAlignment(match align {
                Align::Left => DWRITE_TEXT_ALIGNMENT_LEADING,
                Align::Center => DWRITE_TEXT_ALIGNMENT_CENTER,
                Align::Right => DWRITE_TEXT_ALIGNMENT_TRAILING,
            })?;
            format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            let dots = factory.CreateEllipsisTrimmingSign(&format)?;
            format.SetTrimming(&DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, ..Default::default() }, &dots)?;
            self.formats.borrow_mut().insert(key, format.clone());
            Ok(format)
        }
    }

    fn layout(&self, text: &str, size: f32, font: Font, width: f32, wrap: bool) -> Result<(IDWriteTextLayout, DWRITE_TEXT_METRICS)> {
        let wide: Vec<u16> = text.encode_utf16().collect();
        let mut metrics = DWRITE_TEXT_METRICS::default();
        unsafe {
            let layout = self.write.CreateTextLayout(&wide, &self.format(size, font, Align::Left)?, width, 10_000.0)?;
            if wrap {
                layout.SetWordWrapping(DWRITE_WORD_WRAPPING_WRAP)?;
            }
            layout.GetMetrics(&mut metrics)?;
            Ok((layout, metrics))
        }
    }
}

/// Memory picture with a device context, so GDI can copy it to the window.
struct Picture {
    dc: HDC,
    bitmap: HBITMAP,
    before: HGDIOBJ,
    bits: *mut u32,
    width: i32,
    height: i32,
}

impl Picture {
    fn new(width: i32, height: i32) -> Result<Self> {
        let header = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: width, biHeight: -height, biPlanes: 1, biBitCount: 32, ..Default::default() };
        let info = BITMAPINFO { bmiHeader: header, ..Default::default() };
        unsafe {
            let dc = CreateCompatibleDC(None);
            let mut bits = std::ptr::null_mut();
            let bitmap = match CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0) {
                Ok(bitmap) => bitmap,
                Err(e) => {
                    let _ = DeleteDC(dc);
                    return Err(e);
                }
            };
            let before = SelectObject(dc, bitmap.into());
            Ok(Self { dc, bitmap, before, bits: bits.cast(), width, height })
        }
    }
}

impl Drop for Picture {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.before);
            let _ = DeleteObject(self.bitmap.into());
            let _ = DeleteDC(self.dc);
        }
    }
}

pub struct Gfx {
    target: ID2D1DCRenderTarget,
    brush: ID2D1SolidColorBrush,
    synapse: Option<(i32, ID2D1Bitmap)>,
    picture: Picture,
    tools: Tools,
    pub scale: f32,
    /// Everything is drawn relative to this point.
    pub origin: (f32, f32),
    /// Only this part of the window is drawn again, in logical pixels.
    pub limit: Option<D2D_RECT_F>,
}

impl Gfx {
    pub fn new(width: i32, height: i32, scale: f32) -> Result<Self> {
        let tools = Tools::new()?;
        let properties = D2D1_RENDER_TARGET_PROPERTIES {
            r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
            pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_IGNORE },
            dpiX: 96.0,
            dpiY: 96.0,
            ..Default::default()
        };
        unsafe {
            let target = tools.d2d.CreateDCRenderTarget(&properties)?;
            target.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            let brush = target.CreateSolidColorBrush(&color(WHITE, 1.0), None)?;
            let picture = Picture::new(width.max(1), height.max(1))?;
            Ok(Self { target, brush, synapse: None, picture, tools, scale, origin: (0.0, 0.0), limit: None })
        }
    }

    pub fn resize(&mut self, width: i32, height: i32, scale: f32) -> Result<()> {
        if (self.picture.width, self.picture.height) != (width.max(1), height.max(1)) {
            self.picture = Picture::new(width.max(1), height.max(1))?;
        }
        self.scale = scale;
        Ok(())
    }

    /// Window size in logical pixels.
    pub fn size(&self) -> (f32, f32) {
        (self.picture.width as f32 / self.scale, self.picture.height as f32 / self.scale)
    }

    pub fn whole(&self) -> Area {
        Area { left: 0, top: 0, right: self.picture.width, bottom: self.picture.height }
    }

    /// Logical rectangle relative to the origin, in pixels.
    pub fn pixels_of(&self, x: f32, y: f32, w: f32, h: f32) -> Area {
        let px = |v: f32| (v * self.scale).round() as i32;
        let (x, y) = (x + self.origin.0, y + self.origin.1);
        Area { left: px(x), top: px(y), right: px(x + w), bottom: px(y + h) }
    }

    /// Pixels of the window as logical pixels.
    pub fn logical(&self, area: Area) -> D2D_RECT_F {
        let v = |pixel: i32| pixel as f32 / self.scale;
        D2D_RECT_F { left: v(area.left), top: v(area.top), right: v(area.right), bottom: v(area.bottom) }
    }

    /// Runs Direct2D drawing between begin and end, in logical pixels.
    pub fn paint(&mut self, draw: impl FnOnce(&mut Self)) -> Result<()> {
        let whole = RECT { left: 0, top: 0, right: self.picture.width, bottom: self.picture.height };
        unsafe {
            self.target.BindDC(self.picture.dc, &whole)?;
            self.target.BeginDraw();
        }
        self.place(Matrix3x2::identity());
        if let Some(limit) = &self.limit {
            unsafe { self.target.PushAxisAlignedClip(limit, D2D1_ANTIALIAS_MODE_ALIASED) };
        }
        draw(self);
        if self.limit.is_some() {
            self.unclip();
        }
        unsafe { self.target.EndDraw(None, None) }
    }

    /// Direct access to the pixels and their number per row, only while nothing is being painted.
    pub fn pixels(&mut self) -> (&mut [u32], usize) {
        let (w, h) = (self.picture.width as usize, self.picture.height as usize);
        unsafe {
            let _ = GdiFlush();
            (std::slice::from_raw_parts_mut(self.picture.bits, w * h), w)
        }
    }

    pub fn show(&self, window: HDC, area: Area) {
        unsafe {
            let _ = BitBlt(window, area.left, area.top, area.width() as i32, area.height() as i32, Some(self.picture.dc), area.left, area.top, SRCCOPY);
        }
    }

    /// Applies `inner` on top of the window scale.
    fn place(&self, inner: Matrix3x2) {
        let scale = Matrix3x2 { M11: self.scale, M12: 0.0, M21: 0.0, M22: self.scale, M31: 0.0, M32: 0.0 };
        unsafe { self.target.SetTransform(&(inner * scale)) };
    }

    pub fn clip(&self, x: f32, y: f32, w: f32, h: f32) {
        unsafe { self.target.PushAxisAlignedClip(&self.rect(x, y, w, h), D2D1_ANTIALIAS_MODE_ALIASED) };
    }

    pub fn unclip(&self) {
        unsafe { self.target.PopAxisAlignedClip() };
    }

    fn rect(&self, x: f32, y: f32, w: f32, h: f32) -> D2D_RECT_F {
        let (x, y) = (x + self.origin.0, y + self.origin.1);
        D2D_RECT_F { left: x, top: y, right: x + w, bottom: y + h }
    }

    /// Nothing outside of the limit has to be drawn.
    fn seen(&self, r: &D2D_RECT_F) -> bool {
        self.limit.is_none_or(|l| r.left < l.right && r.right > l.left && r.top < l.bottom && r.bottom > l.top)
    }

    fn ink(&self, rgb: u32, alpha: f32) -> &ID2D1SolidColorBrush {
        unsafe { self.brush.SetColor(&color(rgb, alpha)) };
        &self.brush
    }

    pub fn fill(&self, x: f32, y: f32, w: f32, h: f32, rgb: u32, radius: f32) {
        self.fill_faded(x, y, w, h, rgb, radius, 1.0);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn fill_faded(&self, x: f32, y: f32, w: f32, h: f32, rgb: u32, radius: f32, alpha: f32) {
        let rounded = D2D1_ROUNDED_RECT { rect: self.rect(x, y, w, h), radiusX: radius, radiusY: radius };
        if self.seen(&rounded.rect) {
            unsafe { self.target.FillRoundedRectangle(&rounded, self.ink(rgb, alpha)) };
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn outline(&self, x: f32, y: f32, w: f32, h: f32, rgb: u32, alpha: f32, radius: f32, width: f32) {
        // Half a line inside, so one pixel lines stay sharp.
        let half = width / 2.0;
        let rounded = D2D1_ROUNDED_RECT { rect: self.rect(x + half, y + half, w - width, h - width), radiusX: radius, radiusY: radius };
        if self.seen(&rounded.rect) {
            unsafe { self.target.DrawRoundedRectangle(&rounded, self.ink(rgb, alpha), width, None) };
        }
    }

    pub fn card(&self, x: f32, y: f32, w: f32, h: f32, rgb: u32, radius: f32) {
        self.fill(x, y, w, h, rgb, radius);
        self.outline(x, y, w, h, LINE, 1.0, radius, 1.0);
    }

    /// A card with a soft light in it, the background of the live ping.
    pub fn glow_card(&self, x: f32, y: f32, w: f32, h: f32, radius: f32) {
        self.fill(x, y, w, h, 0x121F1D, radius);
        let stops = [D2D1_GRADIENT_STOP { position: 0.0, color: color(0x20463F, 1.0) }, D2D1_GRADIENT_STOP { position: 1.0, color: color(0x20463F, 0.0) }];
        let shape = D2D1_ROUNDED_RECT { rect: self.rect(x, y, w, h), radiusX: radius, radiusY: radius };
        unsafe {
            let light = self.target.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP).and_then(|stops| {
                let place = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES {
                    center: at(x + self.origin.0 + w * 0.78, y + self.origin.1 + h / 2.0),
                    gradientOriginOffset: at(0.0, 0.0),
                    radiusX: w * 0.38,
                    radiusY: h * 0.97,
                };
                self.target.CreateRadialGradientBrush(&place, None, &stops)
            });
            if let Ok(light) = light {
                self.target.FillRoundedRectangle(&shape, &light);
            }
        }
        self.outline(x, y, w, h, 0x2D4740, 1.0, radius, 1.0);
    }

    pub fn dot(&self, x: f32, y: f32, radius: f32, rgb: u32) {
        let place = D2D1_ELLIPSE { point: at(x + self.origin.0, y + self.origin.1), radiusX: radius, radiusY: radius };
        unsafe { self.target.FillEllipse(&place, self.ink(rgb, 1.0)) };
    }

    /// One line of text, cut with dots if it does not fit into `w`.
    #[allow(clippy::too_many_arguments)]
    pub fn text(&self, x: f32, y: f32, w: f32, text: &str, size: f32, font: Font, rgb: u32, align: Align) {
        self.text_faded(x, y, w, text, size, font, rgb, align, 1.0);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn text_faded(&self, x: f32, y: f32, w: f32, text: &str, size: f32, font: Font, rgb: u32, align: Align, alpha: f32) {
        let place = self.rect(x, y, w.max(0.0), size * 2.0);
        if !self.seen(&place) {
            return;
        }
        let wide: Vec<u16> = text.encode_utf16().collect();
        if let Ok(format) = self.tools.format(size, font, align) {
            unsafe { self.target.DrawText(&wide, &format, &place, self.ink(rgb, alpha), D2D1_DRAW_TEXT_OPTIONS_NONE, DWRITE_MEASURING_MODE_NATURAL) };
        }
    }

    pub fn text_width(&self, text: &str, size: f32, font: Font) -> f32 {
        self.tools.layout(text, size, font, 10_000.0, false).map_or(0.0, |(_, m)| m.widthIncludingTrailingWhitespace)
    }

    /// Text over several lines. Returns its height, without a colour it is only measured.
    pub fn paragraph(&self, x: f32, y: f32, w: f32, text: &str, size: f32, rgb: Option<u32>) -> f32 {
        let Ok((layout, metrics)) = self.tools.layout(text, size, Font::Text, w.max(20.0), true) else { return 0.0 };
        if let Some(rgb) = rgb.filter(|_| self.seen(&self.rect(x, y, w, metrics.height))) {
            unsafe { self.target.DrawTextLayout(at(x + self.origin.0, y + self.origin.1), &layout, self.ink(rgb, 1.0), D2D1_DRAW_TEXT_OPTIONS_NONE) };
        }
        metrics.height
    }

    /// A symbol of the Windows icon font, centred on the point.
    pub fn icon(&self, x: f32, y: f32, code: u16, size: f32, rgb: u32) {
        let text = String::from_utf16_lossy(&[code]);
        self.text(x - size, y - size / 2.0, size * 2.0, &text, size, Font::Icon, rgb, Align::Center);
    }

    /// Connected lines through the points.
    pub fn line(&self, points: &[(f32, f32)], rgb: u32, alpha: f32, width: f32) {
        let Some((first, rest)) = points.split_first() else { return };
        let place = |p: &(f32, f32)| at(p.0 + self.origin.0, p.1 + self.origin.1);
        let rest: Vec<_> = rest.iter().map(place).collect();
        if let Ok(path) = self.path(place(first), &rest, false) {
            unsafe { self.target.DrawGeometry(&path, self.ink(rgb, alpha), width, None) };
        }
    }

    fn path(&self, first: Vector2, rest: &[Vector2], closed: bool) -> Result<ID2D1PathGeometry> {
        unsafe {
            let path = self.tools.d2d.CreatePathGeometry()?;
            let sink = path.Open()?;
            sink.SetFillMode(D2D1_FILL_MODE_WINDING);
            sink.SetSegmentFlags(D2D1_PATH_SEGMENT_FORCE_ROUND_LINE_JOIN);
            sink.BeginFigure(first, if closed { D2D1_FIGURE_BEGIN_FILLED } else { D2D1_FIGURE_BEGIN_HOLLOW });
            sink.AddLines(rest);
            sink.EndFigure(if closed { D2D1_FIGURE_END_CLOSED } else { D2D1_FIGURE_END_OPEN });
            sink.Close()?;
            Ok(path)
        }
    }

    /// The Synapse Labs logo. It is scaled once for the size it is shown in.
    pub fn prepare_synapse(&mut self, width: f32) {
        let pixels = (width * self.scale).round() as i32;
        if self.synapse.as_ref().is_none_or(|(size, _)| *size != pixels) {
            self.synapse = self.load_synapse(pixels as u32).map(|b| (pixels, b)).ok();
        }
    }

    fn load_synapse(&self, width: u32) -> Result<ID2D1Bitmap> {
        unsafe {
            let factory: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            let stream = factory.CreateStream()?;
            stream.InitializeFromMemory(SYNAPSE)?;
            let decoder = factory.CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?;
            let frame = decoder.GetFrame(0)?;
            let (mut w, mut h) = (0, 0);
            frame.GetSize(&mut w, &mut h)?;
            let convert = factory.CreateFormatConverter()?;
            convert.Initialize(&frame, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
            let scaler = factory.CreateBitmapScaler()?;
            scaler.Initialize(&convert, width, h * width / w.max(1), WICBitmapInterpolationModeFant)?;
            let properties = D2D1_BITMAP_PROPERTIES { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: 96.0, dpiY: 96.0 };
            self.target.CreateBitmapFromWicBitmap(&scaler, Some(&properties))
        }
    }

    pub fn synapse(&self, x: f32, y: f32) {
        let Some((_, bitmap)) = &self.synapse else { return };
        let size = unsafe { bitmap.GetPixelSize() };
        // On whole pixels, so the picture is copied and not scaled again.
        let place = self.pixels_of(x, y, 0.0, 0.0);
        let (left, top) = (place.left as f32 / self.scale, place.top as f32 / self.scale);
        let rect = D2D_RECT_F { left, top, right: left + size.width as f32 / self.scale, bottom: top + size.height as f32 / self.scale };
        unsafe { self.target.DrawBitmap(bitmap, Some(&rect), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR, None) };
    }

    /// The Nervus logo in its own 512 grid, see brand/nervus-logo.svg. The parts go from 0 to 1 while it
    /// builds up: both bars, the first node and the bridge to the second one.
    #[allow(clippy::too_many_arguments)]
    pub fn emblem(&self, cx: f32, cy: f32, size: f32, alpha: f32, bars: (f32, f32), node: f32, link: f32) {
        if !self.seen(&self.rect(cx - size, cy - size, 2.0 * size, 2.0 * size)) {
            return;
        }
        let (cx, cy, z) = (cx + self.origin.0, cy + self.origin.1, size / 512.0);
        let grid = |zoom: f32| Matrix3x2 { M11: z * zoom, M12: 0.0, M21: 0.0, M22: z * zoom, M31: cx - 256.0 * z * zoom, M32: cy - 256.0 * z * zoom };
        // The gradient belongs to the tile, so it shrinks where the grid is enlarged.
        let tile = |zoom: f32| unsafe {
            let stops = [D2D1_GRADIENT_STOP { position: 0.0, color: color(0x2BD4B0, alpha) }, D2D1_GRADIENT_STOP { position: 1.0, color: color(0x066A7A, alpha) }];
            let stops = self.target.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)?;
            let put = |v: f32| 256.0 + (v - 256.0) / zoom;
            let ends = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: at(put(60.0), put(20.0)), endPoint: at(put(450.0), put(500.0)) };
            self.target.CreateLinearGradientBrush(&ends, None, &stops)
        };
        let rounded = |x: f32, y: f32, w: f32, h: f32, r: f32| D2D1_ROUNDED_RECT { rect: D2D_RECT_F { left: x, top: y, right: x + w, bottom: y + h }, radiusX: r, radiusY: r.min(h / 2.0) };
        let (Ok(outer), Ok(inner)) = (tile(1.0), tile(1.08)) else { return };
        unsafe {
            self.place(grid(1.0));
            self.target.FillRoundedRectangle(&rounded(0.0, 0.0, 512.0, 512.0, 118.0), &outer);
            self.place(grid(1.08));
            for (x, y, h) in [(135.0, 396.0 - 226.0 * bars.0, 226.0 * bars.0), (307.0, 116.0, 226.0 * bars.1)] {
                if h > 1.0 {
                    self.target.FillRoundedRectangle(&rounded(x, y, 70.0, h, 35.0), self.ink(0xFFFFFF, 0.58 * alpha));
                }
            }
            if node > 0.0 {
                self.emblem_synapse(&inner, alpha, node, link);
            }
            self.place(Matrix3x2::identity());
        }
    }

    unsafe fn emblem_synapse(&self, tile: &ID2D1LinearGradientBrush, alpha: f32, node: f32, link: f32) {
        let far = 243.25 * link;
        let turn = std::f32::consts::FRAC_1_SQRT_2;
        let mut nodes = vec![D2D1_ELLIPSE { point: at(170.0, 170.0), radiusX: 54.0 * node, radiusY: 54.0 * node }];
        if link > 0.0 {
            nodes.push(D2D1_ELLIPSE { point: at(170.0 + far * turn, 170.0 + far * turn), radiusX: 54.0, radiusY: 54.0 });
        }
        let edge = (0..=24).map(|j| {
            let along = 21.3 + (far - 42.6) * j as f32 / 24.0;
            (along, 29.0 + 254.34 - (254.34f32.powi(2) - (along - far / 2.0).powi(2)).max(0.0).sqrt())
        });
        let ring: Vec<_> = edge
            .clone()
            .chain(edge.rev().map(|(along, wide)| (along, -wide)))
            .map(|(along, wide)| at(170.0 + (along + wide) * turn, 170.0 + (along - wide) * turn))
            .collect();
        let bridge = if far > 60.0 { self.path(ring[0], &ring[1..], true).ok() } else { None };
        unsafe {
            // First the gap around the synapse, which shows the tile again, then the synapse itself.
            for n in &nodes {
                self.target.DrawEllipse(n, tile, 30.0, None);
            }
            if let Some(bridge) = &bridge {
                self.target.DrawGeometry(bridge, tile, 30.0, None);
            }
            let white = self.ink(0xFFFFFF, alpha);
            for n in &nodes {
                self.target.FillEllipse(n, white);
            }
            if let Some(bridge) = &bridge {
                self.target.FillGeometry(bridge, white, None);
            }
        }
    }
}
