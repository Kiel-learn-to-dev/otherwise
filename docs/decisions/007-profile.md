# 007 · Hồ sơ thử trên Windows

D6a dùng windows-sys 0.61.2 (Rust 1.71), tempfile 3.27.0 (1.63) và zeroize 1.9.2 (1.85), đều MIT hoặc Apache-2.0. Không thêm gói bắc cầu mới. [CryptProtectData](https://learn.microsoft.com/en-us/windows/win32/api/dpapi/nf-dpapi-cryptprotectdata) và [CryptUnprotectData](https://learn.microsoft.com/en-us/windows/win32/api/dpapi/nf-dpapi-cryptunprotectdata) theo tài khoản Windows, tắt UI. Không dùng cờ cấp quyền giải mã cho toàn máy. DACL được bảo vệ cho SYSTEM và chủ sở hữu. Kiểm tra DACL trước khi tái sử dụng thư mục hoặc tệp và từ chối reparse point ở các mục đó.

Tệp khóa chỉ cho phép một writer. Tệp tạm cùng thư mục chỉ chứa ciphertext. Gọi sync_all rồi persist qua MoveFileExW. Đã thử trên dữ liệu giả trong thư mục thử, chưa thử mất điện. DPAPI không cách ly tiến trình khác cùng tài khoản. Zeroize áp dụng cho bộ đệm trung gian được quản lý, chưa bảo đảm xóa mọi bản sao trong bộ nhớ.

D6b dùng serde_json 1.0.157 (MIT hoặc Apache-2.0, Rust 1.71) để tạo snapshot phiên bản 1 trước mã hóa. Chỉ có localStorage và cookie chưa hết hạn với thời điểm hết hạn tuyệt đối. Khôi phục vào kho tạm và kiểm tra phiên bản trước khi cài vào host. Không nhập cookie phiên hoặc sessionStorage.

D6c nối vòng đời `HostProfile` vào `otherwise::main` dưới `%LOCALAPPDATA%\Otherwise`, dừng monitor và đóng toàn bộ tab trước khi gọi `HostProfile::finish` để lưu snapshot DPAPI. Khi tiến trình thứ hai mở cùng thư mục hồ sơ đang bị khóa, `Profile::open` trả lỗi ngay; hai tiến trình dùng hai thư mục hồ sơ riêng giữ cookie tách biệt, và tiến trình renderer trong AppContainer bị `PermissionDenied` khi đọc `state.bin`.
