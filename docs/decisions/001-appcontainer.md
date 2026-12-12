# 001 — Cách ly renderer trên Windows

Dùng windows-sys 0.61.2 (MIT hoặc Apache-2.0, Rust 1.71) đã có trong cây phụ thuộc. Tất cả FFI nằm tại winsandbox. Mỗi tài liệu có một profile AppContainer mới, không cấp capability. Giới hạn hai đầu pipe kế thừa, cấm tạo tiến trình con, gắn job kill-on-close qua danh sách thuộc tính ngay khi tạo. Kiểm tra TokenIsAppContainer trước khi tiếp tục luồng chính. DETACHED_PROCESS hoạt động trên máy thử Windows 11 build 26300. CREATE_NO_WINDOW từng làm chương trình thử dừng với 0xc0000142.

Tham khảo [AppContainer](https://learn.microsoft.com/en-us/windows/win32/secauthz/appcontainer-for-legacy-applications-) và [thuộc tính tạo tiến trình](https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-updateprocthreadattribute).

Nếu khởi tạo thất bại, chỉ bài thử nhúng trong binary được đọc cục bộ kèm lý do trên UI. Lỗi sau khi chạy chỉ ảnh hưởng tab sở hữu và cần thao tác thử lại. Không cho phép tải nội dung ngoài vào tiến trình chính.

## Bằng chứng T7–T9

- cargo test --locked -p ipc kiểm tra chủ sở hữu, thế hệ, loại thông điệp được phép, độ dài, phiên bản, hàng đợi và dữ liệu biến đổi. Một yêu cầu trên mỗi kết nối. HTML tối đa 64 KiB, phản hồi 256 KiB.
- cargo test --locked -p otherwise --test renderer thử hai tài liệu, kill, đọc lại, phản hồi cũ, lỗi launcher và 100 vòng tạo/đóng. Bản Debug và Release qua. Không thấy profile Otherwise.Reader còn lại sau khi chạy.
- cargo test --locked -p winsandbox --test isolation chạy probe trong chính chương trình test bằng launcher của renderer. Probe được đánh dấu ignored để chỉ chạy khi tiến trình cha gọi đích danh trong sandbox. Tệp thử và tạo tiến trình con báo mã 5. TCP loopback hết thời gian chờ sau hai giây. Listener không nhận kết nối từ sandbox, nhận kết nối đối chứng trước và sau. Đối chứng ngoài sandbox cũng đọc được tệp và tạo được tiến trình. Không suy ra mã từ chối TCP cụ thể từ timeout.
- Kiểm tra lại tính năng và phiên bản bằng cargo tree --locked --workspace -e features.

## Giới hạn

Chưa chứng minh cách ly frame khác site, TLS, mọi giao thức mạng hoặc mọi tệp. Chưa đánh giá hiệu năng tạo profile. Profile có thể còn lại sau sự cố đột ngột của bộ điều phối. Phải giữ giới hạn handle với mọi launcher thêm sau này. Kiểm thử GUI và IME của giai đoạn trước vẫn cần nghiệm thu.
