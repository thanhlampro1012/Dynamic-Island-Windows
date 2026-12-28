//! Hiệu ứng Kính lỏng (Liquid Glass) thời gian thực bằng `Windows.UI.Composition`
//! (`HostBackdropBrush` + D2D1 `GaussianBlur` + `Saturation` + `CompositionRoundedRectangleGeometry`).

use std::cell::RefCell;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::core::{implement, Interface, GUID, HSTRING, PCWSTR};
use windows::Foundation::Numerics::{Vector2, Vector3};
use windows::Foundation::{IPropertyValue, PropertyValue, TimeSpan};
use windows::Graphics::Effects::{
    IGraphicsEffect, IGraphicsEffectSource, IGraphicsEffectSource_Impl, IGraphicsEffect_Impl,
};
use windows::System::DispatcherQueueController;
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Direct2D::{CLSID_D2D1GaussianBlur, CLSID_D2D1Saturation};
use windows::Win32::Graphics::Dxgi::IDXGISwapChain1;
use windows::Win32::System::WinRT::Composition::{ICompositorDesktopInterop, ICompositorInterop};
use windows::Win32::System::WinRT::Graphics::Direct2D::{
    IGraphicsEffectD2D1Interop, IGraphicsEffectD2D1Interop_Impl, GRAPHICS_EFFECT_PROPERTY_MAPPING,
    GRAPHICS_EFFECT_PROPERTY_MAPPING_DIRECT,
};
use windows::Win32::System::WinRT::{
    CreateDispatcherQueueController, DispatcherQueueOptions, DQTAT_COM_NONE, DQTYPE_THREAD_CURRENT,
};
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::{
    CompositionEffectSourceParameter, CompositionRoundedRectangleGeometry, Compositor,
    ContainerVisual, SpriteVisual,
};

#[implement(IGraphicsEffect, IGraphicsEffectSource, IGraphicsEffectD2D1Interop)]
struct GaussianBlurEffect {
    name: Mutex<HSTRING>,
    blur_amount: f32,
    source: IGraphicsEffectSource,
}

impl IGraphicsEffectSource_Impl for GaussianBlurEffect_Impl {}

impl IGraphicsEffect_Impl for GaussianBlurEffect_Impl {
    fn Name(&self) -> windows::core::Result<HSTRING> {
        Ok(self.name.lock().map(|g| g.clone()).unwrap_or_default())
    }

    fn SetName(&self, name: &HSTRING) -> windows::core::Result<()> {
        if let Ok(mut g) = self.name.lock() {
            *g = name.clone();
        }
        Ok(())
    }
}

impl IGraphicsEffectD2D1Interop_Impl for GaussianBlurEffect_Impl {
    fn GetEffectId(&self) -> windows::core::Result<GUID> {
        Ok(CLSID_D2D1GaussianBlur)
    }

    fn GetNamedPropertyMapping(
        &self,
        name: &PCWSTR,
        index: *mut u32,
        mapping: *mut GRAPHICS_EFFECT_PROPERTY_MAPPING,
    ) -> windows::core::Result<()> {
        let s = unsafe { name.to_string().unwrap_or_default() };
        unsafe {
            match s.as_str() {
                "BlurAmount" => {
                    *index = 0;
                    *mapping = GRAPHICS_EFFECT_PROPERTY_MAPPING_DIRECT;
                    Ok(())
                }
                _ => Err(windows::core::Error::from(
                    windows::Win32::Foundation::E_INVALIDARG,
                )),
            }
        }
    }

    fn GetPropertyCount(&self) -> windows::core::Result<u32> {
        Ok(3)
    }

    fn GetProperty(&self, index: u32) -> windows::core::Result<IPropertyValue> {
        let insp = match index {
            0 => PropertyValue::CreateSingle(self.blur_amount)?,
            1 => PropertyValue::CreateUInt32(1)?, // Balanced optimization
            2 => PropertyValue::CreateUInt32(1)?, // Hard border mode
            _ => {
                return Err(windows::core::Error::from(
                    windows::Win32::Foundation::E_INVALIDARG,
                ))
            }
        };
        insp.cast()
    }

