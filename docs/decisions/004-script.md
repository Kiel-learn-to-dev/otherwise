# 004 — JavaScript trong renderer

Boa 0.22.0 (MIT hoặc Unlicense, Rust 1.91) không bật tính năng mặc định. Mỗi tài liệu có Context riêng trên luồng sở hữu. Giới hạn script 64 KiB, 100.000 vòng lặp, 64 mức đệ quy, 4096 mục stack VM. Các giới hạn này chưa bao phủ CPU và heap toàn tiến trình. Không chạy script của trang trong bộ điều phối.

Cargo đã chọn ICU 2.3.0 thay 2.4.0 để thỏa mãn cây phụ thuộc mới. Kiểm tra bằng cargo tree --locked -p otherwise-script -e features. Các bài kiểm tra B1 chạy độc lập, chưa đo độ trễ trên website thật.

B2–B5 chạy script inline trong AppContainer, chỉ khi broker nhận HTML loopback không có CSP. Nếu có CSP qua header hay meta, tạm chặn toàn bộ script. Context không được dùng loader hệ thống tệp. Job Object giới hạn bộ nhớ riêng đã cam kết của renderer ở 256 MiB cho nguyên mẫu, khác với mục tiêu Private Working Set. Timer chạy theo đồng hồ đơn điệu trên luồng tài liệu. Giới hạn 1024 microtask mỗi lượt, 256 timer chờ và 4096 lần chạy timer. Không tự gọi GC định kỳ.

Các phép thử xác nhận listener, node gỡ khỏi cây, Promise, DOMContentLoaded, timer và dừng script lặp vô hạn. Phần tử đang giữ qua JS còn sống qua lần thu gom thử. Chưa hỗ trợ đầy đủ khâu phân tích HTML xen kẽ script, CSP chi tiết hoặc API trang thật.

## Tập kiểm thử ngày 13/12/2026

Chạy ./tests/compat.ps1. Script tải đúng revision và chuyển nội dung vào trang thử loopback. Renderer thực thi trong AppContainer. Không lưu bản sao nguồn hoặc khóa trong repo. Dùng harness tối thiểu kiểm tra số callback, so sánh giá trị và xác nhận $DONE, chưa chạy mọi biến thể strict/module của runner chính thức.

- test262 e4a5a93b463b02653ce963c58c9fabbfaec528d3 đạt 4/4 tệp Promise.prototype.then A4.1_T1, A4.1_T2, A4.2_T1, A4.2_T2.
- WPT 17145bca20ef4c58e777310fc6eb21bc7c306617 đạt 6/6 trường hợp trong ba tệp EventTarget-add-remove-listener, AddEventListenerOptions-once, EventTarget-removeEventListener.
- Không bỏ qua trường hợp nào trong tập đã chọn. Chưa chạy phần còn lại của hai bộ.

B6 cho phép module nội tuyến nhập đường dẫn ./ bên dưới thư mục trang qua broker loopback. Giới hạn 16 yêu cầu, cùng origin, MIME JavaScript, không redirect và không đọc hệ thống tệp. Loader đóng sau giai đoạn khởi tạo. Chưa hỗ trợ src, import map hay tải động sau khởi tạo.

B7 xác nhận bằng test nội bộ cho root mở/đóng, phân phối slot, CSS theo cây, capture, retargeting, upgrade và phản ứng của autonomous custom elements. Chưa chạy WPT riêng cho shadow, module hoặc custom elements. Slot vẫn có box riêng, đường event của light DOM chưa đi qua slot, chưa có :host, ::slotted, customized built-ins, ElementInternals hay registry theo scope. Chưa đo trang thật. Bộ test tương thích hiện chỉ bao phủ các trường hợp Promise và EventTarget ghi trong tests/compat.ps1.
