//! Local first-page previews. Only bounded pixel buffers cross the worker boundary.
use std::{
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver, Sender},
};
use windows::{
    core::HSTRING,
    Data::Pdf::{PdfDocument, PdfPageRenderOptions},
    Graphics::Imaging::{
        BitmapAlphaMode, BitmapDecoder, BitmapPixelFormat, BitmapTransform, ColorManagementMode,
        ExifOrientationMode,
    },
    Storage::{StorageFile, Streams::InMemoryRandomAccessStream},
    Win32::System::WinRT::{RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED},
};

pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

fn dimensions(w: f32, h: f32) -> Option<(u32, u32)> {
    if !w.is_finite() || !h.is_finite() || w < 1.0 || h < 1.0 {
        return None;
    }
    let scale = (512.0 / w.max(h)).min(1.0);
    Some((
        (w * scale).round().max(1.0) as u32,
        (h * scale).round().max(1.0) as u32,
    ))
}

fn supported(path: &Path) -> bool {
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or_default();
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "pdf" | "png" | "jpg" | "jpeg" | "bmp" | "gif" | "webp"
    )
}

fn load(path: &Path) -> Option<Frame> {
    use std::os::windows::fs::MetadataExt;
    use windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_OFFLINE;
    // Skip UNC paths and offline files so hovering does not hydrate a placeholder.
    if !matches!(path.components().next()?, std::path::Component::Prefix(p)
        if matches!(p.kind(), std::path::Prefix::Disk(_)))
        || !path.is_absolute()
        || !supported(path)
    {
        return None;
    }
    let meta = path.metadata().ok()?;
    if !meta.is_file()
        || meta.len() > 100 * 1024 * 1024
        || meta.file_attributes() & FILE_ATTRIBUTE_OFFLINE.0 != 0
    {
        return None;
    }
    let native = path.components().collect::<PathBuf>();
    let file = StorageFile::GetFileFromPathAsync(&HSTRING::from(native.as_os_str()))
        .ok()?
        .get()
        .ok()?;
    let decoder = if path.extension()?.eq_ignore_ascii_case("pdf") {
        let pdf = PdfDocument::LoadFromFileAsync(&file).ok()?.get().ok()?;
        let page = pdf.GetPage(0).ok()?;
        let size = page.Size().ok()?;
        let (w, h) = dimensions(size.Width, size.Height)?;
        let options = PdfPageRenderOptions::new().ok()?;
        options.SetDestinationWidth(w).ok()?;
        options.SetDestinationHeight(h).ok()?;
        let stream = InMemoryRandomAccessStream::new().ok()?;
        page.RenderWithOptionsToStreamAsync(&stream, &options)
            .ok()?
            .get()
            .ok()?;
        page.Close().ok()?;
        stream.Seek(0).ok()?;
        BitmapDecoder::CreateAsync(&stream).ok()?.get().ok()?
    } else {
        let stream = file.OpenReadAsync().ok()?.get().ok()?;
        BitmapDecoder::CreateAsync(&stream).ok()?.get().ok()?
    };
    let w = decoder.PixelWidth().ok()?;
    let h = decoder.PixelHeight().ok()?;
    if u64::from(w) * u64::from(h) > 64_000_000 {
        return None;
    }
    let (width, height) = dimensions(w as f32, h as f32)?;
    let transform = BitmapTransform::new().ok()?;
    transform.SetScaledWidth(width).ok()?;
    transform.SetScaledHeight(height).ok()?;
    let data = decoder
        .GetPixelDataTransformedAsync(
            BitmapPixelFormat::Bgra8,
            BitmapAlphaMode::Premultiplied,
            &transform,
            ExifOrientationMode::RespectExifOrientation,
            ColorManagementMode::ColorManageToSRgb,
        )
        .ok()?
        .get()
        .ok()?
        .DetachPixelData()
        .ok()?;
    let (width, height) = if decoder.OrientedPixelWidth().ok()? != w {
        (height, width)
    } else {
        (width, height)
    };
    (data.len() == (width * height * 4) as usize).then(|| Frame {
        width,
        height,
        pixels: data.to_vec(),
    })
}

type Request = (PathBuf, Sender<Option<Frame>>);

#[derive(Default)]
pub struct Loader {
    worker: Option<Sender<Request>>,
    current: Option<PathBuf>,
    reply: Option<Receiver<Option<Frame>>>,
}

impl Loader {
    pub fn sync(
        &mut self,
        panel: Option<&mut crate::documents::Panel>,
        renderer: &crate::renderer::NativeRenderer,
        wake: impl Fn() + Send + 'static,
    ) {
        let Some(panel) = panel else {
            self.current = None;
            self.reply = None;
            return;
        };
        let wanted = panel.preview_path().filter(|p| supported(p));
        if wanted != self.current.as_deref() {
            self.current = wanted.map(Path::to_owned);
            self.reply = None;
            panel.thumbnail = None;
            if let Some(path) = &self.current {
                let worker = self.worker.get_or_insert_with(|| {
                    let (tx, rx) = mpsc::channel::<Request>();
                    std::thread::spawn(move || {
                        if unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.is_err() {
                            return;
                        }
                        while let Ok(request) = rx.recv() {
                            let (path, send) = rx.try_iter().last().unwrap_or(request);
                            if send.send(load(&path)).is_ok() {
                                wake();
                            }
                        }
                        unsafe { RoUninitialize() };
                    });
                    tx
                });
                // Replacing the receiver makes a late reply for the previous row harmless.
                let (send, recv) = mpsc::channel();
                if worker.send((path.clone(), send)).is_ok() {
                    self.reply = Some(recv);
                }
            }
        }
        if let Some(reply) = &self.reply {
            match reply.try_recv() {
                Ok(frame) => {
                    self.reply = None;
                    panel.thumbnail = frame.and_then(|f| renderer.document_art(&f));
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.reply = None;
                    self.worker = None;
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_local_image_without_distorting_pixels() {
        unsafe { RoInitialize(RO_INIT_MULTITHREADED).unwrap() };
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("icons/icon.png");
        let frame = load(&path);
        unsafe { RoUninitialize() };
        let frame = frame.expect("PNG preview");
        assert!(frame.width <= 512 && frame.height <= 512);
        assert!(frame.pixels.iter().any(|b| *b != 0));
    }

    #[test]
    #[ignore = "set DOCUMENT_SEARCH_TEST_PDF to a local PDF fixture"]
    fn renders_first_pdf_page() {
        unsafe { RoInitialize(RO_INIT_MULTITHREADED).unwrap() };
        let path = PathBuf::from(std::env::var_os("DOCUMENT_SEARCH_TEST_PDF").unwrap());
        let frame = load(&path);
        unsafe { RoUninitialize() };
        let frame = frame.expect("PDF preview");
        assert!(frame.width <= 512 && frame.height <= 512);
        assert!(frame
            .pixels
            .as_chunks::<4>()
            .0
            .iter()
            .any(|px| px[0] < 200 && px[3] > 0));
    }

    #[test]
    fn thumbnails_are_bounded_and_keep_aspect_ratio() {
        assert_eq!(dimensions(4000., 3000.), Some((512, 384)));
        assert_eq!(dimensions(128., 256.), Some((128, 256)));
        assert_eq!(dimensions(0., 100.), None);
        assert!(supported(Path::new("file.PDF")));
        assert!(!supported(Path::new("file.pdf.exe")));
    }
}
