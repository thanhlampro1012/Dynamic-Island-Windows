use crate::app_icons;
use crate::backdrop::CompositionBackdrop;
use crate::theme::{self, Theme};
use std::collections::HashMap;
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::core::{Interface, PCWSTR};
use windows::Foundation::Numerics::Matrix3x2;
use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, WAIT_OBJECT_0};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_BEZIER_SEGMENT, D2D1_COLOR_F, D2D1_FIGURE_BEGIN_FILLED,
    D2D1_FIGURE_END_CLOSED, D2D1_GRADIENT_STOP, D2D1_PIXEL_FORMAT, D2D_POINT_2F, D2D_RECT_F,
    D2D_SIZE_U,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateDevice, ID2D1Bitmap1, ID2D1Device, ID2D1DeviceContext, ID2D1Factory, ID2D1Factory1,
    ID2D1GradientStopCollection, ID2D1LinearGradientBrush, ID2D1RadialGradientBrush,
    ID2D1RenderTarget, ID2D1SolidColorBrush, ID2D1StrokeStyle, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
    D2D1_BITMAP_BRUSH_PROPERTIES1, D2D1_BITMAP_OPTIONS_CANNOT_DRAW, D2D1_BITMAP_OPTIONS_NONE,
    D2D1_BITMAP_OPTIONS_TARGET, D2D1_BITMAP_PROPERTIES1, D2D1_BRUSH_PROPERTIES,
    D2D1_CAP_STYLE_ROUND, D2D1_CREATION_PROPERTIES, D2D1_DEBUG_LEVEL_NONE,
    D2D1_DEVICE_CONTEXT_OPTIONS_NONE, D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT,
    D2D1_DRAW_TEXT_OPTIONS_NONE, D2D1_ELLIPSE, D2D1_EXTEND_MODE_CLAMP, D2D1_GAMMA_2_2,
    D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC, D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES,
    D2D1_LINE_JOIN_ROUND, D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES, D2D1_ROUNDED_RECT,
    D2D1_STROKE_STYLE_PROPERTIES, D2D1_TEXT_ANTIALIAS_MODE_DEFAULT,
    D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE, D2D1_THREADING_MODE_SINGLE_THREADED,
};
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE;
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext, D3D11_CREATE_DEVICE_BGRA_SUPPORT,
    D3D11_SDK_VERSION,
};
use windows::Win32::Graphics::DirectComposition::{
    DCompositionCreateDevice, IDCompositionDevice, IDCompositionTarget, IDCompositionVisual,
};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat, IDWriteTextLayout,
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL,
    DWRITE_FONT_WEIGHT, DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TRIMMING, DWRITE_TRIMMING_GRANULARITY_CHARACTER,
    DWRITE_WORD_WRAPPING_NO_WRAP,
};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_ALPHA_MODE_PREMULTIPLIED, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC,
};
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory2, IDXGIDevice, IDXGIDevice3, IDXGIFactory2, IDXGISurface, IDXGISwapChain1,
    IDXGISwapChain2, DXGI_CREATE_FACTORY_FLAGS, DXGI_SCALING_STRETCH, DXGI_SWAP_CHAIN_DESC1,
    DXGI_SWAP_CHAIN_FLAG, DXGI_SWAP_CHAIN_FLAG_FRAME_LATENCY_WAITABLE_OBJECT,
    DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL, DXGI_USAGE_RENDER_TARGET_OUTPUT,
};
use windows::Win32::System::Threading::WaitForSingleObject;

const SWAP_CHAIN_FLAGS: DXGI_SWAP_CHAIN_FLAG = DXGI_SWAP_CHAIN_FLAG_FRAME_LATENCY_WAITABLE_OBJECT;

/// Tín hiệu "màn hình đã nhận khung" của swap chain.
struct FrameLatency(HANDLE);

impl Drop for FrameLatency {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rgba {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

/// Logo GitHub: điểm đầu ở đỉnh, mỗi dòng là một đoạn Bézier, bán kính bằng 1.
const GITHUB_MARK: [[f32; 6]; 25] = [
    [-0.552, -1.000, -1.000, -0.552, -1.000, 0.000],
    [-1.000, 0.442, -0.714, 0.816, -0.316, 0.949],
    [-0.266, 0.958, -0.248, 0.927, -0.248, 0.901],
    [-0.248, 0.877, -0.249, 0.799, -0.249, 0.715],
    [-0.500, 0.761, -0.565, 0.654, -0.585, 0.597],
    [-0.596, 0.569, -0.645, 0.480, -0.688, 0.456],
    [-0.723, 0.437, -0.772, 0.391, -0.689, 0.390],
    [-0.610, 0.389, -0.554, 0.462, -0.535, 0.492],
    [-0.445, 0.644, -0.301, 0.601, -0.244, 0.575],
    [-0.235, 0.510, -0.209, 0.466, -0.180, 0.441],
    [-0.402, 0.416, -0.635, 0.330, -0.635, -0.053],
    [-0.635, -0.161, -0.596, -0.251, -0.532, -0.321],
    [-0.542, -0.346, -0.577, -0.449, -0.522, -0.586],
    [-0.522, -0.586, -0.439, -0.613, -0.247, -0.484],
    [-0.167, -0.506, -0.082, -0.518, 0.002, -0.518],
    [0.087, -0.518, 0.172, -0.506, 0.252, -0.484],
    [0.444, -0.614, 0.527, -0.586, 0.527, -0.586],
    [0.582, -0.449, 0.547, -0.346, 0.537, -0.321],
    [0.601, -0.251, 0.640, -0.163, 0.640, -0.052],
    [0.640, 0.331, 0.406, 0.416, 0.184, 0.441],
    [0.220, 0.473, 0.251, 0.533, 0.251, 0.626],
    [0.251, 0.760, 0.250, 0.868, 0.250, 0.901],
    [0.250, 0.928, 0.269, 0.959, 0.319, 0.949],
    [0.726, 0.812, 1.000, 0.430, 1.000, 0.000],
    [1.000, -0.552, 0.552, -1.000, 0.000, -1.000],
];

impl Rgba {
    pub const fn new(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }

    pub const fn u8(r: u8, g: u8, b: u8, a: f32) -> Self {
        Self {
            r: r as f32 / 255.0,
            g: g as f32 / 255.0,
            b: b as f32 / 255.0,
            a,
        }
    }

    pub fn from_hex(hex: &str, a: f32) -> Self {
        let s = hex.trim().trim_start_matches('#');
        if s.len() == 6 && s.is_ascii() && s.bytes().all(|b| b.is_ascii_hexdigit()) {
            let r = u8::from_str_radix(&s[0..2], 16).unwrap_or(56);
            let g = u8::from_str_radix(&s[2..4], 16).unwrap_or(189);
            let b = u8::from_str_radix(&s[4..6], 16).unwrap_or(248);
            return Self::u8(r, g, b, a);
        }
        Self::u8(56, 189, 248, a)
    }

    pub fn with_alpha(self, a: f32) -> Self {
        Self { a, ..self }
    }

    /// Nhân độ trong suốt hiện có, dùng khi cả khối đang mờ dần.
    pub fn fade(self, k: f32) -> Self {
        Self::new(self.r, self.g, self.b, self.a * k)
    }

