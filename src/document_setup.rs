use crate::documents::{self, Setup};
use std::{
    ffi::OsString,
    os::windows::ffi::OsStringExt,
    path::PathBuf,
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};
use windows::core::{w, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::Controls::Dialogs::{
    GetOpenFileNameW, OFN_FILEMUSTEXIST, OFN_NOCHANGEDIR, OFN_PATHMUSTEXIST, OPENFILENAMEW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowW, MessageBoxW, PostMessageW, IDNO, IDYES, MB_ICONINFORMATION, MB_OK, MB_YESNO,
    MB_YESNOCANCEL, WM_COMMAND,
};

static CHECKING: AtomicBool = AtomicBool::new(false);

pub fn choose_cli(owner: HWND) -> Option<PathBuf> {
    let mut buf = vec![0u16; 32768];
    let filter: Vec<u16> = format!("Kensaku CLI\0{}\0\0", documents::CLI_NAMES.join(";"))
        .encode_utf16()
        .collect();
    let mut dialog = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: owner,
        lpstrFilter: PCWSTR(filter.as_ptr()),
        lpstrFile: PWSTR(buf.as_mut_ptr()),
        nMaxFile: buf.len() as u32,
        Flags: OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR,
        ..Default::default()
    };
    if !unsafe { GetOpenFileNameW(&mut dialog) }.as_bool() {
        return None;
    }
    let path = PathBuf::from(OsString::from_wide(
        &buf[..buf.iter().position(|&c| c == 0)?],
    ));
    (path.is_file()
        && path.is_absolute()
        && documents::CLI_NAMES.iter().any(|name| path.file_name().is_some_and(|file| file.eq_ignore_ascii_case(name))))
    .then_some(path)
}

pub fn save_error(owner: HWND, vi: bool) {
    let msg = if vi {
        "Không lưu được đường dẫn CLI."
    } else {
        "Could not save the CLI path."
    };
    unsafe {
        MessageBoxW(owner, &HSTRING::from(msg), w!("Dynamic Island"), MB_OK);
    }
}

pub fn show(
    owner: HWND,
    vi: bool,
    ms: u64,
    cli: Option<PathBuf>,
    report: impl FnOnce(&Setup) + Send + 'static,
) -> bool {
    if CHECKING.swap(true, Ordering::AcqRel) {
        return false;
    }
    let owner = owner.0 as isize;
    std::thread::spawn(move || {
        let owner = HWND(owner as *mut _);
        let tr = |viet, eng| if vi { viet } else { eng };
        let pw = unsafe { FindWindowW(w!("PieWheelOverlay"), PCWSTR::null()) }.is_ok();
        let peer = if pw {
            tr("đang chạy", "running")
        } else {
            tr("chưa chạy", "not running")
        };
        let exe = std::env::current_exe().unwrap_or_default();
        let setup =
            documents::check_setup(cli.as_deref(), Duration::from_millis(ms.clamp(100, 60000)));
        report(&setup);
        let (details, buttons) = match &setup {
            Setup::MissingCli => (
                tr(
                    "Chưa tìm thấy Kensaku CLI.\nYes: chọn kensaku-cli.exe. No: mở hướng dẫn cài.",
                    "Kensaku CLI not found.\nYes: choose kensaku-cli.exe. No: open the install guide.",
                ).to_string(),
                MB_YESNOCANCEL,
            ),
            Setup::Index(path, state) => {
                let files = tr("Số tệp trong chỉ mục", "Indexed files");
                let mut details = format!("CLI: {}\n{files}: {}", path.display(), state.files);
                if let Some(roots) = &state.roots {
                    details.push_str(tr("\nThư mục theo dõi", "\nWatched folders"));
                    if roots.is_empty() {
                        details.push_str(tr(" · Chưa chọn thư mục", " · None selected"));
                    }
                    for root in roots.iter().take(5) {
                        details.push_str("\n• ");
                        details.push_str(root);
                    }
                    if roots.len() > 5 {
                        let more = roots.len() - 5;
                        details.push_str(&if vi {
                            format!("\n… và {more} thư mục khác")
                        } else {
                            format!("\n… and {more} more folders")
                        });
                    }
                }
                if state.files == 0 {
                    details.push_str(tr(
                        "\n\nChỉ mục hiện có 0 tệp. Chọn thư mục có tài liệu và chờ quét xong. Mở Kensaku?",
                        "\n\nThe index has 0 files. Choose a folder containing documents and let the scan finish. Open Kensaku?",
                    ));
                    (details, MB_YESNO)
                } else {
                    details.push_str(tr(
                        "\n\nSẵn sàng tìm kiếm. Nếu thiếu tệp, hãy thêm thư mục chứa tệp vào Kensaku.",
                        "\n\nSearch is ready. If a file is missing, add its folder in Kensaku.",
                    ));
                    (details, MB_OK)
                }
            }
            Setup::MissingIndex(path) => {
                let text = tr("Chưa có chỉ mục. Mở Kensaku để chọn thư mục?", "No index yet. Open Kensaku to choose a folder?");
                (format!("CLI: {}\n{text}",path.display()), MB_YESNO)
            }
            Setup::Error(path,error) => {
                let text = tr("Chọn lại Kensaku CLI?", "Choose another Kensaku CLI?");
                (format!("CLI: {}\n{error}\n{text}",path.display()), MB_YESNO)
            }
        };
        let info = format!(
            "Dynamic Island {}\n{}\nPieWheel: {}\n\n{}",
            env!("CARGO_PKG_VERSION"),
            exe.display(),
            peer,
            details
        );
        let answer = unsafe {
            MessageBoxW(
                owner,
                &HSTRING::from(info),
                &HSTRING::from(tr(
                    "Giới thiệu và kiểm tra tìm kiếm",
                    "About and search setup",
                )),
                buttons | MB_ICONINFORMATION,
            )
        };
        CHECKING.store(false, Ordering::Release);
        match setup {
            Setup::MissingCli | Setup::Error(_, _) if answer == IDYES => unsafe {
                let _ = PostMessageW(
                    owner,
                    WM_COMMAND,
                    WPARAM(crate::tray::CMD_CHOOSE_CLI as usize),
                    LPARAM(0),
                );
            },
            Setup::MissingCli if answer == IDNO => {
                crate::system::open_file_path("https://github.com/yjid/kensaku#installation");
            }
            Setup::MissingIndex(_) | Setup::Index(_, documents::IndexState { files: 0, .. })
                if answer == IDYES && !documents::open_kensaku(cli.as_deref()) =>
            {
                crate::system::open_file_path("https://github.com/yjid/kensaku#installation");
            }
            _ => {}
        }
    });
    true
}
