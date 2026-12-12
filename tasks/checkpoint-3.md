# Checkpoint 3 — 12/12/2026

Otherwise 0.1.0, Windows 11 build 26300 x64, Rust 1.100.1. Cổng SPEC §5.3 Debug và Release đã qua. Hai test helper được gọi riêng trong AppContainer bởi test cha. Bản thử Slint chạy redirect, đọc liên kết, Back về 121 px, tắt máy chủ, tải lại và kiểm tra nút thử lại. Địa chỉ chỉ cho phép HTTP(S) trên 127.0.0.1. Chưa mở Internet.

| Mã | Trạng thái toàn yêu cầu | Bằng chứng và phần còn thiếu |
|---|---|---|
| UI-01 | Chưa đạt | [Offline](../benchmarks/report-blank.md). Còn thanh tiêu đề riêng, IME và kiểm tra công cụ trợ năng. |
| NAV-01 | Chưa đạt | tests/local.rs, tests/http.rs và Slint. Chưa có tìm kiếm, F11 và URL ngoài. |
| WEB-01 | Chưa đạt | Đọc h1, p, liên kết cùng origin trên máy thử. Chưa thử VnExpress và Tuổi Trẻ, ảnh, chọn và sao chép. |
| ADS-01 | Chưa thử | Chưa nạp danh sách lọc. |
| AUTH-01 | Chưa thử | Chưa dùng tài khoản. |
| PASS-01 | Chưa thử | Chưa nối WebAuthn. |
| MUS-01 | Chưa thử | Chưa có media. |
| VID-01 | Chưa thử | Chưa có video. |
| TAB-01 | Chưa đạt | Lịch sử và vị trí cuộn đã thử. Chưa có các tình huống thiếu RAM và bảo vệ form, media. |
| SEC-01 | Chưa đạt | [AppContainer và IPC](../docs/decisions/001-appcontainer.md), [TLS](../docs/decisions/002-http.md). Chưa thử cô lập storage, frame và site thực. |
| PERF-01 | Chưa đạt | Kết quả T6 chỉ áp dụng bản offline ece8cd6. Cần đo lại toàn bộ ma trận. |
SHA256 của bản Release tại T12c — 86F81E6470A38E7F5F5BFFAE47CB4DE5140AEA1ECC526962097D0AC08B7DD3D2