    pub fn to_d2d(self) -> D2D1_COLOR_F {
        D2D1_COLOR_F {
            r: self.r,
            g: self.g,
            b: self.b,
            a: self.a.clamp(0.0, 1.0),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum TextAlign {
    Left,
    Center,
}

#[derive(Clone, PartialEq, Eq, Hash)]
struct TextFormatKey {
    family: String,
    size_tenths: u32,
    weight: u16,
    align: TextAlign,
}

/// Renderer Direct2D/DirectComposition tối giản (0 WinRT, 0 WIC): chỉ tạo khi cần hiện UI và tự giải phóng sau 10s ẩn.
pub struct NativeRenderer {
    _d3d_device: ID3D11Device,
    d3d_context: ID3D11DeviceContext,
    dxgi_device3: Option<IDXGIDevice3>,
    _d2d_device: ID2D1Device,
    _d2d_factory: ID2D1Factory1,
    dc: ID2D1DeviceContext,
    swap_chain: IDXGISwapChain1,
    dcomp: Option<(
        IDCompositionDevice,
        IDCompositionTarget,
        IDCompositionVisual,
    )>,
    backdrop: Option<CompositionBackdrop>,
    dwrite: IDWriteFactory,
    brush: ID2D1SolidColorBrush,
    round_stroke: Option<ID2D1StrokeStyle>,
    capsule_bg: Option<ID2D1LinearGradientBrush>,
    capsule_rim: Option<ID2D1LinearGradientBrush>,
    capsule_sheen: Option<ID2D1LinearGradientBrush>,
    radial_glow: Option<ID2D1RadialGradientBrush>,
    radial_glow_key: u64,
    messenger_grad: Option<ID2D1LinearGradientBrush>,
    gemini_grad: Option<ID2D1LinearGradientBrush>,
    capsule_alpha_q: u8,
    icon_bitmaps: HashMap<String, (ID2D1Bitmap1, Arc<app_icons::AppIcon>)>,
    format_cache: HashMap<TextFormatKey, IDWriteTextFormat>,
    width_cache: HashMap<u64, f32>,
    pub theme: Theme,
    pub device_lost: bool,
    /// Vẽ thử để nạp sẵn chữ và icon, chưa đưa lên màn hình.
    pub prerendering: bool,
    latency: FrameLatency,
    ready: bool,
    last_present: Instant,
    pub phys_w: u32,
    pub phys_h: u32,
    pub dpi: f32,
}

fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

fn with_utf16<R>(text: &str, f: impl FnOnce(&[u16]) -> R) -> R {
    if text.len() <= 128 {
        let mut stack = [0u16; 128];
        let mut n = 0usize;
        for u in text.encode_utf16() {
            if n < stack.len() {
                stack[n] = u;
                n += 1;
            } else {
                let heap: Vec<u16> = text.encode_utf16().collect();
                return f(&heap);
            }
        }
        f(&stack[..n])
    } else {
        let heap: Vec<u16> = text.encode_utf16().collect();
        f(&heap)
    }
}

impl NativeRenderer {
    pub fn new(hwnd: HWND, phys_w: u32, phys_h: u32, dpi: f32) -> Result<Self, String> {
        unsafe {
            let mut d3d_device = None;
            let mut d3d_context = None;
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_HARDWARE,
                None,
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&mut d3d_device),
                None,
                Some(&mut d3d_context),
            )
            .map_err(|e| format!("D3D11CreateDevice failed: {e}"))?;
            let d3d_device = d3d_device.ok_or("No D3D11 device")?;
            let d3d_context = d3d_context.ok_or("No D3D11 immediate context")?;
            let dxgi_device: IDXGIDevice = d3d_device
                .cast()
                .map_err(|e| format!("Cast IDXGIDevice failed: {e}"))?;
            let dxgi_device3: Option<IDXGIDevice3> = d3d_device.cast().ok();

            let d2d_device = D2D1CreateDevice(
                &dxgi_device,
                Some(&D2D1_CREATION_PROPERTIES {
                    threadingMode: D2D1_THREADING_MODE_SINGLE_THREADED,
                    debugLevel: D2D1_DEBUG_LEVEL_NONE,
                    options: D2D1_DEVICE_CONTEXT_OPTIONS_NONE,
                }),
            )
            .map_err(|e| format!("D2D1CreateDevice failed: {e}"))?;

            let d2d_factory: ID2D1Factory1 = d2d_device
                .GetFactory()
                .map_err(|e| format!("GetFactory failed: {e}"))?
                .cast()
                .map_err(|e| format!("Cast ID2D1Factory1 failed: {e}"))?;

            let dc = d2d_device
                .CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)
                .map_err(|e| format!("CreateDeviceContext failed: {e}"))?;
            dc.SetDpi(dpi, dpi);

            let dxgi_factory: IDXGIFactory2 = CreateDXGIFactory2(DXGI_CREATE_FACTORY_FLAGS(0))
                .map_err(|e| format!("CreateDXGIFactory2 failed: {e}"))?;

            let sc_desc = DXGI_SWAP_CHAIN_DESC1 {
                Width: phys_w.max(64),
                Height: phys_h.max(64),
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                Stereo: false.into(),
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: 2,
                Scaling: DXGI_SCALING_STRETCH,
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
                AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
                Flags: SWAP_CHAIN_FLAGS.0 as u32,
            };

            let swap_chain = dxgi_factory
                .CreateSwapChainForComposition(&d3d_device, &sc_desc, None)
                .map_err(|e| format!("CreateSwapChainForComposition failed: {e}"))?;

            // Mỗi lần chỉ xếp hàng một khung và chờ màn hình nhận xong mới vẽ khung sau.
            let sc2: IDXGISwapChain2 = swap_chain
                .cast()
                .map_err(|e| format!("Cast IDXGISwapChain2 failed: {e}"))?;
            let _ = sc2.SetMaximumFrameLatency(1);
            let latency = FrameLatency(sc2.GetFrameLatencyWaitableObject());

            // Ưu tiên Windows.UI.Composition (Kính lỏng Gaussian Blur + Saturation thật);
            // tự dự phòng sang DirectComposition thuần nếu OS không hỗ trợ.
            let (backdrop, dcomp) =
                match CompositionBackdrop::new(hwnd, &swap_chain, phys_w, phys_h) {
                    Ok(b) => (Some(b), None),
                    Err(_) => {
                        let dcomp_device: IDCompositionDevice =
                            DCompositionCreateDevice(&dxgi_device)
                                .map_err(|e| format!("DCompositionCreateDevice failed: {e}"))?;
                        let dcomp_target = dcomp_device
                            .CreateTargetForHwnd(hwnd, true)
                            .map_err(|e| format!("CreateTargetForHwnd failed: {e}"))?;
                        let dcomp_visual = dcomp_device
                            .CreateVisual()
                            .map_err(|e| format!("CreateVisual failed: {e}"))?;
                        dcomp_visual
                            .SetContent(&swap_chain)
                            .map_err(|e| format!("SetContent failed: {e}"))?;
                        dcomp_target
                            .SetRoot(&dcomp_visual)
                            .map_err(|e| format!("SetRoot failed: {e}"))?;
                        dcomp_device
                            .Commit()
                            .map_err(|e| format!("DComp Commit failed: {e}"))?;
                        (None, Some((dcomp_device, dcomp_target, dcomp_visual)))
                    }
                };

            let dwrite: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)
                .map_err(|e| format!("DWriteCreateFactory failed: {e}"))?;

            let brush = dc
                .CreateSolidColorBrush(&Rgba::new(1.0, 1.0, 1.0, 1.0).to_d2d(), None)
                .map_err(|e| format!("CreateSolidColorBrush failed: {e}"))?;

            let round_stroke = ID2D1Factory::CreateStrokeStyle(
                &d2d_factory,
                &D2D1_STROKE_STYLE_PROPERTIES {
                    startCap: D2D1_CAP_STYLE_ROUND,
                    endCap: D2D1_CAP_STYLE_ROUND,
                    lineJoin: D2D1_LINE_JOIN_ROUND,
                    ..Default::default()
                },
                None,
            )
            .ok();

            let mut renderer = Self {
                _d3d_device: d3d_device,
                d3d_context,
                dxgi_device3,
                _d2d_device: d2d_device,
                _d2d_factory: d2d_factory,
                dc,
                swap_chain,
                dcomp,
                backdrop,
                dwrite,
                brush,
                round_stroke,
                capsule_bg: None,
                capsule_rim: None,
                capsule_sheen: None,
                radial_glow: None,
                radial_glow_key: 0,
                messenger_grad: None,
                gemini_grad: None,
                theme: Theme::build(true, theme::ACCENTS[0]),
                capsule_alpha_q: 0,
                icon_bitmaps: HashMap::with_capacity(8),
                format_cache: HashMap::with_capacity(16),
                width_cache: HashMap::with_capacity(64),
                device_lost: false,
                prerendering: false,
                latency,
                ready: true,
                last_present: Instant::now(),
                phys_w,
                phys_h,
                dpi,
            };
            renderer.bind_swapchain_target()?;
            Ok(renderer)
        }
    }

    fn bind_swapchain_target(&mut self) -> Result<(), String> {
        unsafe {
            let surface: IDXGISurface = self
                .swap_chain
                .GetBuffer(0)
                .map_err(|e| format!("SwapChain GetBuffer failed: {e}"))?;
            let props = D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: self.dpi,
                dpiY: self.dpi,
                bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
                ..Default::default()
            };
            let target: ID2D1Bitmap1 = self
                .dc
                .CreateBitmapFromDxgiSurface(&surface, Some(&props))
                .map_err(|e| format!("CreateBitmapFromDxgiSurface failed: {e}"))?;
            self.dc.SetTarget(&target);
            self.dc.SetDpi(self.dpi, self.dpi);
            Ok(())
        }
    }

    pub fn resize(&mut self, phys_w: u32, phys_h: u32, dpi: f32) {
        let w = phys_w.max(64);
        let h = phys_h.max(64);
        if w == self.phys_w && h == self.phys_h && (dpi - self.dpi).abs() < 0.1 {
            return;
        }
        self.phys_w = w;
        self.phys_h = h;
        self.dpi = dpi;
        self.width_cache.clear();
        unsafe {
            self.dc.SetTarget(None);
            if self
                .swap_chain
                .ResizeBuffers(2, w, h, DXGI_FORMAT_B8G8R8A8_UNORM, SWAP_CHAIN_FLAGS)
                .is_ok()
            {
                let _ = self.bind_swapchain_target();
                if let Some(ref b) = self.backdrop {
                    b.resize_surface(w, h);
                }
                if let Some((ref dev, _, _)) = self.dcomp {
                    let _ = dev.Commit();
                }
            }
        }
    }

