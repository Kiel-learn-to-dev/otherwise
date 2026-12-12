# 004 — JavaScript trong renderer

Boa 0.22.0 (MIT hoặc Unlicense, Rust 1.91) không bật tính năng mặc định. Mỗi tài liệu có Context riêng trên luồng sở hữu. Giới hạn script 64 KiB, 100.000 vòng lặp, 64 mức đệ quy, 4096 mục stack VM. Các giới hạn này chưa bao phủ CPU và heap toàn tiến trình. Không chạy script của trang trong bộ điều phối.

Cargo đã chọn ICU 2.3.0 thay 2.4.0 để thỏa mãn cây phụ thuộc mới. Kiểm tra bằng cargo tree --locked -p otherwise-script -e features. Các bài kiểm tra B1 chạy độc lập, chưa đo độ trễ trên website thật.
