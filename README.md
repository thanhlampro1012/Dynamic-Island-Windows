<div align="center">

<img src="icons/icon.png" alt="Dynamic Island Windows Logo" width="88" height="88" />

# Dynamic Island Windows

**Native Pure-Rust Dynamic Island cho Windows 10/11 — Giao diện GitHub Dark Dimmed**  
*Global Mic Mute · Clipboard Nhanh & Mini Preview · Live Activity · Quick Toggles · Quick Capture · Live Synced Lyrics · VI / EN*

<p>
  <a href="https://github.com/thanhlampro1012/Dynamic-Island-Windows/actions/workflows/ci.yml">
    <img src="https://github.com/thanhlampro1012/Dynamic-Island-Windows/actions/workflows/ci.yml/badge.svg?branch=main" alt="CI Status" height="28" />
  </a>
  <a href="LICENSE">
    <img src="https://img.shields.io/badge/License-GPL--3.0-ef4444?style=for-the-badge&logo=gnu&logoColor=white" alt="License GPL-3.0" />
  </a>
  <img src="https://img.shields.io/badge/Platform-Windows%2010%20%2F%2011-0078d4?style=for-the-badge&logo=windows&logoColor=white" alt="Windows 10/11" />
  <img src="https://img.shields.io/badge/Theme-GitHub%20Dark%20Dimmed-22272e?style=for-the-badge&logo=github&logoColor=cdd9e5" alt="GitHub Dark Dimmed" />
</p>

</div>

---

## Tính năng nổi bật

- **Giao diện GitHub Dark Dimmed mặc định**: Tông `#22272e` / `#2d333b`, viền `#444c56`, chữ `#cdd9e5`, điểm nhấn `#539bf5` (vẫn có thể đổi sang các preset `Liquid`, `Crystal`, `Frosted`, `Smoked` trong Cài đặt).
- **1-chạm Tắt/Bật Mic toàn máy (Global Mic Mute)**: Click thẳng vào chấm cam/đỏ trên Island (hoặc chip *Tắt/bật mic* trên vòng phụ PieWheel) để mute/unmute mic tức thì khi họp Meet, Zoom, Discord.
- **Clipboard nhanh & Ghim sẵn**: Tự động lưu 8 mục vừa copy + danh sách ghim cố định (không cần rời cửa sổ hay mở `Win+V`).
- **Trợ lý Clipboard (Mini Preview)** hiển thị mã màu HEX và kết quả phép tính ngay trên máy. **Dịch online (EN → VI)** mặc định tắt, kể cả khi nâng cấp. Khi bật cả hai tùy chọn, Island có thể tự gửi cụm từ vừa sao chép đến Google Translate. Giữ tùy chọn dịch tắt nếu bạn thường sao chép nội dung riêng tư.
- **Live Activity nền**: Theo dõi tiến trình tải file trong thư mục `Downloads` (`.crdownload` / `.part` / `.tmp`) và đồng hồ đếm ngược tức thì ngay trên viên thuốc.
- **Quick Toggles 1 chạm**: Hàng nút nhanh cho **Mic**, **Không làm phiền (DND)**, **Chụp màn hình vùng chọn**, **Bluetooth Settings**, và **Ghost Mode** (ẩn khỏi OBS/chia sẻ màn hình).
- **Quick Capture & Hẹn giờ tức thì**: Mở từ menu khay (*Ghi chú nhanh & Hẹn giờ*), tab *Nhanh*, hoặc chip *Ghi chú nhanh* trên vòng phụ PieWheel để ghi nhanh 1 dòng vào `%USERPROFILE%\Documents\DynamicIsland_Notes.md` hoặc gõ `10m Họp nhóm` / `/t 90s` để đếm ngược ngay.
- **Lõi điều khiển nhạc, Live Lyrics (LRCLIB + SponsorBlock), Đổi thiết bị âm thanh, Focus Timer, File Drop Shelf, CPU/RAM Monitor**: Giữ nguyên kiến trúc 100% Native Rust (Direct2D / DirectWrite / Windows.UI.Composition / WinRT SMTC / CoreAudio WASAPI).

