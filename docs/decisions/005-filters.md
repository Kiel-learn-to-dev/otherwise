# 005 · Bộ lọc nội dung cục bộ

Bản thử dùng adblock 0.13.7 (MPL-2.0, manifest không khai báo MSRV), bật embedded-domain-resolver và full-regex-handling, tắt single-thread để dùng chung giữa các luồng broker. sha2 0.10.9 (MIT hoặc Apache-2.0) kiểm tra SHA-256 trước khi phân tích. Cargo.lock khóa phụ thuộc, kiểm tra trên Rust 1.100.1 Windows MSVC x64.

Lưu nguyên byte hai tệp dưới filters-local/ ở gốc workspace. Không thêm dữ liệu vào git hay gói phân phối. Mỗi tệp tối đa 4 MiB. Mã băm chuẩn nằm ở PINNED trong crates/net/src/filters.rs. Bản tải hiện hành khác mã băm phải được xem xét trước khi đổi pin.

| Tệp | Nguồn và phiên bản | Giấy phép upstream |
|---|---|---|
| easylist.txt | [EasyList](https://easylist.to/easylist/easylist.txt) 202612121712, commit 8b085ce3bd56ab1f47152da654e72d8ff9753aa5 | [GPL v3+ hoặc CC BY-SA 3.0+](https://easylist.to/pages/licence.html) |
| abpvn.txt | [ABPVN](https://raw.githubusercontent.com/abpvn/abpvn/69d0b74c41e913a348815f53f7b6c59343bce895/filter/abpvn.txt) 20261212164053235 | [GPL v3](https://github.com/abpvn/abpvn/blob/69d0b74c41e913a348815f53f7b6c59343bce895/LICENSE) |

Cần rà soát thông báo bản quyền, giấy phép, nguồn tương ứng và phương án phân phối trước phát hành. Không thực thi scriptlet, thay tài nguyên hoặc dùng URL viết lại từ bộ lọc.

## Đo riêng ngày 13/12/2026

Chạy ./benchmarks/filters.ps1, ba tiến trình mới Release x64. Đọc PrivateMemorySize64 trước và sau nạp khi engine còn sống. PeakWorkingSet64 là đỉnh toàn tiến trình đo, không phải phần chênh lệch. Không suy ra RAM trình duyệt từ phép đo này.

| Lượt | Nạp (ms) | Private bytes tăng | Peak working set (byte) |
|---|---:|---:|---:|
| 1 | 61 | 5005312 | 23126016 |
| 2 | 45 | 4399104 | 22396928 |
| 3 | 44 | 4395008 | 22376448 |

C2 nạp một lần trong luồng IPC khi mở trang HTTP đầu tiên. Nếu thiếu bộ đã kiểm tra, bản thử loopback ghi cảnh báo và chỉ chặn hai mẫu script /ads.js và /tracker.js. Broker kiểm tra URL tài liệu từng hop, dùng URL cuối của tài liệu làm nguồn cho module. Chưa mở Internet.

C3a gửi selector class và ID đơn giản qua IPC tối đa 256 KiB mỗi tài liệu. Selector phức tạp, thủ tục và phần vượt giới hạn chưa áp dụng. Tính lại trên cây tài liệu khi layout, không sửa DOM hay xuyên shadow root. Chi phí sao chép theo tab chưa nằm trong phép đo C1.

C3b dùng hostname chuẩn hóa không gồm cổng, không chia sẻ với tên miền con. Ngoại lệ chỉ tồn tại trong phiên. Tab đang xem tải lại khi đổi ngoại lệ. Kiểm thử tách riêng vì EasyList có ngoại lệ generichide cho 127.0.0.1.

- cargo test --locked -p otherwise-net --test filters snapshot -- --ignored kiểm tra snapshot thật và khác biệt giữa loopback và example.com.
- cargo test --locked -p otherwise --test local filter_reload -- --ignored --exact dùng broker có quy tắc cục bộ, kiểm tra lệnh vẽ qua ba lần tải trong AppContainer.
- reversible_exceptions kiểm tra hai hostname trong matcher, không kết nối ra ngoài. Chưa tự động nhấn menu hoặc kiểm tra trên hai site Internet thật.

C4 kiểm tra metadata hai tệp ở lần điều hướng tiếp theo trong luồng điều phối tài liệu. Nạp cặp tệp đã pin khi thay đổi, cùng lúc chỉ có một tác vụ nạp. Một chuỗi redirect và phần lọc hiển thị của nó giữ chung phiên bản. Lỗi giữ engine đang dùng. Chưa có cơ chế tải bản mới từ Internet hay cập nhật pin tự động. Tab đang mở nhận selector mới sau khi tải lại.