    pub fn hide_backdrop(&mut self) {
        if let Some(ref mut b) = self.backdrop {
            b.hide();
        }
    }

    pub fn set_root_transform(&mut self, dx_dip: f32, dy_dip: f32, opacity: f32) {
        if self.prerendering {
            return;
        }
        let scale = (self.dpi / 96.0).max(1.0);
        if let Some(ref mut b) = self.backdrop {
            b.set_root_transform(dx_dip, dy_dip, scale, opacity);
        }
    }

    /// Xem `CompositionBackdrop::slide_root`. `from`/`to` tính theo DIP.
    pub fn slide_root(
        &mut self,
        key: Instant,
        from: (f32, f32, f32),
        to: (f32, f32, f32),
        left: Duration,
        ease_out: bool,
    ) {
        if self.prerendering {
            return;
        }
        let k = (self.dpi / 96.0).max(1.0);
        let px = |v: (f32, f32, f32)| (v.0 * k, v.1 * k, v.2);
        if let Some(ref mut b) = self.backdrop {
            b.slide_root(key, px(from), px(to), left, ease_out);
        }
    }

    pub fn has_composition_root(&self) -> bool {
        self.backdrop.is_some()
    }

    /// Giảm nhẹ bộ đệm GPU tạm thời khi ẩn nhưng vẫn GIỮ ẤM device & icon bitmaps để mở lại < 1ms.
    pub fn trim_gpu_soft(&mut self) {
        unsafe {
            if let Some(ref dxgi3) = self.dxgi_device3 {
                dxgi3.Trim();
            }
        }
    }

    pub fn sync_backdrop_capsule(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, fade: f32) {
        let scale = (self.dpi / 96.0).max(1.0);
        if let Some(ref mut b) = self.backdrop {
            b.update_capsule(x, y, w, h, r, scale, fade);
        }
    }

    pub fn trim_gpu_memory(&mut self) {
        self.format_cache.clear();
        self.format_cache.shrink_to_fit();
        self.width_cache.clear();
        self.width_cache.shrink_to_fit();
        self.capsule_bg = None;
        self.capsule_rim = None;
        self.capsule_sheen = None;
        self.radial_glow = None;
        self.radial_glow_key = 0;
        self.messenger_grad = None;
        self.gemini_grad = None;
        self.capsule_alpha_q = 0;
        self.icon_bitmaps.clear();
        self.icon_bitmaps.shrink_to_fit();
        unsafe {
            self.d3d_context.ClearState();
            if let Some(ref dxgi3) = self.dxgi_device3 {
                dxgi3.Trim();
            }
        }
    }

    /// Màn hình đã nhận khung trước, có thể vẽ khung kế tiếp.
    pub fn frame_ready(&mut self) -> bool {
        // Cửa sổ bị che có thể không báo nhịp, nên không chờ quá lâu.
        self.ready = self.ready
            || self.last_present.elapsed() > Duration::from_millis(40)
            || unsafe { WaitForSingleObject(self.latency.0, 0) } == WAIT_OBJECT_0;
        self.ready
    }

    pub fn mark_frame_ready(&mut self) {
        self.ready = true;
    }

    pub fn frame_latency_handle(&self) -> HANDLE {
        self.latency.0
    }

    pub fn begin_frame(&mut self, sharpness: &str, theme: Theme) {
        if self.theme != theme {
            self.theme = theme;
            self.capsule_bg = None;
            self.radial_glow = None;
        }
        unsafe {
            self.dc.BeginDraw();
            let mode = match sharpness {
                "native" => D2D1_TEXT_ANTIALIAS_MODE_DEFAULT,
                _ => D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE,
            };
            self.dc.SetTextAntialiasMode(mode);
            let clear_col = D2D1_COLOR_F {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.0,
            };
            // Clear sạch toàn bộ canvas (<0.05ms GPU) để tuyệt đối không còn vệt rác hay cắt bóng đổ khi trượt!
            self.dc.Clear(Some(&clear_col));
        }
    }

    pub fn end_frame(&mut self) {
        let is_lost_hr = |code: i32| -> bool {
            const D2DERR_RECREATE_TARGET: i32 = 0x8899_000Cu32 as i32;
            const DXGI_ERROR_DEVICE_REMOVED: i32 = 0x887A_0005u32 as i32;
            const DXGI_ERROR_DEVICE_RESET: i32 = 0x887A_0007u32 as i32;
            matches!(
                code,
                D2DERR_RECREATE_TARGET | DXGI_ERROR_DEVICE_REMOVED | DXGI_ERROR_DEVICE_RESET
            )
        };

        unsafe {
            if let Err(e) = self.dc.EndDraw(None, None) {
                if is_lost_hr(e.code().0) {
                    self.device_lost = true;
                    return;
                }
            }
            if self.prerendering {
                return;
            }
            let hr = self.swap_chain.Present(1, Default::default());
            self.ready = false;
            self.last_present = Instant::now();
            if is_lost_hr(hr.0) {
                self.device_lost = true;
            }
        }
    }

    fn set_brush(&self, color: Rgba) {
        unsafe {
            self.brush.SetColor(&color.to_d2d());
        }
    }

