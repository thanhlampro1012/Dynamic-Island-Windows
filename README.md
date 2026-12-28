<div align="center">

<img src="icons/icon.png" alt="DynamicRust Logo" width="88" height="88" />

# DynamicRust (Rustamic)

**Trung tâm Thông báo Kính lỏng (Liquid Glass) + Tìm tài liệu Kensaku + Ghi chú nhanh — 100% Native Rust cho Windows 10/11**

<p>
  <a href="LICENSE">
    <img src="https://img.shields.io/badge/License-GPL--3.0-ef4444?style=for-the-badge&logo=gnu&logoColor=white" alt="License GPL-3.0" />
  </a>
  <img src="https://img.shields.io/badge/Platform-Windows%2010%20%2F%2011-0078d4?style=for-the-badge&logo=windows&logoColor=white" alt="Windows 10/11" />
  <img src="https://img.shields.io/badge/Renderer-Direct2D%20%2B%20DWM%20Liquid%20Glass-22272e?style=for-the-badge" alt="Direct2D Liquid Glass" />
</p>

</div>

---

## Tính năng hiện tại

- **Trung tâm Thông báo Kính lỏng sát góc dưới-phải (`BottomRight`)**:
  - Thu nhận tức thời thông báo từ các AI agent (**Antigravity**, **Claude Code**, **Codex** qua `WM_COPYDATA` IPC) và **25+ ứng dụng Windows/Web** (Zalo, Messenger, Gmail, Telegram, Discord, Slack, Teams, YouTube, GitHub, Windows Security…) qua WinRT `UserNotificationListener`.
  - **Popup 380 × 46 DIP** ở tỉ lệ mặc định. Tên người gửi đứng trước tên app. Rê chuột để tạm dừng đếm ngược. Khi cần thêm chỗ, popup mở lên trên tới 63,5 DIP cho 2 dòng hoặc 81 DIP cho 3 dòng. Khung trả lời cao 86 DIP.
  - **Khay thông báo trên Taskbar** có tối đa 3 nút tròn 30 DIP, cách nhau 6 DIP ở tỉ lệ mặc định. Icon lấy từ Windows (như Start Menu), chữ viết tắt chỉ dùng khi app không có icon. Badge cao 13 DIP. Khi rê chuột, icon phóng 8% trong 150 ms, trừ khi bật `reduceMotion`. Khay tự gom `+N` khi có nhiều app và ẩn hiện theo Taskbar. Rê hoặc bấm để mở danh sách, cuộn xem tin và kiểm tra số tin trên nút *Đọc hết*. Danh sách của `+N` chia theo từng app, app nhắn tin đứng trước, mỗi app có *Đọc hết* riêng.
  - **Trả lời nhanh (`↩`)** mở app, rồi tự gõ khi tiêu đề cửa sổ có đúng tên người nhận. `Enter` hoặc nút `Điền` chỉ điền nội dung, `Ctrl+Enter` điền và gửi luôn. Nếu không chắc đúng người (vd Zalo chỉ hiện tên app), câu trả lời được chép vào Clipboard để bạn chọn đúng người rồi `Ctrl+V`. Popup báo rõ khi chưa gõ xong, và mở lại Reply trên cùng tin sẽ thấy bản nháp. Nếu bị ngắt giữa chừng, kiểm tra ô chat trước khi dán vì Windows có thể đã nhận một phần chữ.
  - **Tự động tắt banner trùng của Windows** (`notifyHideWindowsBanners`), sao lưu giá trị gốc vào `bannerBackup` trong `config.json` và khôi phục lại khi thoát app, tắt máy hoặc tắt tùy chọn.
- **Tìm tài liệu nhanh qua Kensaku (`TopCenter`)**: kích hoạt qua PieWheel hoặc menu khay; hiển thị trích đoạn có tô sáng từ khóa, xem nhanh bằng `Space`, kéo-thả file trực tiếp sang Zalo/Chrome/Explorer, mở thư mục (`Ctrl+Enter`) hoặc chép đường dẫn (`Ctrl+C`).
- **Ghi chú nhanh (`Quick Note`)**: lưu 1 dòng kèm dấu thời gian vào `%USERPROFILE%\Documents\DynamicIsland_Notes.md` (hoặc `notesPath` tùy chỉnh); giữ nguyên nội dung đang nhập và báo lỗi rõ nếu không ghi được file.
- **Cài đặt** (menu khay): đổi giao diện, màu nhấn, cỡ chữ, thời gian hiện popup và các tùy chọn khác, xem trước ngay trên popup mẫu. Dùng được bằng chuột hoặc phím mũi tên.
- **Lịch sử thông báo** (menu khay): xem lại tối đa 50 tin gần nhất của phiên đang chạy. `Enter` mở app gửi tin.
- **Không làm phiền** (`doNotDisturb`): tin vẫn vào khay và lịch sử nhưng không hiện popup. Khi có cửa sổ toàn màn hình, app cũng giữ im lặng như vậy.
- **Khi chạy nền**, app hẹn giải phóng renderer sau 20 giây ẩn liên tục hoặc 120 giây nếu còn tin chưa đọc. RAM có thể tăng lại khi mở taskbar. Mức thực tế phụ thuộc GPU, nội dung và hoạt động của Windows.

