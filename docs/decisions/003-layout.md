# 003 — CSS và bố cục trong renderer

cssparser 0.38.0 (MPL-2.0, Rust 1.85) tách token và khai báo. selectors 0.43.0 (MPL-2.0, không công bố MSRV, kiểm tra với Rust 1.100.1) phân tích selector và tính độ ưu tiên. precomputed-hash 0.1 (MIT) cung cấp trait cho tên CSS. Cần kiểm tra nghĩa vụ phân phối MPL trước đóng gói.

A3 hỗ trợ thẻ, lớp, ID, *, quan hệ con trực tiếp, danh sách selector và style nội tuyến. Có màu hex, nền, cỡ chữ, kích thước px, margin, padding và display. Chưa hỗ trợ pseudo-class, media query, tệp CSS ngoài, biến, đơn vị tương đối hoặc toàn bộ UA stylesheet. Giới hạn số phép so selector để tránh cây lớn nhân danh sách quy tắc lớn.