    fn GetSource(&self, index: u32) -> windows::core::Result<IGraphicsEffectSource> {
        if index == 0 {
            Ok(self.source.clone())
        } else {
            Err(windows::core::Error::from(
                windows::Win32::Foundation::E_INVALIDARG,
            ))
        }
    }

    fn GetSourceCount(&self) -> windows::core::Result<u32> {
        Ok(1)
    }
}

#[implement(IGraphicsEffect, IGraphicsEffectSource, IGraphicsEffectD2D1Interop)]
struct SaturationEffect {
    name: Mutex<HSTRING>,
    saturation: f32,
    source: IGraphicsEffectSource,
}

impl IGraphicsEffectSource_Impl for SaturationEffect_Impl {}

impl IGraphicsEffect_Impl for SaturationEffect_Impl {
    fn Name(&self) -> windows::core::Result<HSTRING> {
        Ok(self.name.lock().map(|g| g.clone()).unwrap_or_default())
    }

    fn SetName(&self, name: &HSTRING) -> windows::core::Result<()> {
        if let Ok(mut g) = self.name.lock() {
            *g = name.clone();
        }
        Ok(())
    }
}

impl IGraphicsEffectD2D1Interop_Impl for SaturationEffect_Impl {
    fn GetEffectId(&self) -> windows::core::Result<GUID> {
        Ok(CLSID_D2D1Saturation)
    }

    fn GetNamedPropertyMapping(
        &self,
        _name: &PCWSTR,
        _index: *mut u32,
        _mapping: *mut GRAPHICS_EFFECT_PROPERTY_MAPPING,
    ) -> windows::core::Result<()> {
        Err(windows::core::Error::from(
            windows::Win32::Foundation::E_INVALIDARG,
        ))
    }

    fn GetPropertyCount(&self) -> windows::core::Result<u32> {
        Ok(1)
    }

    fn GetProperty(&self, index: u32) -> windows::core::Result<IPropertyValue> {
        if index == 0 {
            PropertyValue::CreateSingle(self.saturation)?.cast()
        } else {
            Err(windows::core::Error::from(
                windows::Win32::Foundation::E_INVALIDARG,
            ))
        }
    }

    fn GetSource(&self, index: u32) -> windows::core::Result<IGraphicsEffectSource> {
        if index == 0 {
            Ok(self.source.clone())
        } else {
            Err(windows::core::Error::from(
                windows::Win32::Foundation::E_INVALIDARG,
            ))
        }
    }

    fn GetSourceCount(&self) -> windows::core::Result<u32> {
        Ok(1)
    }
}

thread_local! {
    static DQ_CONTROLLER: RefCell<Option<DispatcherQueueController>> = const { RefCell::new(None) };
}

fn ensure_thread_dispatcher_queue() -> Result<(), String> {
    DQ_CONTROLLER.with(|cell| {
        if cell.borrow().is_some() {
            return Ok(());
        }
        let dq_opts = DispatcherQueueOptions {
            dwSize: std::mem::size_of::<DispatcherQueueOptions>() as u32,
            threadType: DQTYPE_THREAD_CURRENT,
            apartmentType: DQTAT_COM_NONE,
        };
        let controller = unsafe { CreateDispatcherQueueController(dq_opts) }
            .map_err(|e| format!("CreateDispatcherQueueController failed: {e}"))?;
        *cell.borrow_mut() = Some(controller);
        Ok(())
    })
}

