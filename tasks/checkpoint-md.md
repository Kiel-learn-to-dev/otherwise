# Checkpoint M-D — 13/12/2026

Otherwise 0.1.0, Windows 11 build 26300 x64 (`10.0.26300.0`), Rust 1.100.1 (`20ddd0171`), commit nền `ed4064e`. Cổng SPEC §5.3 Debug và Release (`x86_64-pc-windows-msvc`) đều đạt. Địa chỉ trình duyệt vẫn giới hạn ở `127.0.0.1` cục bộ trước khi người dùng duyệt mở mạng công khai.

| Mã | Trạng thái toàn yêu cầu | Bằng chứng và phần còn thiếu |
|---|---|---|
| UI-01 | Chưa đạt | [Offline](../benchmarks/report-blank.md). Còn thanh tiêu đề riêng, IME và kiểm tra công cụ trợ năng. |
| NAV-01 | Chưa đạt | `tests/local.rs`, `tests/http.rs` và Slint. Chưa có tìm kiếm, F11 và URL ngoài. |
| WEB-01 | Chưa đạt | DOM, CSS, layout, JS, Shadow DOM, WebCrypto (`tests/crypto.rs`) và Fetch trên máy thử. Chưa thử VnExpress và Tuổi Trẻ, ảnh, chọn và sao chép. |
| ADS-01 | Chưa đạt | `otherwise-net` `tests/filters.rs`, `tests/http.rs` trên bộ lọc cục bộ. Chưa thử với player/đăng nhập trên site thật. |
| AUTH-01 | Chưa thử | Đã hoàn thành hạ tầng cookie, storage, Fetch/CORS, CSP, hồ sơ DPAPI (`007-profile.md`) và WebCrypto (`008-crypto.md`). Đăng nhập Google thật và đăng xuất trên trang công khai **chưa thử** (chờ xác nhận mở mạng và người dùng tự xác thực). |
| PASS-01 | Chưa thử | Đã hoàn thành kiểm tra origin/RP ID/challenge/timeout tại host (`tests/webauthn.rs`) và FFI `winwebauthn` gắn cửa sổ chủ + hủy (`009-webauthn.md`). Xác thực sinh trắc học/security key thật trên thiết bị **chưa thử**. |
| Đăng xuất (M-D) | Chưa đạt (cục bộ) / Chưa thử (Google) | Đã kiểm chứng xóa cookie phiên/sessionStorage khi đóng và không nhập lại sau khi mở hồ sơ DPAPI (`tests/profile.rs`, `profile::restore_after_logout`). Chưa thử luồng đăng xuất tài khoản Google thật. |
| MUS-01 | Chưa thử | Chưa có MSE và audio clock (M-E). |
| VID-01 | Chưa thử | Chưa có giải mã/trình chiếu video (M-E). |
| TAB-01 | Chưa đạt | Lịch sử, vị trí cuộn và storage theo tab đã thử. Chưa có chính sách thu hồi khi thiếu RAM và bảo vệ form/media (M-F). |
| SEC-01 | Chưa đạt (cục bộ đạt) | Đã qua kiểm thử âm cục bộ cho AppContainer (`001-appcontainer.md`), TLS (`002-http.md`), IPC/origin/cookie/CORS/CSP/storage, từ chối renderer đọc `state.bin` DPAPI (`tests/profile.rs`) và từ chối `rpId` giả mạo (`tests/webauthn.rs`). Chưa thử cô lập trên site Internet thật. |
| PERF-01 | Chưa đạt | Kết quả T6 chỉ áp dụng bản offline `ece8cd6`. Cần đo lại toàn bộ ma trận mục 7 trên bản Release mới. |

SHA256 của bản Release tại D9 (`.\target\x86_64-pc-windows-msvc\release\otherwise.exe`) — `47EE508F2755BA8AE22A44D968462FA27FF67E769C3EEE191BF23AF0F68CF19C`