---

## Màu nền và chữ

Popup và danh sách thông báo phủ nhẹ màu của app lên nền và viền. Sắc màu rõ nhất gần logo rồi nhạt dần về bên phải. App chưa có màu riêng được gán màu ổn định theo tên. Với Segoe UI Variable Text mặc định, tên người gửi và nội dung cùng cỡ 13,5 DIP với độ đậm lần lượt là 600 và 400. Giờ gửi và tên app dùng 11 DIP. Tăng `fontScale` để phóng chữ, popup sẽ cao thêm tương ứng. Danh sách chừa thêm chiều cao theo từng dòng và cho phép cuộn xem các tin còn lại.

`theme` nhận `auto` (theo Windows), `dark` hoặc `light`. Màu của app chỉ dùng cho logo, nền và viền, còn đỏ và vàng dành cho lỗi và việc cần duyệt. Muốn thấy kính trong suốt, bật *Settings → Personalization → Colors → Transparency effects* trong Windows. Khi mục này tắt, app tô nền đặc.

Mọi màu và cỡ chữ nằm trong [`src/theme.rs`](src/theme.rs). Thay đổi `fontWeight` để điều chỉnh độ đậm của nội dung tin nhắn.

## Phối hợp cùng hệ sinh thái

| Việc | App đảm nhận | Cách phối hợp |
| :--- | :--- | :--- |
| Tìm tài liệu & Ghi chú nhanh | **DynamicRust + Kensaku** | PieWheel gửi `document_search` / `prewarm` / `quick_capture` qua `WM_COPYDATA` (`PWHE`). |
| Thông báo AI Agent & Windows Apps | **DynamicRust** | Hook `ai_notify.py` gửi trực tiếp qua `WM_COPYDATA`; app Windows đi qua WinRT Action Center. |
| Nhạc, Lyrics, Volume/Clipboard HUD, Tắt Mic | **MuBar** | Tách biệt hoàn toàn, không chồng lấn tính năng. |

Giao thức chi tiết: [`src/piewheel_link.rs`](src/piewheel_link.rs).

---

## Build & Kiểm thử từ source (Windows MSVC)

```powershell
cargo +stable-x86_64-pc-windows-gnu clippy --all-targets -- -D warnings
cargo +stable-x86_64-pc-windows-msvc test --locked
cargo +stable-x86_64-pc-windows-msvc build --release --locked
```

File thực thi portable sau khi build nằm tại `target/release/dynamic-rust.exe` (tên hiển thị cửa sổ/gói MSIX: `Rustamic`).

### Theo dõi độ ổn định

Script tùy chọn dưới đây đo tiến trình đang chạy mỗi phút trong 8 giờ. Script tự dừng khi tiến trình thoát, không đọc nội dung thông báo hoặc tên tài liệu.

```powershell
$app = Get-Process -Name dynamic-rust -ErrorAction Stop
$csv = Join-Path $PWD ("target\runtime-" + (Get-Date -Format yyyyMMdd-HHmmss) + ".csv")
powershell.exe -NoProfile -ExecutionPolicy RemoteSigned -File .\scripts\measure-runtime.ps1 -AppProcessId $app.Id -CsvPath $csv
```

So sánh `PrivateMiB`, `WorkingSetMiB` và `Handles` sau các khoảng ẩn liên tục ít nhất 2 phút. `CpuPercent` là trung bình trong khoảng giữa hai mẫu trên toàn bộ CPU. Mẫu đầu chỉ dùng làm mốc. Khi kiểm tra Sleep/Wake, đổi DPI hoặc khởi động lại Explorer, kiểm tra thêm vị trí icon, tốc độ làm mới, bản nháp Reply và thao tác rê khỏi popup.

---

## Ghi công & Giấy phép

- Dự án tùy biến từ mã nguồn gốc **[AndrewQng/DynamicRust](https://github.com/AndrewQng/DynamicRust)** (Rustamic, giấy phép **GPL-3.0-only**).
- Toàn bộ thay đổi tuân thủ **GPL-3.0-only** trong [LICENSE](LICENSE).