fn build_liquid_glass_brush(
    compositor: &Compositor,
    host_backdrop: &windows::UI::Composition::CompositionBackdropBrush,
    blur_sigma: f32,
    saturation: f32,
) -> Result<windows::UI::Composition::CompositionEffectBrush, String> {
    let src_param = CompositionEffectSourceParameter::Create(&HSTRING::from("backdrop"))
        .map_err(|e| e.to_string())?;
    let blur: IGraphicsEffectSource = GaussianBlurEffect {
        name: Mutex::new(HSTRING::from("Blur")),
        blur_amount: blur_sigma,
        source: src_param.cast().map_err(|e| e.to_string())?,
    }
    .into();
    let sat: IGraphicsEffect = SaturationEffect {
        name: Mutex::new(HSTRING::from("Sat")),
        saturation,
        source: blur,
    }
    .into();

    let effect_factory = compositor
        .CreateEffectFactory(&sat)
        .map_err(|e| format!("CreateEffectFactory failed: {e}"))?;
    let effect_brush = effect_factory
        .CreateBrush()
        .map_err(|e| format!("CreateBrush failed: {e}"))?;
    effect_brush
        .SetSourceParameter(&HSTRING::from("backdrop"), host_backdrop)
        .map_err(|e| e.to_string())?;
    Ok(effect_brush)
}

/// Nền Kính lỏng (Liquid Glass) chạy trực tiếp trên DWM GPU phía dưới swapchain Direct2D.
pub struct CompositionBackdrop {
    compositor: Compositor,
    _target: DesktopWindowTarget,
    _root: ContainerVisual,
    backdrop_visual: SpriteVisual,
    clip_geom: CompositionRoundedRectangleGeometry,
    content_visual: SpriteVisual,
    last_rect: (f32, f32, f32, f32, f32, f32),
    last_root_xform: (f32, f32, f32),
    /// Lần trượt đang chạy, nhận diện bằng mốc bắt đầu.
    slide: Option<Instant>,
}

impl Drop for CompositionBackdrop {
    fn drop(&mut self) {
        let _ = self._target.Close();
        let _ = self.compositor.Close();
    }
}

impl CompositionBackdrop {
    pub fn new(
        hwnd: HWND,
        swap_chain: &IDXGISwapChain1,
        phys_w: u32,
        phys_h: u32,
    ) -> Result<Self, String> {
        ensure_thread_dispatcher_queue()?;
        unsafe {
            let compositor =
                Compositor::new().map_err(|e| format!("Compositor::new failed: {e}"))?;
            let desktop_interop: ICompositorDesktopInterop = compositor
                .cast()
                .map_err(|e| format!("Cast ICompositorDesktopInterop failed: {e}"))?;
            let target = desktop_interop
                .CreateDesktopWindowTarget(hwnd, true)
                .map_err(|e| format!("CreateDesktopWindowTarget failed: {e}"))?;

            let root = compositor
                .CreateContainerVisual()
                .map_err(|e| format!("CreateContainerVisual failed: {e}"))?;
            root.SetSize(Vector2 {
                X: phys_w as f32,
                Y: phys_h as f32,
            })
            .map_err(|e| e.to_string())?;
            target.SetRoot(&root).map_err(|e| e.to_string())?;

            // Lớp 0: Kính lỏng pha lê v5 (Gaussian blur 32px + Saturation 1.72x cho chiều sâu quang học cực mượt)
            let host_backdrop = compositor
                .CreateHostBackdropBrush()
                .map_err(|e| format!("CreateHostBackdropBrush failed: {e}"))?;
            let glass_brush = build_liquid_glass_brush(&compositor, &host_backdrop, 32.0, 1.72)?;

            let backdrop_visual = compositor.CreateSpriteVisual().map_err(|e| e.to_string())?;
            backdrop_visual
                .SetBrush(&glass_brush)
                .map_err(|e| e.to_string())?;
            let _ = backdrop_visual.SetIsVisible(false);

            let clip_geom = compositor
                .CreateRoundedRectangleGeometry()
                .map_err(|e| e.to_string())?;
            let clip = compositor
                .CreateGeometricClipWithGeometry(&clip_geom)
                .map_err(|e| e.to_string())?;
            backdrop_visual.SetClip(&clip).map_err(|e| e.to_string())?;

            // Lớp 1: SwapChain Direct2D / DirectWrite nằm ngay phía trên lớp kính
            let interop: ICompositorInterop = compositor
                .cast()
                .map_err(|e| format!("Cast ICompositorInterop failed: {e}"))?;
            let sc_unk: windows::core::IUnknown = swap_chain.cast().map_err(|e| e.to_string())?;
            let surface = interop
                .CreateCompositionSurfaceForSwapChain(&sc_unk)
                .map_err(|e| format!("CreateCompositionSurfaceForSwapChain failed: {e}"))?;
            let surface_brush = compositor
                .CreateSurfaceBrushWithSurface(&surface)
                .map_err(|e| e.to_string())?;

            let content_visual = compositor.CreateSpriteVisual().map_err(|e| e.to_string())?;
            content_visual
                .SetBrush(&surface_brush)
                .map_err(|e| e.to_string())?;
            content_visual
                .SetSize(Vector2 {
                    X: phys_w as f32,
                    Y: phys_h as f32,
                })
                .map_err(|e| e.to_string())?;

            let children = root.Children().map_err(|e| e.to_string())?;
            children
                .InsertAtTop(&backdrop_visual)
                .map_err(|e| e.to_string())?;
            children
                .InsertAtTop(&content_visual)
                .map_err(|e| e.to_string())?;

            Ok(Self {
                compositor,
                _target: target,
                _root: root,
                backdrop_visual,
                clip_geom,
                content_visual,
                last_rect: (-1.0, -1.0, -1.0, -1.0, -1.0, -1.0),
                last_root_xform: (0.0, 0.0, 1.0),
                slide: None,
            })
        }
    }

