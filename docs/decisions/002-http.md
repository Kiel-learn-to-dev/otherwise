# 002 — Broker HTTP cục bộ

T10 dùng ureq 3.6.0 (MIT hoặc Apache-2.0, MSRV 1.85) và url 2.5.9 (MIT hoặc Apache-2.0, MSRV 1.63). Cargo.lock thêm http, httparse, ureq, ureq-proto và utf8-zero. Kiểm tra bằng cargo tree --locked -p otherwise-net -e features. Dùng lại agent và chạy I/O ngoài luồng giao diện.

Chỉ cho phép GET tới 127.0.0.1. Không dùng proxy hệ thống, cookie, tải dự đoán, giải nén hoặc tự theo redirect. Kiểm tra từng đích trước khi gọi, giới hạn năm redirect, năm giây mỗi lượt và 64 KiB nội dung UTF-8. Không có API gửi POST. Chưa áp dụng cho Internet. T11 dùng rustls với xác minh tên, thời hạn và chuỗi tin cậy. Chứng chỉ thử chỉ tồn tại trong bộ nhớ.

## TLS T11

rustls 0.23.49 (Apache-2.0, ISC hoặc MIT, Rust 1.71) xác minh TLS với WebPKI. Chỉ test dùng rcgen 0.14.12 (MIT hoặc Apache-2.0, Rust 1.88) để tạo khóa và chứng chỉ tạm. Bốn test chạy máy chủ TLS thực trong bộ nhớ với tên đúng, tên sai, hết hạn và không tin cậy. Không cho phép hạ cấp HTTPS sang HTTP. Không log URL hay dữ liệu trang, kiểm thử chuỗi Debug không để lộ truy vấn.

Backend ring của rustls được đánh dấu deprecated vì thiếu trao đổi khóa hậu lượng tử. Giới hạn thử nghiệm loopback, phải xét lại provider trước khi mở mạng ngoài. Cây phụ thuộc khóa trong Cargo.lock, xem bằng cargo tree --locked -p otherwise-net -e features.
