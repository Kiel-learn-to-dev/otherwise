# 004 — JavaScript trong renderer

Boa 0.22.0 (MIT hoặc Unlicense, Rust 1.91) không bật tính năng mặc định. Mỗi tài liệu có Context riêng trên luồng sở hữu. Giới hạn script 64 KiB, 100.000 vòng lặp, 64 mức đệ quy, 4096 mục stack VM. Các giới hạn này chưa bao phủ CPU và heap toàn tiến trình. Không chạy script của trang trong bộ điều phối.

Cargo đã chọn ICU 2.3.0 thay 2.4.0 để thỏa mãn cây phụ thuộc mới. Kiểm tra bằng cargo tree --locked -p otherwise-script -e features. Các bài kiểm tra B1 chạy độc lập, chưa đo độ trễ trên website thật.

B2–B5 chạy script inline trong AppContainer, chỉ khi broker nhận HTML loopback không có CSP. Nếu có CSP qua header hay meta, tạm chặn toàn bộ script. Context không được dùng loader hệ thống tệp. Job Object giới hạn bộ nhớ riêng đã cam kết của renderer ở 256 MiB cho nguyên mẫu, khác với mục tiêu Private Working Set. Timer chạy theo đồng hồ đơn điệu trên luồng tài liệu. Giới hạn 1024 microtask mỗi lượt, 256 timer chờ và 4096 lần chạy timer. Không tự gọi GC định kỳ.

Các phép thử xác nhận listener, node gỡ khỏi cây, Promise, DOMContentLoaded, timer và dừng script lặp vô hạn. Phần tử đang giữ qua JS còn sống qua lần thu gom thử. Chưa hỗ trợ đầy đủ khâu phân tích HTML xen kẽ script, CSP chi tiết hoặc API trang thật.