    pub fn resize_surface(&self, phys_w: u32, phys_h: u32) {
        let sz = Vector2 {
            X: phys_w as f32,
            Y: phys_h as f32,
        };
        let _ = self._root.SetSize(sz);
        let _ = self.content_visual.SetSize(sz);
    }

    pub fn hide(&mut self) {
        if self.last_rect.5 != 0.0 {
            self.last_rect = (-1.0, -1.0, -1.0, -1.0, -1.0, 0.0);
            let _ = self.backdrop_visual.SetIsVisible(false);
            let _ = self.backdrop_visual.SetOpacity(0.0);
        }
    }

    /// Dịch chuyển & làm mờ đồng bộ CẢ lớp kính (`backdrop_visual`) lẫn nội dung (`content_visual`)
    /// trên cùng `ContainerVisual` gốc của DWM GPU -> 0% lệch pha, 0% rung viền kính khi trượt!
    pub fn set_root_transform(&mut self, dx_dip: f32, dy_dip: f32, dpi_scale: f32, opacity: f32) {
        let px = dx_dip * dpi_scale;
        let py = dy_dip * dpi_scale;
        let op = opacity.clamp(0.0, 1.0);
        let (lx, ly, lo) = self.last_root_xform;
        if self.slide.take().is_some() {
            let _ = self._root.StopAnimation(&HSTRING::from("Offset"));
            let _ = self._root.StopAnimation(&HSTRING::from("Opacity"));
        } else if (px - lx).abs() < 0.15 && (py - ly).abs() < 0.15 && (op - lo).abs() < 0.004 {
            return;
        }
        self.last_root_xform = (px, py, op);
        let _ = self._root.SetOffset(Vector3 {
            X: px,
            Y: py,
            Z: 0.0,
        });
        let _ = self._root.SetOpacity(op);
    }

