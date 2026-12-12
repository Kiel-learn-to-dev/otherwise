# 006 · Phiên web trong thử nghiệm loopback

D1 gắn quyền truy cập với URL cuối đã được broker kiểm tra, tab, tài liệu, thế hệ và trạng thái hủy. Origin chuẩn hóa theo [HTML Standard](https://html.spec.whatwg.org/multipage/browsers.html#origins). Không nhận origin do script khai báo.

D2 dùng cookie 0.18.4 (MIT hoặc Apache-2.0, Rust 1.56, không bật feature bổ sung) để phân tích Set-Cookie. Cargo.lock chỉ thêm crate này. Kho ở host, trong RAM, tối đa 512 mục toàn phiên, 64 mục mỗi origin và 4096 byte mỗi dòng. Giới hạn tiêu đề gửi 8192 byte. Có kiểm thử redirect, path, Max-Age, Expires, SameSite, HttpOnly, Secure, tiền tố và cổng. Tham chiếu [Set-Cookie](https://developer.mozilla.org/en-US/docs/Web/HTTP/Reference/Headers/Set-Cookie).

Bản thử cô lập từng origin loopback kể cả cổng, từ chối Domain khác host và Partitioned. Chưa xử lý đầy đủ site đăng ký, iframe, điều hướng do bên thứ ba khởi tạo, cookie phân vùng hay lưu phiên qua khởi động. Chưa dùng cho tài khoản thật.

D3 lưu Web Storage ở host, gắn origin cuối, thêm mã tab cho sessionStorage. Mỗi vùng tối đa 1024 mục, 256 KiB UTF-8, tổng cộng tối đa 128 vùng. Hỗ trợ getItem, setItem, removeItem, clear, key và length. Không hỗ trợ thuộc tính có tên, sự kiện storage hay lưu localStorage qua khởi động. IPC đồng bộ tối đa 4096 thao tác mỗi tài liệu. Mỗi tài liệu đang hoạt động giữ một luồng đọc phía host để phục vụ timer.

D4a hỗ trợ GET và POST văn bản tối đa 64 KiB, Promise, đọc text hoặc JSON. Một luồng theo tài liệu xử lý tuần tự tối đa 4 yêu cầu đang chờ, 128 yêu cầu mỗi tài liệu. AbortSignal trước khi gửi hủy tác vụ, sau khi gửi loại kết quả tại JS nhưng chưa ngắt I/O. Không tự gửi lại POST. Cập nhật phạm vi GET của quyết định 002, vẫn chỉ cho phép loopback.

D4b theo [Fetch Standard](https://fetch.spec.whatwg.org/#cors-check). Trong phạm vi thử, chỉ cho phép Fetch chéo origin đến origin loopback đã mở, luôn preflight và yêu cầu phương thức rõ ràng. Không cho script đặt header tùy ý hay chuyển hướng qua origin khác. Bản thử chưa hỗ trợ toàn bộ CORS. Kiểm thử máy chủ cục bộ cho phép GET, chặn đọc phản hồi thiếu quyền, không gửi POST sau khi preflight thiếu quyền credentials.

D5 document.cookie dùng URL cuối do host xác nhận. Không trả về HttpOnly hay cho JS sửa mục HttpOnly. CSP chỉ hiểu connect-src với self, none và dấu sao. Áp giao của nhiều header, từ chối trước khi gửi. Directive chưa hỗ trợ và meta CSP tiếp tục tắt script. Tham chiếu [CSP Level 3](https://www.w3.org/TR/CSP3/). Chưa hỗ trợ nonce hoặc hash.