---

## Kết hợp với PieWheel

[PieWheel](https://github.com/thanhlampro1012/PieWheel-Windows) là radial menu cùng hệ sinh thái. Hai app chia việc để không trùng tính năng:

| Việc | App đảm nhận | Cách phối hợp |
| :--- | :--- | :--- |
| Thông báo kết quả (nộp bài, OCR, ghim ảnh…) | **Island** (HUD) | PieWheel gửi qua `WM_COPYDATA`; Island đang ẩn thì PieWheel tự hiện balloon ở khay. |
| Tìm tài liệu | **Island + Kensaku** | PieWheel gửi `document_search` kèm truy vấn tối đa 160 ký tự và bộ lọc tùy chọn. Island trả 0 khi ẩn hoặc nhường màn hình cho ứng dụng toàn màn hình. |
| Làm nóng chỉ mục | **Kensaku CLI** | PieWheel gửi `prewarm` khi mở vòng. Sau khi đóng bảng, Island giữ phiên MCP 20 giây ở chế độ `ultra-low` và 60 giây ở các chế độ khác. Mở lại trong khoảng này sẽ dùng lại phiên tìm kiếm. |
| Chụp vùng màn hình | **PieWheel SnapLens** (OCR, QR, ghim ảnh, bóc bảng) | Nút *Chụp vùng* trên Island mở SnapLens; không có PieWheel thì mở Snipping Tool như cũ. |
| Lịch sử clipboard & Mini Preview | **Island** | PieWheel báo Island tạm bỏ qua clipboard khi Text Tools copy/dán tạm → lịch sử không bị rác. |
| Ghi chú nhanh, Tắt mic | **Island** | Vòng phụ cánh 6h của PieWheel có chip gọi sang Island (thay cho phím tắt toàn máy cũ). |
| Theme, màu nhấn, font | **Island** (Studio) | PieWheel tự đọc `accentColor`, `fontFamily`, `fontScale`, `fontWeight`, `glassPreset` trong `%APPDATA%\DynamicRust\config.json`. |

Giao thức chi tiết: [`src/piewheel_link.rs`](src/piewheel_link.rs).

---

## Không chiếm phím tắt toàn máy

Island **không đăng ký phím tắt toàn cục nào**, nên `Ctrl+Shift+N` (tab ẩn danh), `Ctrl+Shift+I` (DevTools), `Ctrl+Shift+M` (Teams/Chrome)… vẫn hoạt động bình thường trong app khác.

| Việc | Cách mở |
| :--- | :--- |
| Tắt / Bật Microphone | Click chấm mic trên Island · nút *Mic* tab *Nhanh* · chip PieWheel |
| Ghi chú nhanh & Hẹn giờ | Menu khay · tab *Nhanh* · chip PieWheel (cánh 6h) |
| Ẩn / Hiện Island | Menu khay → *Ẩn / Hiện* |

---

## Build & Kiểm thử từ source (Windows)

```powershell
cargo test
cargo clippy --all-targets -- -D warnings
cargo build --release
```

File thực thi sau khi build nằm tại `target/release/dynamic-rust.exe`.

---

## Ghi công & Giấy phép

- Dự án được tùy biến chuyên biệt cho Windows từ mã nguồn gốc **[AndrewQng/DynamicRust](https://github.com/AndrewQng/DynamicRust)** (Rustamic, phát hành theo giấy phép **GPL-3.0-only**).
- Toàn bộ thay đổi được giữ nguyên theo điều khoản **GPL-3.0-only** trong [LICENSE](LICENSE).

### Tìm tài liệu trong Island

Khi chưa có lịch sử, bảng tìm kiếm hướng dẫn cách lập chỉ mục và các phím tắt. Bấm **F10 → Danh sách gọn** để ẩn trích đoạn và hiện tối đa ba dòng. Chọn **Hiện trích đoạn** để trở lại. **Space** vẫn mở Xem nhanh đầy đủ sau khi chọn bằng ↑↓.

Trong menu khay Island, chọn **Kiểm tra cập nhật cả ba ứng dụng** để so sánh bản cài Island, PieWheel và Kensaku với GitHub Releases. Thao tác này chỉ tra phiên bản, không tải bản cài hoặc gửi nội dung tìm kiếm. Dấu `?` nghĩa là chưa xác định được phiên bản.

Mở tab **Nhanh** rồi bấm ô **Tìm tài liệu…** ở hàng đầu, chọn **Tìm tài liệu** trong menu khay, hoặc dùng cánh **Island** trên PieWheel. Chọn thư mục và tạo chỉ mục trong Kensaku trước. Đặt `kensaku-cli.exe` cạnh Island, trong `PATH`, hoặc đặt `KENSAKU_CLI` thành đường dẫn tuyệt đối đến CLI. [Tải Kensaku](https://github.com/yjid/kensaku/releases)

Trong tab **Nhanh**, chọn **Tạo chỉ mục → Mở Kensaku**, chọn thư mục chứa tài liệu và đợi quét xong. Bấm **Kiểm tra** để xem số tệp đã lập chỉ mục và tối đa năm thư mục Kensaku đang theo dõi. Nếu còn 0 tệp, kiểm tra lại thư mục đã chọn và chờ quét xong. Khi có tệp, bấm **Quay lại → Tìm tài liệu…** rồi nhập tên tệp.

Nút **Kiểm tra** trong hướng dẫn (cũng có trong menu khay **Giới thiệu và kiểm tra tìm kiếm**) hiển thị phiên bản và đường dẫn Island đang chạy, trạng thái PieWheel, CLI và chỉ mục. Khi thiếu CLI, có thể chọn `kensaku-cli.exe` hoặc mở hướng dẫn cài. Rê vào ô tìm để làm nóng Kensaku, rồi bấm để mở.

Bảng giữ tối đa sáu kết quả. Cuộn hoặc nhấn ↑↓ để chọn, Enter để mở, Space để mở hoặc đóng Xem nhanh sau khi chọn kết quả, Ctrl+Enter để mở thư mục chứa, Ctrl+C để chép đường dẫn. Kéo một kết quả sang ứng dụng nhận tệp hoặc nhấn Esc để quay về cửa sổ trước. Khi ô tìm trống, Island hiện tối đa năm tệp đã mở.

Mở **Tạo chỉ mục** để xem trạng thái Kensaku ngay trong tab Nhanh. Island cũng tìm CLI trong thư mục cài Kensaku của Windows và nhận tên bản tải về theo kiến trúc máy.

Giữ chuột trên kết quả khoảng 350 ms để xem ảnh thu nhỏ, trích đoạn hoặc đường dẫn. Di chuột không mở tệp hay thay đổi lựa chọn bàn phím. Bấm **Ghim** để lưu vào tab File.

Nhấn **↑/↓** để chọn rồi nhấn **Space** để mở **Xem nhanh**. Island hiển thị trang đầu PDF hoặc ảnh, tô sáng từ khóa trong phần chữ và dùng đường dẫn khi chưa có trích đoạn. Nhấn **Space** lần nữa để đóng. Khi đang gõ truy vấn, Space vẫn nhập dấu cách. Nếu Kensaku trả về các bản trùng, nhấn **F10** trong Xem nhanh để chọn đường dẫn khác (tối đa 10 bản cùng đuôi tệp).

Island tạo ảnh thu nhỏ cục bộ ở luồng nền, cạnh dài tối đa 512 px. Tệp trên đường dẫn UNC, tệp có cờ offline và tệp lớn hơn 100 MiB được bỏ qua. Ảnh nguồn trên 64 triệu điểm ảnh cũng được bỏ qua.

Tên khớp chính xác được ưu tiên. Với các kết quả cùng mức khớp, Island dùng số lần mở và thứ tự gần đây. Số lần mở được lưu trong cấu hình cho tối đa 5 tệp gần đây. Xóa một tệp khỏi lịch sử cũng xóa số lần mở của tệp đó.

Khi hướng dẫn **Tạo chỉ mục** đang hiển thị, Island kiểm tra lại số tệp mỗi 8 giây. Kensaku phụ trách quét và theo dõi thay đổi trong thư mục đã chọn. Bật theo dõi thư mục trong Kensaku nếu muốn tự cập nhật tệp mới.

Nhấn **F10** để mở Xem nhanh, ghim hoặc bỏ ghim tệp trong tab **File**, đọc truy vấn, đường dẫn đầy đủ và các thao tác cho tệp đang chọn. Có thể bỏ từng tệp khỏi lịch sử hoặc xóa lịch sử sau khi xác nhận. Với văn bản chọn hoặc OCR dài hơn 160 ký tự, Island báo phần đã lấy và cho phép sửa truy vấn.

Cấu hình `documentTimeoutMs` đặt thời hạn mỗi lượt gọi MCP (mặc định 8000 ms). Có thể đặt `ISLAND_DOCUMENT_PERF_LOG` thành đường dẫn tệp để ghi thời gian từ lúc nhận yêu cầu đến lúc có foreground và từ lần sửa truy vấn đến kết quả đầu tiên.

### Đo tốc độ tìm tài liệu trên Windows

Đóng bản Island đang chạy, chọn một từ khóa chắc chắn có kết quả, rồi chạy benchmark bằng Python 3 với đường dẫn trên máy mình.

```powershell
python .\tools\benchmark_documents.py --island ".\target\release\dynamic-rust.exe" --cli ".\kensaku-cli.exe" --index "D:\Kensaku\data" --query "fp hw"
```

`--index` trỏ tới thư mục dữ liệu Kensaku chứa `metadata.db` và thư mục con `index`. Benchmark dùng cấu hình Island tạm và giữ nguyên cấu hình đang dùng. Báo cáo gồm lần mở với worker mới, median và P95 của 20 lượt mở nóng, rồi một lần mở sau khi worker hết hạn. Trong các cặp số, giá trị đầu là thời gian từ IPC đến khi vẽ ô nhập, giá trị sau là thời gian từ lúc nhận truy vấn tìm kiếm đến lô kết quả đầu. CPU tính theo một lõi logic, RAM là working set của riêng Island.

## Kiểm thử hồi quy tài liệu trên Windows

Dùng chỉ mục Kensaku riêng đã lập cho một PDF mẫu chứa cụm “cơ sở dữ liệu”. Chạy từ thư mục repo với Rust và các dependency đã có trong Cargo cache.

```powershell
powershell -NoProfile -File .\scripts\test-documents.ps1 -Cli C:\test\kensaku-cli.exe -Index C:\test\index-data -SamplePdf C:\test\docs\Bai_giang.pdf
```

Script đo 20 lượt đổi truy vấn và bộ lọc liên tiếp, thử tiếng Việt có và không dấu, dựng trang PDF đầu tiên, rồi kiểm tra hủy và thả qua OLE vào thư mục tạm. Test dùng trực tiếp Windows Shell, không di chuột và không gửi tệp ra ngoài. Thời gian worker không bao gồm debounce hay vẽ giao diện.

### Theo dõi tìm kiếm dài hạn trên Windows

Chạy bằng PowerShell với bộ dữ liệu thử nghiệm ở trên. Lệnh mặc định chạy hai giờ. Dùng `-Seconds 15` để thử nhanh.

```powershell
powershell -NoProfile -File .\scripts\soak-documents.ps1 -Cli C:\test\kensaku-cli.exe -Index C:\test\index-data -SamplePdf C:\test\docs\Bai_giang.pdf
```

Bài test gửi một đợt đổi bộ lọc sau mỗi 5 giây vào cùng worker tìm kiếm. Mỗi đợt phải trả đúng PDF mẫu. Thư mục `target\soak` chứa trạng thái, độ trễ và CSV lấy mẫu mỗi 30 giây cho worker, Kensaku CLI và các app đang chạy. So sánh CPU tích lũy, bộ nhớ riêng và handle theo từng PID. PASS xác nhận truy vấn và thời lượng, không tự kết luận về rò rỉ bộ nhớ. Bài test không điều khiển giao diện.