    /// Trượt cả khối kính và chữ bằng hoạt ảnh của bộ dựng hình Windows: chạy đúng nhịp màn hình
    /// kể cả khi luồng của app đang bận. Gọi lại với cùng `key` thì bỏ qua.
    /// `from`/`to` là `(dx, dy, độ mờ)` tính theo pixel vật lý.
    pub fn slide_root(
        &mut self,
        key: Instant,
        from: (f32, f32, f32),
        to: (f32, f32, f32),
        left: Duration,
        ease_out: bool,
    ) {
        if self.slide == Some(key) {
            return;
        }
        // Đang trượt dở thì đi tiếp từ vị trí hiện tại, không nhảy về đầu.
        let from = self.slide.is_none().then_some(from);
        if self.start_slide(from, to, left, ease_out).is_ok() {
            self.slide = Some(key);
        } else {
            self.set_root_transform(to.0, to.1, 1.0, to.2);
            self.slide = Some(key);
        }
        self.last_root_xform = to;
    }

    fn start_slide(
        &self,
        from: Option<(f32, f32, f32)>,
        to: (f32, f32, f32),
        left: Duration,
        ease_out: bool,
    ) -> windows::core::Result<()> {
        let at = |v: (f32, f32, f32)| Vector3 {
            X: v.0,
            Y: v.1,
            Z: 0.0,
        };
        let point = |x, y| Vector2 { X: x, Y: y };
        let (p1, p2) = if ease_out {
            (point(0.22, 1.0), point(0.36, 1.0))
        } else {
            (point(0.32, 0.0), point(0.67, 0.0))
        };
        let ease = self.compositor.CreateCubicBezierEasingFunction(p1, p2)?;
        let time = TimeSpan {
            Duration: left.as_nanos() as i64 / 100,
        };
        let offset = self.compositor.CreateVector3KeyFrameAnimation()?;
        let opacity = self.compositor.CreateScalarKeyFrameAnimation()?;
        if let Some(v) = from {
            offset.InsertKeyFrame(0.0, at(v))?;
            opacity.InsertKeyFrame(0.0, v.2)?;
        }
        offset.InsertKeyFrameWithEasingFunction(1.0, at(to), &ease)?;
        opacity.InsertKeyFrameWithEasingFunction(1.0, to.2, &ease)?;
        offset.SetDuration(time)?;
        opacity.SetDuration(time)?;
        self._root
            .StartAnimation(&HSTRING::from("Offset"), &offset)?;
        self._root
            .StartAnimation(&HSTRING::from("Opacity"), &opacity)
    }

    /// Đồng bộ chính xác khung cắt Kính lỏng theo tọa độ capsule đang hoạt ảnh (đồng bộ VSync DWM).
    #[allow(clippy::too_many_arguments)]
    pub fn update_capsule(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        r: f32,
        dpi_scale: f32,
        opacity: f32,
    ) {
        let px = x * dpi_scale;
        let py = y * dpi_scale;
        let pw = (w * dpi_scale).max(1.0);
        let ph = (h * dpi_scale).max(1.0);
        let pr = (r * dpi_scale).min(pw * 0.5).min(ph * 0.5).max(0.0);
        let op = opacity.clamp(0.0, 1.0);

        let (lx, ly, lw, lh, lr, lo) = self.last_rect;
        if (px - lx).abs() < 0.2
            && (py - ly).abs() < 0.2
            && (pw - lw).abs() < 0.2
            && (ph - lh).abs() < 0.2
            && (pr - lr).abs() < 0.2
            && (op - lo).abs() < 0.005
        {
            return;
        }
        self.last_rect = (px, py, pw, ph, pr, op);

        let _ = self.backdrop_visual.SetOffset(Vector3 {
            X: px,
            Y: py,
            Z: 0.0,
        });
        let _ = self.backdrop_visual.SetSize(Vector2 { X: pw, Y: ph });
        let _ = self.backdrop_visual.SetIsVisible(op > 0.005);
        let _ = self.backdrop_visual.SetOpacity(op);
        let _ = self.clip_geom.SetSize(Vector2 { X: pw, Y: ph });
        let _ = self.clip_geom.SetCornerRadius(Vector2 { X: pr, Y: pr });
    }
}