    fn make_linear_brush(&self, stops: &[D2D1_GRADIENT_STOP]) -> Option<ID2D1LinearGradientBrush> {
        unsafe {
            let sc: ID2D1GradientStopCollection = ID2D1RenderTarget::CreateGradientStopCollection(
                &self.dc,
                stops,
                D2D1_GAMMA_2_2,
                D2D1_EXTEND_MODE_CLAMP,
            )
            .ok()?;
            let props = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                startPoint: D2D_POINT_2F { x: 0.0, y: 0.0 },
                endPoint: D2D_POINT_2F { x: 1.0, y: 1.0 },
            };
            self.dc.CreateLinearGradientBrush(&props, None, &sc).ok()
        }
    }

    fn make_radial_brush(
        &self,
        center: D2D_POINT_2F,
        rx: f32,
        ry: f32,
        stops: &[D2D1_GRADIENT_STOP],
    ) -> Option<ID2D1RadialGradientBrush> {
        unsafe {
            let sc: ID2D1GradientStopCollection = ID2D1RenderTarget::CreateGradientStopCollection(
                &self.dc,
                stops,
                D2D1_GAMMA_2_2,
                D2D1_EXTEND_MODE_CLAMP,
            )
            .ok()?;
            let props = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES {
                center,
                gradientOriginOffset: D2D_POINT_2F { x: 0.0, y: 0.0 },
                radiusX: rx.max(1.0),
                radiusY: ry.max(1.0),
            };
            self.dc.CreateRadialGradientBrush(&props, None, &sc).ok()
        }
    }

    /// Ánh màu của app: đậm nhất gần logo, nhạt dần tới mép đối diện.
    fn make_accent_glow(
        &self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        acc: Rgba,
        fade: f32,
    ) -> Option<ID2D1RadialGradientBrush> {
        // Giảm cường độ màu sáng để chữ trắng trên nền kính vẫn dễ đọc.
        let brightness = 0.213 * acc.r + 0.715 * acc.g + 0.072 * acc.b;
        let depth = if self.theme.dark { 0.72 } else { 1.0 };
        let strength = fade * depth * (1.0 - 0.65 * (brightness - 0.42).max(0.0));
        let stop = |position: f32, a: f32| D2D1_GRADIENT_STOP {
            position,
            color: acc.with_alpha(a * strength).to_d2d(),
        };
        self.make_radial_brush(
            D2D_POINT_2F {
                x: x + w * 0.075,
                y: y + h * 0.22,
            },
            w.max(1.0),
            (h * 1.17).max(1.0),
            &[stop(0.0, 0.30), stop(0.48, 0.155), stop(1.0, 0.045)],
        )
    }

    /// Phủ ánh màu của app lên một khối nằm trong khung kính, cùng kiểu với popup.
    #[allow(clippy::too_many_arguments)]
    pub fn fill_accent_card(&self, x: f32, y: f32, w: f32, h: f32, r: f32, acc: Rgba, fade: f32) {
        if self.theme.contrast || fade <= 0.005 {
            return;
        }
        if let Some(brush) = self.make_accent_glow(x, y, w, h, acc, fade) {
            let rr = D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F {
                    left: x,
                    top: y,
                    right: x + w,
                    bottom: y + h,
                },
                radiusX: r,
                radiusY: r,
            };
            unsafe { self.dc.FillRoundedRectangle(&rr, &brush) };
        }
        self.draw_rounded_rect(
            x + 0.5,
            y + 0.5,
            w - 1.0,
            h - 1.0,
            r,
            1.0,
            acc.with_alpha(0.17 * fade),
        );
    }

    /// Vẽ vỏ Kính lỏng (Liquid Glass) trong trẻo + ánh màu thương hiệu khúc xạ tùy chọn (`accent`)
    /// + bóng đổ tán xạ mềm 4 lớp + viền pha lê sáng đỉnh/đáy, kèm hệ số mờ `fade` (`0.0..=1.0`).
    #[allow(clippy::too_many_arguments)]
    pub fn draw_capsule_tinted(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        r: f32,
        opacity: f32,
        fade: f32,
        accent: Option<Rgba>,
    ) {
        let f = fade.clamp(0.0, 1.0);
        if f <= 0.005 {
            self.hide_backdrop();
            return;
        }
        let has_glass = self.backdrop.is_some();
        if has_glass {
            self.sync_backdrop_capsule(x, y, w, h, r, f);
        }

        // Một bóng mềm, độ đậm giảm dần theo khoảng cách tới cạnh.
        // Giới hạn theo canvas để bóng không bị cắt thành vệt đen ở mép.
        let spread_max = 10.0_f32.min(x.max(0.0)).min(y.max(0.0));
        for i in 0..10 {
            let t = (i as f32 + 0.5) / 10.0;
            let spread = spread_max * t;
            let a = 0.039 * (1.0 - t) * f;
            self.fill_rounded_rect(
                x - spread,
                y - spread * 0.5,
                w + spread * 2.0,
                h + spread * 2.0,
                r + spread,
                Rgba::u8(4, 11, 24, a),
            );
        }

        let rad = r.min(w * 0.5).min(h * 0.5).max(1.0);
        let rr = D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F {
                left: x,
                top: y,
                right: x + w,
                bottom: y + h,
            },
            radiusX: rad,
            radiusY: rad,
        };
        let rim_rr = D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F {
                left: x + 0.5,
                top: y + 0.5,
                right: x + w - 0.5,
                bottom: y + h - 0.5,
            },
            radiusX: (rad - 0.5).max(1.0),
            radiusY: (rad - 0.5).max(1.0),
        };

        // Nền đủ đục để chữ phụ vẫn rõ khi phía sau là cửa sổ ngược màu.
        // Không có kính thì tăng độ đục.
        let th = self.theme;
        let accent = accent.filter(|_| !th.contrast);
        let base_alpha = if th.solid {
            1.0
        } else if has_glass {
            if th.dark {
                // 85–100% trong Cài đặt ứng với 76–96%: nền tối sẵn nên cho xuyên nhiều hơn.
                (0.76 + (opacity - 0.85) * 1.6).clamp(0.76, 0.96)
            } else {
                (opacity * 0.92).clamp(0.84, 0.96)
            }
        } else {
            (opacity + 0.04).clamp(0.88, 0.98)
        };
        let eff_alpha = base_alpha * f;

        if f >= 0.995 {
            let q = (eff_alpha * 100.0).round() as u8;
            if self.capsule_alpha_q != q || self.capsule_bg.is_none() {
                self.capsule_alpha_q = q;
                // Nhìn xuyên được thì cửa sổ phía sau đã làm sáng nền: bớt ánh sáng đỉnh để chữ phụ vẫn rõ.
                let (lift, gloss) = match (th.dark && !th.contrast, th.solid) {
                    (true, true) => (0.085, 1.7),
                    (true, false) => (0.02, 1.0),
                    _ => (0.0, 1.0),
                };
                self.capsule_bg = self.make_linear_brush(&[
                    D2D1_GRADIENT_STOP {
                        position: 0.0,
                        color: theme::mix(th.surface, th.text, lift)
                            .with_alpha(eff_alpha)
                            .to_d2d(),
                    },
                    D2D1_GRADIENT_STOP {
                        position: 0.50,
                        color: th.surface.with_alpha((eff_alpha + 0.04).min(1.0)).to_d2d(),
                    },
                    D2D1_GRADIENT_STOP {
                        position: 1.0,
                        color: theme::mix(
                            th.surface,
                            Rgba::new(0.0, 0.0, 0.0, 1.0),
                            if th.contrast {
                                0.0
                            } else if th.dark {
                                0.45
                            } else {
                                0.03
                            },
                        )
                        .with_alpha((eff_alpha + 0.06).min(1.0))
                        .to_d2d(),
                    },
                ]);
                self.capsule_sheen = self.make_linear_brush(&[
                    D2D1_GRADIENT_STOP {
                        position: 0.0,
                        color: Rgba::u8(235, 242, 255, 0.036 * gloss).to_d2d(),
                    },
                    D2D1_GRADIENT_STOP {
                        position: 0.36,
                        color: Rgba::u8(235, 242, 255, 0.015 * gloss).to_d2d(),
                    },
                    D2D1_GRADIENT_STOP {
                        position: 1.0,
                        color: Rgba::u8(255, 255, 255, 0.0).to_d2d(),
                    },
                ]);
                // Viền sáng trên nền tối, viền sẫm trên nền sáng, viền đặc khi tương phản cao.
                let rim = if th.dark {
                    Rgba::u8(210, 222, 240, 1.0)
                } else {
                    th.border
                };
                let k = match (th.contrast, th.dark) {
                    (true, _) => 8.0,
                    (_, true) => 1.0,
                    _ => 2.6,
                };
                let stop = |position: f32, a: f32| D2D1_GRADIENT_STOP {
                    position,
                    color: if th.contrast { th.text } else { rim }
                        .with_alpha((a * k).min(1.0))
                        .to_d2d(),
                };
                // Nền tối: viền sáng ở đỉnh và đáy, chìm ở giữa như mép kính cong.
                self.capsule_rim = self.make_linear_brush(&if th.dark && !th.contrast {
                    [
                        stop(0.0, 0.40),
                        stop(0.30, 0.12),
                        stop(0.72, 0.09),
                        stop(1.0, 0.24),
                    ]
                } else {
                    [
                        stop(0.0, 0.24),
                        stop(0.28, 0.13),
                        stop(0.74, 0.125),
                        stop(1.0, 0.16),
                    ]
                });
            }
            unsafe {
                if let Some(ref bg) = self.capsule_bg {
                    bg.SetStartPoint(D2D_POINT_2F { x, y });
                    bg.SetEndPoint(D2D_POINT_2F { x, y: y + h });
                    self.dc.FillRoundedRectangle(&rr, bg);
                } else {
                    self.fill_rounded_rect(x, y, w, h, rad, th.surface.with_alpha(eff_alpha));
                }
            }
        } else {
            self.fill_rounded_rect(x, y, w, h, rad, th.surface.with_alpha(eff_alpha));
        }

        // Màu đậm nhất gần logo, nhạt dần nhưng vẫn phủ đến mép đối diện.
        if let Some(acc) = accent {
            let glow_cx = x + w * 0.075;
            let glow_cy = y + h * 0.22;
            let radius_x = w.max(1.0);
            let radius_y = (h * 1.17).max(1.0);
            let r_u8 = (acc.r.clamp(0.0, 1.0) * 255.0).round() as u64;
            let g_u8 = (acc.g.clamp(0.0, 1.0) * 255.0).round() as u64;
            let b_u8 = (acc.b.clamp(0.0, 1.0) * 255.0).round() as u64;
            let fq = (f * 32.0).round() as u64;
            let key = (r_u8 << 24) | (g_u8 << 16) | (b_u8 << 8) | fq;
            if self.radial_glow_key != key || self.radial_glow.is_none() {
                self.radial_glow_key = key;
                self.radial_glow = self.make_accent_glow(x, y, w, h, acc, f);
            }
            if let Some(ref rad_brush) = self.radial_glow {
                unsafe {
                    rad_brush.SetCenter(D2D_POINT_2F {
                        x: glow_cx,
                        y: glow_cy,
                    });
                    rad_brush.SetRadiusX(radius_x);
                    rad_brush.SetRadiusY(radius_y);
                    self.dc.FillRoundedRectangle(&rr, rad_brush);
                    self.set_brush(acc.with_alpha(0.17 * f));
                    self.dc
                        .DrawRoundedRectangle(&rim_rr, &self.brush, 1.0, None);
                }
            }
        }

        if f >= 0.995 {
            unsafe {
                if let Some(ref sheen) = self.capsule_sheen {
                    sheen.SetStartPoint(D2D_POINT_2F { x, y });
                    sheen.SetEndPoint(D2D_POINT_2F { x, y: y + h * 0.46 });
                    self.dc.FillRoundedRectangle(&rr, sheen);
                }
                // Chỉ nhấn nhẹ viền trên.
                if w > 32.0 && h > 24.0 {
                    let inset = (rad * 0.72).min(w * 0.25);
                    self.draw_line(
                        x + inset,
                        y + 1.4,
                        x + w - inset,
                        y + 1.4,
                        1.0,
                        Rgba::u8(226, 236, 250, 0.055),
                    );
                }
                if let Some(ref rim) = self.capsule_rim {
                    rim.SetStartPoint(D2D_POINT_2F { x, y });
                    rim.SetEndPoint(D2D_POINT_2F { x, y: y + h });
                    self.dc.DrawRoundedRectangle(&rim_rr, rim, 1.0, None);
                }
                // Vệt ánh sáng khúc xạ đáy theo màu thương hiệu (êm mắt, không lóa)
                if let Some(acc) = accent {
                    if w > 40.0 && h > 24.0 {
                        let inset = (rad * 0.85).min(w * 0.25);
                        self.draw_line(
                            x + inset,
                            y + h - 0.9,
                            x + (w * 0.46).max(inset + 12.0),
                            y + h - 0.9,
                            1.0,
                            acc.with_alpha(0.22),
                        );
                    }
                }
            }
        } else {
            self.fill_rounded_rect(
                x + 1.0,
                y + 1.0,
                (w - 2.0).max(1.0),
                (h * 0.40).max(1.0),
                (rad - 1.0).max(1.0),
                Rgba::u8(230, 238, 250, 0.05 * f),
            );
            self.draw_rounded_rect(
                x + 0.5,
                y + 0.5,
                (w - 1.0).max(1.0),
                (h - 1.0).max(1.0),
                (rad - 0.5).max(1.0),
                1.0,
                Rgba::u8(210, 222, 240, 0.18 * f),
            );
        }
    }

    /// Vẽ vỏ Kính lỏng trung tính (không tint màu riêng).
    #[allow(clippy::too_many_arguments)]
    pub fn draw_capsule_faded(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        r: f32,
        opacity: f32,
        fade: f32,
    ) {
        self.draw_capsule_tinted(x, y, w, h, r, opacity, fade, None);
    }

    /// Vẽ vỏ Kính lỏng (full opacity).
    pub fn draw_capsule(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, opacity: f32) {
        self.draw_capsule_faded(x, y, w, h, r, opacity, 1.0);
    }

    pub fn fill_rounded_rect(&self, x: f32, y: f32, w: f32, h: f32, r: f32, color: Rgba) {
        if w <= 0.0 || h <= 0.0 || color.a <= 0.001 {
            return;
        }
        let rad = r.min(w * 0.5).min(h * 0.5).max(0.0);
        self.set_brush(color);
        let rr = D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F {
                left: x,
                top: y,
                right: x + w,
                bottom: y + h,
            },
            radiusX: rad,
            radiusY: rad,
        };
        unsafe {
            self.dc.FillRoundedRectangle(&rr, &self.brush);
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_rounded_rect(
        &self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        r: f32,
        stroke: f32,
        color: Rgba,
    ) {
        if w <= 0.0 || h <= 0.0 || color.a <= 0.001 {
            return;
        }
        let rad = r.min(w * 0.5).min(h * 0.5).max(0.0);
        self.set_brush(color);
        let rr = D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F {
                left: x,
                top: y,
                right: x + w,
                bottom: y + h,
            },
            radiusX: rad,
            radiusY: rad,
        };
        unsafe {
            self.dc.DrawRoundedRectangle(&rr, &self.brush, stroke, None);
        }
    }

    pub fn fill_circle(&self, cx: f32, cy: f32, r: f32, color: Rgba) {
        if r <= 0.0 || color.a <= 0.001 {
            return;
        }
        self.set_brush(color);
        let el = D2D1_ELLIPSE {
            point: D2D_POINT_2F { x: cx, y: cy },
            radiusX: r,
            radiusY: r,
        };
        unsafe {
            self.dc.FillEllipse(&el, &self.brush);
        }
    }

    pub fn draw_circle(&self, cx: f32, cy: f32, r: f32, stroke: f32, color: Rgba) {
        if r <= 0.0 || stroke <= 0.0 || color.a <= 0.001 {
            return;
        }
        self.set_brush(color);
        let el = D2D1_ELLIPSE {
            point: D2D_POINT_2F { x: cx, y: cy },
            radiusX: r,
            radiusY: r,
        };
        unsafe {
            self.dc.DrawEllipse(&el, &self.brush, stroke, None);
        }
    }

    /// Vẽ cung tròn tiến độ theo chiều kim đồng hồ từ đỉnh 12 giờ (`progress` trong `0.0..=1.0`).
    pub fn draw_arc_progress(
        &self,
        cx: f32,
        cy: f32,
        r: f32,
        stroke: f32,
        progress: f32,
        color: Rgba,
    ) {
        let p = progress.clamp(0.0, 1.0);
        if r <= 0.0 || stroke <= 0.0 || p <= 0.005 || color.a <= 0.001 {
            return;
        }
        if p >= 0.995 {
            self.draw_circle(cx, cy, r, stroke, color);
            return;
        }
        let steps = ((p * 32.0).ceil() as usize).clamp(4, 32);
        let start_a = -std::f32::consts::FRAC_PI_2;
        let sweep = p * std::f32::consts::TAU;
        self.set_brush(color);
        let mut prev = D2D_POINT_2F {
            x: cx + r * start_a.cos(),
            y: cy + r * start_a.sin(),
        };
        unsafe {
            for i in 1..=steps {
                let a = start_a + sweep * (i as f32 / steps as f32);
                let cur = D2D_POINT_2F {
                    x: cx + r * a.cos(),
                    y: cy + r * a.sin(),
                };
                self.dc
                    .DrawLine(prev, cur, &self.brush, stroke, self.round_stroke.as_ref());
                prev = cur;
            }
        }
    }

    /// Tô hình khép kín gồm các đoạn Bézier, tọa độ tính theo tâm và `scale`.
    fn fill_path(
        &self,
        cx: f32,
        cy: f32,
        scale: f32,
        start: (f32, f32),
        curves: &[[f32; 6]],
        color: Rgba,
    ) {
        let at = |x: f32, y: f32| D2D_POINT_2F {
            x: cx + x * scale,
            y: cy + y * scale,
        };
        unsafe {
            let Ok(path) = self._d2d_factory.CreatePathGeometry() else {
                return;
            };
            let Ok(sink) = path.Open() else { return };
            sink.BeginFigure(at(start.0, start.1), D2D1_FIGURE_BEGIN_FILLED);
            for c in curves {
                sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                    point1: at(c[0], c[1]),
                    point2: at(c[2], c[3]),
                    point3: at(c[4], c[5]),
                });
            }
            sink.EndFigure(D2D1_FIGURE_END_CLOSED);
            if sink.Close().is_ok() {
                self.brush.SetColor(&color.to_d2d());
                self.dc.FillGeometry(&path, &self.brush, None);
            }
        }
    }

    /// Tô đĩa tròn bằng vùng `[x, y, w, h]` của ảnh, phủ vừa khít đường kính.
    #[allow(clippy::too_many_arguments)]
    fn fill_circle_with_bitmap(
        &self,
        cx: f32,
        cy: f32,
        radius: f32,
        bmp: &ID2D1Bitmap1,
        [x, y, w, h]: [f32; 4],
        a: f32,
    ) {
        let (sx, sy) = (radius * 2.0 / w, radius * 2.0 / h);
        unsafe {
            let props = D2D1_BITMAP_BRUSH_PROPERTIES1 {
                extendModeX: D2D1_EXTEND_MODE_CLAMP,
                extendModeY: D2D1_EXTEND_MODE_CLAMP,
                interpolationMode: D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC,
            };
            let place = D2D1_BRUSH_PROPERTIES {
                opacity: a,
                transform: Matrix3x2 {
                    M11: sx,
                    M12: 0.0,
                    M21: 0.0,
                    M22: sy,
                    M31: cx - radius - x * sx,
                    M32: cy - radius - y * sy,
                },
            };
            if let Ok(brush) = self.dc.CreateBitmapBrush(bmp, Some(&props), Some(&place)) {
                let disk = D2D1_ELLIPSE {
                    point: D2D_POINT_2F { x: cx, y: cy },
                    radiusX: radius,
                    radiusY: radius,
                };
                self.dc.FillEllipse(&disk, &brush);
            }
        }
    }

    fn get_or_load_app_bitmap(
        &mut self,
        app_id: &str,
        target_hint: &str,
    ) -> Option<(ID2D1Bitmap1, Arc<app_icons::AppIcon>)> {
        if let Some(entry) = self.icon_bitmaps.get(app_id) {
            return Some(entry.clone());
        }
        let icon = app_icons::ready_icon(app_id, target_hint)?;
        if self.icon_bitmaps.len() >= 16 {
            self.icon_bitmaps.clear();
        }
        let bmp = {
            let props = D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: 96.0,
                dpiY: 96.0,
                bitmapOptions: D2D1_BITMAP_OPTIONS_NONE,
                ..Default::default()
            };
            unsafe {
                self.dc
                    .CreateBitmap(
                        D2D_SIZE_U {
                            width: icon.width,
                            height: icon.height,
                        },
                        Some(icon.pixels.as_ptr() as *const _),
                        icon.width * 4,
                        &props,
                    )
                    .ok()?
            }
        };
        let entry = (bmp, icon);
        self.icon_bitmaps.insert(app_id.to_string(), entry.clone());
        Some(entry)
    }

    /// Vẽ logo tròn: icon gốc của app, rồi tới logo vector cho dịch vụ web, cuối cùng là chữ viết tắt.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_app_logo(
        &mut self,
        app_id: &str,
        target_hint: &str,
        badge: &str,
        hex: &str,
        cx: f32,
        cy: f32,
        radius: f32,
        icon_fill: f32,
        family: &str,
        alpha: f32,
    ) {
        let a = alpha.clamp(0.0, 1.0);
        if radius <= 1.0 || a <= 0.005 {
            return;
        }

        // Bóng tròn mềm dưới đĩa logo giúp nổi rõ trên thanh Taskbar & Kính lỏng
        self.fill_circle(
            cx,
            cy + radius * 0.08,
            radius * 1.02,
            Rgba::new(0.0, 0.0, 0.0, 0.28 * a),
        );

        // 1. Icon gốc của app do Windows cung cấp.
        if let Some((bmp, icon)) = self.get_or_load_app_bitmap(app_id, target_hint) {
            let rim = Rgba::u8(255, 255, 255, 0.22 * a);
            if let Some(tile) = icon.tile {
                self.fill_circle_with_bitmap(cx, cy, radius, &bmp, tile, a);
                self.draw_circle(cx, cy, radius - 0.5, 1.1, rim);
                return;
            }
            let disk = if icon.dark_glyph {
                Rgba::u8(238, 242, 248, 0.96 * a)
            } else {
                Rgba::u8(22, 26, 35, 0.86 * a)
            };
            self.fill_circle(cx, cy, radius, disk);
            self.draw_circle(cx, cy, radius - 0.5, 1.1, rim);
            let inner = radius * icon_fill;
            let dest = D2D_RECT_F {
                left: cx - inner,
                top: cy - inner,
                right: cx + inner,
                bottom: cy + inner,
            };
            unsafe {
                // Thu nhỏ từ 64 px nên dùng bộ lọc chất lượng cao để cạnh icon không bị răng cưa.
                self.dc.DrawBitmap(
                    &bmp,
                    Some(&dest),
                    a,
                    D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC,
                    None,
                    None,
                );
            }
            return;
        }

        // Các nét vector gốc được căn theo logo chiếm 74% đường kính.
        // Chỉ phóng phần biểu tượng bên trong, giữ nguyên đĩa nền.
        let disk_r = radius;
        let radius = disk_r * (icon_fill / 0.74);
        let white = Rgba::u8(255, 255, 255, 0.98 * a);
        match app_id {
            // 2. Claude Code: Nền Terracotta #D97757 + Ngôi sao tia nắng 12 cánh Anthropic chuẩn
            "claude" => {
                self.fill_circle(cx, cy, disk_r, Rgba::u8(217, 119, 87, 0.98 * a));
                self.draw_circle(cx, cy, disk_r - 0.5, 1.0, Rgba::u8(255, 232, 222, 0.30 * a));
                let stroke = (radius * 0.145).clamp(1.2, 2.5);
                for i in 0..12 {
                    let ang = (i as f32) * (std::f32::consts::TAU / 12.0) - 0.18;
                    let r_in = radius * 0.14;
                    let r_out = radius * if i % 2 == 0 { 0.62 } else { 0.46 };
                    self.draw_line(
                        cx + ang.cos() * r_in,
                        cy + ang.sin() * r_in,
                        cx + ang.cos() * r_out,
                        cy + ang.sin() * r_out,
                        stroke,
                        white,
                    );
                }
                self.fill_circle(cx, cy, radius * 0.17, white);
            }
            // 3. Codex (OpenAI): Nền Emerald #10A37F + Bông hoa 6 vòng tròn lục giác OpenAI chuẩn
            "codex" => {
                self.fill_circle(cx, cy, disk_r, Rgba::u8(16, 163, 127, 0.98 * a));
                self.draw_circle(cx, cy, disk_r - 0.5, 1.0, Rgba::u8(210, 255, 240, 0.30 * a));
                let ring_off = radius * 0.25;
                let ring_r = radius * 0.27;
                let stroke = (radius * 0.115).clamp(1.1, 2.0);
                for i in 0..6 {
                    let ang =
                        (i as f32) * (std::f32::consts::TAU / 6.0) - std::f32::consts::FRAC_PI_6;
                    self.draw_circle(
                        cx + ang.cos() * ring_off,
                        cy + ang.sin() * ring_off,
                        ring_r,
                        stroke,
                        white,
                    );
                }
                self.fill_circle(cx, cy, radius * 0.14, Rgba::u8(16, 163, 127, 0.98 * a));
            }
            // 4. Gemini: Nền gradient xanh-tím + ngôi sao 4 cánh Google Gemini
            "gemini" => {
                if self.gemini_grad.is_none() {
                    self.gemini_grad = self.make_linear_brush(&[
                        D2D1_GRADIENT_STOP {
                            position: 0.0,
                            color: Rgba::u8(66, 133, 244, 1.0).to_d2d(),
                        },
                        D2D1_GRADIENT_STOP {
                            position: 0.55,
                            color: Rgba::u8(155, 114, 203, 1.0).to_d2d(),
                        },
                        D2D1_GRADIENT_STOP {
                            position: 1.0,
                            color: Rgba::u8(217, 101, 112, 1.0).to_d2d(),
                        },
                    ]);
                }
                if a >= 0.98 {
                    if let Some(ref grad) = self.gemini_grad {
                        let el = D2D1_ELLIPSE {
                            point: D2D_POINT_2F { x: cx, y: cy },
                            radiusX: disk_r,
                            radiusY: disk_r,
                        };
                        unsafe {
                            grad.SetStartPoint(D2D_POINT_2F {
                                x: cx - disk_r,
                                y: cy - disk_r,
                            });
                            grad.SetEndPoint(D2D_POINT_2F {
                                x: cx + disk_r,
                                y: cy + disk_r,
                            });
                            self.dc.FillEllipse(&el, grad);
                        }
                    } else {
                        self.fill_circle(cx, cy, disk_r, Rgba::u8(66, 133, 244, 0.98 * a));
                    }
                } else {
                    self.fill_circle(cx, cy, disk_r, Rgba::u8(66, 133, 244, 0.98 * a));
                }
                self.draw_circle(cx, cy, disk_r - 0.5, 1.0, Rgba::u8(255, 255, 255, 0.28 * a));
                let sw = (radius * 0.20).clamp(1.6, 3.2);
                self.draw_line(cx, cy - radius * 0.58, cx, cy + radius * 0.58, sw, white);
                self.draw_line(cx - radius * 0.58, cy, cx + radius * 0.58, cy, sw, white);
                self.fill_circle(cx, cy, radius * 0.24, white);
            }
            // 5. Messenger: Nền tròn gradient xanh-tím-hồng + Bong bóng chat trắng + Tia sét tím
            "messenger" => {
                if self.messenger_grad.is_none() {
                    self.messenger_grad = self.make_linear_brush(&[
                        D2D1_GRADIENT_STOP {
                            position: 0.0,
                            color: Rgba::u8(0, 178, 255, 1.0).to_d2d(),
                        },
                        D2D1_GRADIENT_STOP {
                            position: 0.52,
                            color: Rgba::u8(155, 54, 255, 1.0).to_d2d(),
                        },
                        D2D1_GRADIENT_STOP {
                            position: 1.0,
                            color: Rgba::u8(255, 82, 128, 1.0).to_d2d(),
                        },
                    ]);
                }
                if a >= 0.98 {
                    if let Some(ref grad) = self.messenger_grad {
                        let el = D2D1_ELLIPSE {
                            point: D2D_POINT_2F { x: cx, y: cy },
                            radiusX: disk_r,
                            radiusY: disk_r,
                        };
                        unsafe {
                            grad.SetStartPoint(D2D_POINT_2F {
                                x: cx - disk_r,
                                y: cy + disk_r,
                            });
                            grad.SetEndPoint(D2D_POINT_2F {
                                x: cx + disk_r,
                                y: cy - disk_r,
                            });
                            self.dc.FillEllipse(&el, grad);
                        }
                    } else {
                        self.fill_circle(cx, cy, disk_r, Rgba::u8(139, 92, 246, 0.98 * a));
                    }
                } else {
                    self.fill_circle(cx, cy, disk_r, Rgba::u8(139, 92, 246, 0.98 * a));
                }
                self.draw_circle(cx, cy, disk_r - 0.5, 1.0, Rgba::u8(255, 255, 255, 0.28 * a));
                let bub_r = radius * 0.55;
                self.fill_circle(cx, cy - radius * 0.03, bub_r, white);
                self.fill_circle(cx - radius * 0.34, cy + radius * 0.42, radius * 0.14, white);
                let bolt = Rgba::u8(124, 58, 237, 0.98 * a);
                let bw = (radius * 0.15).clamp(1.2, 2.6);
                let p0 = (cx - radius * 0.31, cy + radius * 0.14);
                let p1 = (cx - radius * 0.04, cy - radius * 0.16);
                let p2 = (cx + radius * 0.08, cy + radius * 0.04);
                let p3 = (cx + radius * 0.31, cy - radius * 0.20);
                self.draw_line(p0.0, p0.1, p1.0, p1.1, bw, bolt);
                self.draw_line(p1.0, p1.1, p2.0, p2.1, bw, bolt);
                self.draw_line(p2.0, p2.1, p3.0, p3.1, bw, bolt);
            }
            // 6. Facebook: Nền xanh #1877F2 + chữ f trắng đậm chuẩn
            "facebook" => {
                self.fill_circle(cx, cy, disk_r, Rgba::u8(24, 119, 242, 0.98 * a));
                self.draw_circle(cx, cy, disk_r - 0.5, 1.0, Rgba::u8(255, 255, 255, 0.26 * a));
                self.draw_text(
                    "f",
                    cx - radius,
                    cy - radius * 0.92,
                    radius * 2.0,
                    radius * 2.0,
                    "Segoe UI",
                    (radius * 1.48).max(11.0),
                    800,
                    white,
                    TextAlign::Center,
                    false,
                );
            }
            // 7. Gmail: Đĩa trắng sáng + chữ M phong bì đỏ Google #EA4335
            "gmail" => {
                self.fill_circle(cx, cy, disk_r, Rgba::u8(248, 250, 252, 0.98 * a));
                self.draw_circle(cx, cy, disk_r - 0.5, 1.0, Rgba::u8(234, 67, 53, 0.35 * a));
                let red = Rgba::u8(234, 67, 53, 0.98 * a);
                let sw = (radius * 0.19).clamp(1.6, 3.2);
                let lx = cx - radius * 0.44;
                let rx = cx + radius * 0.44;
                let ty = cy - radius * 0.30;
                let by = cy + radius * 0.34;
                self.draw_line(lx, by, lx, ty, sw, Rgba::u8(66, 133, 244, 0.98 * a));
                self.draw_line(rx, by, rx, ty, sw, Rgba::u8(52, 168, 83, 0.98 * a));
                self.draw_line(lx, ty, cx, cy + radius * 0.08, sw, red);
                self.draw_line(
                    rx,
                    ty,
                    cx,
                    cy + radius * 0.08,
                    sw,
                    Rgba::u8(251, 188, 5, 0.98 * a),
                );
            }
            // 8. WhatsApp: Nền xanh #25D366 + vòng thoại trắng
            "whatsapp" => {
                self.fill_circle(cx, cy, disk_r, Rgba::u8(37, 211, 102, 0.98 * a));
                self.draw_circle(cx, cy, disk_r - 0.5, 1.0, Rgba::u8(255, 255, 255, 0.28 * a));
                let sw = (radius * 0.14).clamp(1.3, 2.4);
                self.draw_circle(cx, cy - radius * 0.02, radius * 0.52, sw, white);
                self.draw_line(
                    cx - radius * 0.24,
                    cy - radius * 0.16,
                    cx + radius * 0.22,
                    cy + radius * 0.20,
                    sw * 1.15,
                    white,
                );
            }
            // 9. Telegram: Nền #2AABEE + Máy bay giấy trắng
            "telegram" => {
                self.fill_circle(cx, cy, disk_r, Rgba::u8(42, 171, 238, 0.98 * a));
                self.draw_circle(cx, cy, disk_r - 0.5, 1.0, Rgba::u8(255, 255, 255, 0.26 * a));
                let sw = (radius * 0.15).clamp(1.3, 2.6);
                let nose = (cx + radius * 0.46, cy - radius * 0.34);
                let left = (cx - radius * 0.44, cy + radius * 0.02);
                let mid = (cx - radius * 0.06, cy + radius * 0.16);
                let tail = (cx + radius * 0.26, cy + radius * 0.42);
                self.draw_line(left.0, left.1, nose.0, nose.1, sw, white);
                self.draw_line(nose.0, nose.1, tail.0, tail.1, sw, white);
                self.draw_line(left.0, left.1, mid.0, mid.1, sw, white);
                self.draw_line(mid.0, mid.1, nose.0, nose.1, sw * 0.85, white);
                self.draw_line(mid.0, mid.1, tail.0, tail.1, sw * 0.9, white);
            }
            // 10. Discord: Nền tím #5865F2 + khung mặt gamepad trắng
            "discord" => {
                self.fill_circle(cx, cy, disk_r, Rgba::u8(88, 101, 242, 0.98 * a));
                self.draw_circle(cx, cy, disk_r - 0.5, 1.0, Rgba::u8(255, 255, 255, 0.26 * a));
                self.fill_rounded_rect(
                    cx - radius * 0.52,
                    cy - radius * 0.34,
                    radius * 1.04,
                    radius * 0.68,
                    radius * 0.28,
                    white,
                );
                let bg = Rgba::u8(88, 101, 242, 0.98 * a);
                self.fill_circle(cx - radius * 0.20, cy + radius * 0.02, radius * 0.12, bg);
                self.fill_circle(cx + radius * 0.20, cy + radius * 0.02, radius * 0.12, bg);
            }
            // 11. Slack: Nền tím đậm #4A154B + lưới # 4 màu Slack chuẩn
            "slack" => {
                self.fill_circle(cx, cy, disk_r, Rgba::u8(74, 21, 75, 0.98 * a));
                self.draw_circle(cx, cy, disk_r - 0.5, 1.0, Rgba::u8(255, 255, 255, 0.26 * a));
                let sw = (radius * 0.18).clamp(1.4, 3.0);
                let off = radius * 0.22;
                let len = radius * 0.44;
                self.draw_line(
                    cx - off,
                    cy - len,
                    cx - off,
                    cy + len,
                    sw,
                    Rgba::u8(54, 197, 240, 0.98 * a),
                );
                self.draw_line(
                    cx + off,
                    cy - len,
                    cx + off,
                    cy + len,
                    sw,
                    Rgba::u8(46, 182, 125, 0.98 * a),
                );
                self.draw_line(
                    cx - len,
                    cy - off,
                    cx + len,
                    cy - off,
                    sw,
                    Rgba::u8(224, 30, 90, 0.98 * a),
                );
                self.draw_line(
                    cx - len,
                    cy + off,
                    cx + len,
                    cy + off,
                    sw,
                    Rgba::u8(236, 178, 46, 0.98 * a),
                );
            }
            // 12. YouTube: Nền đỏ #FF0000 + nút Play trắng
            "youtube" => {
                self.fill_circle(cx, cy, disk_r, Rgba::u8(250, 250, 250, 0.98 * a));
                let (w, h) = (radius * 1.30, radius * 0.92);
                let red = Rgba::u8(255, 0, 0, a);
                self.fill_rounded_rect(cx - w * 0.5, cy - h * 0.5, w, h, radius * 0.24, red);
                let corner = |x: f32, y: f32| [x, y, x, y, x, y];
                let play = [corner(0.28, 0.0), corner(-0.18, 0.26)];
                self.fill_path(cx, cy, radius, (-0.18, -0.26), &play, white);
            }
            // 13. GitHub: Octocat trên đĩa đen
            "github" => {
                self.fill_circle(cx, cy, disk_r, Rgba::u8(24, 29, 38, 0.98 * a));
                self.fill_path(cx, cy, disk_r * 0.94, (0.0, -1.0), &GITHUB_MARK, white);
            }
            // 14. Security / Windows Defender: Khiên xanh + dấu tick trắng
            "security" => {
                self.fill_circle(cx, cy, disk_r, Rgba::u8(0, 120, 212, 0.98 * a));
                self.draw_circle(cx, cy, disk_r - 0.5, 1.0, Rgba::u8(255, 255, 255, 0.30 * a));
                let sw = (radius * 0.16).clamp(1.4, 2.6);
                self.draw_line(
                    cx - radius * 0.28,
                    cy + radius * 0.02,
                    cx - radius * 0.04,
                    cy + radius * 0.28,
                    sw,
                    white,
                );
                self.draw_line(
                    cx - radius * 0.04,
                    cy + radius * 0.28,
                    cx + radius * 0.36,
                    cy - radius * 0.24,
                    sw,
                    white,
                );
            }
            // Fallback: Đĩa tròn màu thương hiệu + chữ viết tắt
            _ => {
                let col = Rgba::from_hex(hex, 0.98 * a);
                self.fill_circle(cx, cy, disk_r, col);
                self.draw_circle(cx, cy, disk_r - 0.5, 1.0, Rgba::u8(255, 255, 255, 0.26 * a));
                self.draw_text(
                    badge,
                    cx - radius,
                    cy - radius,
                    radius * 2.0,
                    radius * 2.0,
                    family,
                    (radius * 0.78).max(8.5),
                    700,
                    theme::on_color(col.with_alpha(1.0)).fade(0.98 * a),
                    TextAlign::Center,
                    false,
                );
            }
        }
    }

    /// Vẽ biểu tượng mũi tên Reply (`↩`) sắc nét kiểu MuBar/iOS để gắn trên từng thanh thông báo.
    pub fn draw_reply_icon(&self, cx: f32, cy: f32, size: f32, color: Rgba) {
        if size <= 1.0 || color.a <= 0.005 {
            return;
        }
        let s = size * 0.5;
        let sw = (size * 0.145).clamp(1.2, 2.0);
        // Đầu mũi tên quay trái
        let tip = (cx - s * 0.72, cy - s * 0.12);
        self.draw_line(tip.0, tip.1, tip.0 + s * 0.48, tip.1 - s * 0.44, sw, color);
        self.draw_line(tip.0, tip.1, tip.0 + s * 0.48, tip.1 + s * 0.44, sw, color);
        // Thân ngang uốn xuống bên phải
        let bend = (cx + s * 0.44, cy - s * 0.12);
        let tail = (cx + s * 0.68, cy + s * 0.56);
        self.draw_line(tip.0 + s * 0.12, tip.1, bend.0, bend.1, sw, color);
        self.draw_line(bend.0, bend.1, cx + s * 0.68, cy + s * 0.16, sw, color);
        self.draw_line(cx + s * 0.68, cy + s * 0.16, tail.0, tail.1, sw, color);
    }

    pub fn draw_line(&self, x1: f32, y1: f32, x2: f32, y2: f32, stroke: f32, color: Rgba) {
        self.set_brush(color);
        unsafe {
            self.dc.DrawLine(
                D2D_POINT_2F { x: x1, y: y1 },
                D2D_POINT_2F { x: x2, y: y2 },
                &self.brush,
                stroke,
                self.round_stroke.as_ref(),
            );
        }
    }

    pub fn push_rect_clip(&self, x: f32, y: f32, w: f32, h: f32) {
        unsafe {
            self.dc.PushAxisAlignedClip(
                &D2D_RECT_F {
                    left: x,
                    top: y,
                    right: x + w,
                    bottom: y + h,
                },
                D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
            );
        }
    }

    pub fn pop_rect_clip(&self) {
        unsafe {
            self.dc.PopAxisAlignedClip();
        }
    }

    fn get_text_format(
        &mut self,
        family: &str,
        size: f32,
        weight: u16,
        align: TextAlign,
    ) -> Option<IDWriteTextFormat> {
        let fam = if family.trim().is_empty() {
            "Segoe UI Variable Text"
        } else {
            family.trim()
        };
        let key = TextFormatKey {
            family: fam.to_string(),
            size_tenths: (size * 10.0).round() as u32,
            weight,
            align,
        };
        if let Some(fmt) = self.format_cache.get(&key) {
            return Some(fmt.clone());
        }
        if self.format_cache.len() > 32 {
            self.format_cache.clear();
        }

        let wide_family = to_wide(&key.family);
        let wide_locale = [
            b'e' as u16,
            b'n' as u16,
            b'-' as u16,
            b'U' as u16,
            b'S' as u16,
            0,
        ];

        unsafe {
            let fmt = self
                .dwrite
                .CreateTextFormat(
                    PCWSTR(wide_family.as_ptr()),
                    None,
                    DWRITE_FONT_WEIGHT(weight.clamp(100, 900) as i32),
                    DWRITE_FONT_STYLE_NORMAL,
                    DWRITE_FONT_STRETCH_NORMAL,
                    size.max(8.0),
                    PCWSTR(wide_locale.as_ptr()),
                )
                .ok()?;

            let ta = match align {
                TextAlign::Left => DWRITE_TEXT_ALIGNMENT_LEADING,
                TextAlign::Center => DWRITE_TEXT_ALIGNMENT_CENTER,
            };
            let _ = fmt.SetTextAlignment(ta);
            let _ = fmt.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
            let _ = fmt.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);

            if let Ok(ellipsis) = self.dwrite.CreateEllipsisTrimmingSign(&fmt) {
                let trim = DWRITE_TRIMMING {
                    granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                    delimiter: 0,
                    delimiterCount: 0,
                };
                let _ = fmt.SetTrimming(&trim, &ellipsis);
            }

            self.format_cache.insert(key, fmt.clone());
            Some(fmt)
        }
    }

    pub fn measure_text_width(&mut self, text: &str, family: &str, size: f32, weight: u16) -> f32 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        text.hash(&mut h);
        0xffu8.hash(&mut h);
        family.hash(&mut h);
        (size * 10.0).round().to_bits().hash(&mut h);
        weight.hash(&mut h);
        let cache_key = h.finish();
        if let Some(&w) = self.width_cache.get(&cache_key) {
            return w;
        }
        let Some(fmt) = self.get_text_format(family, size, weight, TextAlign::Left) else {
            return text.len() as f32 * size * 0.55;
        };
        let measured = with_utf16(text, |wide| unsafe {
            let Ok(layout): Result<IDWriteTextLayout, _> =
                self.dwrite.CreateTextLayout(wide, &fmt, 2000.0, 100.0)
            else {
                return text.len() as f32 * size * 0.55;
            };
            let mut metrics = Default::default();
            if layout.GetMetrics(&mut metrics).is_ok() {
                return metrics.widthIncludingTrailingWhitespace;
            }
            text.len() as f32 * size * 0.55
        });
        if self.width_cache.len() >= 128 {
            self.width_cache.clear();
        }
        self.width_cache.insert(cache_key, measured);
        measured
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_text(
        &mut self,
        text: &str,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        family: &str,
        size: f32,
        weight: u16,
        color: Rgba,
        align: TextAlign,
        crisp_shadow: bool,
    ) {
        if text.is_empty() || w <= 1.0 || h <= 1.0 || color.a <= 0.001 {
            return;
        }
        let Some(fmt) = self.get_text_format(family, size, weight, align) else {
            return;
        };
        // Bám vào điểm ảnh thật (không phải DIP) để các dòng cách đều ở 125% và 150%.
        let origin = D2D_POINT_2F {
            x: self.snap(x),
            y: self.snap(y),
        };
        // Bóng đen chỉ có ích cho chữ sáng.
        let shadow = crisp_shadow && theme::luminance(color) > 0.4;
        with_utf16(text, |wide| unsafe {
            let Ok(layout) = self.dwrite.CreateTextLayout(wide, &fmt, w, h) else {
                return;
            };
            if shadow {
                self.set_brush(Rgba::new(0.0, 0.0, 0.0, 0.10 * color.a));
                self.dc.DrawTextLayout(
                    D2D_POINT_2F {
                        y: origin.y + 0.6,
                        ..origin
                    },
                    &layout,
                    &self.brush,
                    D2D1_DRAW_TEXT_OPTIONS_NONE,
                );
            }
            // Không cắt theo chiều dọc: dấu nặng và chân chữ có thể vượt nhẹ khỏi ô.
            // Chiều ngang đã có dấu … của DirectWrite.
            self.set_brush(color);
            self.dc.DrawTextLayout(
                origin,
                &layout,
                &self.brush,
                D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT,
            );
        });
    }

    /// Làm tròn một toạ độ hoặc khoảng cách (DIP) về điểm ảnh thật gần nhất.
    pub fn snap(&self, v: f32) -> f32 {
        let k = self.dpi / 96.0;
        (v * k).round() / k
    }

    /// Dấu chấm than trong đĩa tròn, báo tin lỗi mà không chỉ dựa vào màu.
    pub fn draw_alert_icon(&self, cx: f32, cy: f32, r: f32, color: Rgba) {
        self.fill_circle(cx, cy, r, color);
        let mark = theme::on_color(color).with_alpha(color.a);
        let w = (r * 0.28).max(1.2);
        self.draw_line(cx, cy - r * 0.48, cx, cy + r * 0.08, w, mark);
        self.fill_circle(cx, cy + r * 0.50, w * 0.62, mark);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn from_hex_never_panics_on_multibyte_6byte_unicode_strings() {
        let valid = Rgba::from_hex("#0EA5E9", 1.0);
        assert!((valid.r - 14.0 / 255.0).abs() < 0.001);
        // Chuỗi 6 byte UTF-8 (trước đây panic khi cắt &s[0..2] giữa ký tự!)
        let uni6 = "đỏ!"; // đ(2) + ỏ(3) + !(1) = 6 bytes
        assert_eq!(uni6.len(), 6);
        let fallback = Rgba::from_hex(uni6, 0.8);
        assert!((fallback.r - 56.0 / 255.0).abs() < 0.001);
        assert!((fallback.a - 0.8).abs() < 0.001);
        let invalid = Rgba::from_hex("#zzzzzz", 1.0);
        assert!((invalid.b - 248.0 / 255.0).abs() < 0.001);
    }
}
