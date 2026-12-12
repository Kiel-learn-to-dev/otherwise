# Danh sách công việc: Otherwise Browser

Chi tiết tiêu chí và kiểm tra: [plan.md](plan.md). Cổng chuẩn: `cargo fmt --all -- --check`, `cargo clippy --locked --workspace --all-targets -- -D warnings`, `cargo test --locked --workspace`, `cargo build --locked --workspace`.

## Giai đoạn 0: Điểm xuất phát
- [x] **T0** Baseline Git 8af9f96 · XS

## Giai đoạn 1: Offline (UI-01, NAV-01, WEB-01, TAB-01, PERF-01 một phần)
- [x] **T1** Cổng chuẩn xanh trên mã hiện có; tách lib/bin để 3 test `tabs` chạy · S · dep: T0
- [ ] **T2** (đã triển khai, còn nghiệm thu) Cửa sổ Slint + thanh công cụ (spike rủi ro Slint) · M · dep: T1
- [ ] **T3** (đã triển khai, còn nghiệm thu) Hiển thị `river.html` qua `engine`, cuộn, lưu vị trí · M · dep: T2
- [ ] **T4** (đã triển khai, còn nghiệm thu) Ô địa chỉ chỉ điều hướng khi Enter + phím tắt · M · dep: T3
- [x] **T5** Hàng tab chỉ hiện khi ≥ 2 tab, giữ trạng thái từng tab · M · dep: T3 (song song T4)
- [x] **T6** Đo cơ sở RAM cửa sổ trống, DPI, tên truy cập · S · dep: T4, T5
- [ ] ★ **Checkpoint 1** — đã được yêu cầu tiếp tục, vẫn theo dõi [báo cáo và các mục chưa thử](../benchmarks/report-blank.md), đặc biệt UI-01 và IME

## Giai đoạn 2: Cách ly (SEC-01)
- [x] **T7** Hợp đồng IPC: định danh, thế hệ, quyền, giới hạn kích thước · S–M · dep: Checkpoint 1
- [x] **T8a** Bắt tay, parse riêng, timeout, kill và dọn 100 renderer. Kiểm tra bằng cargo test --locked -p otherwise --test renderer · M · dep: T7
- [x] **T8b** Nối Slint, định danh ổn định, bỏ phản hồi cũ và thử lại từng tab. Kiểm tra unit, tích hợp và UI · M · dep: T8a
- [x] **T9a** AppContainer không capability, giới hạn handle và tiến trình con. Kiểm tra token trước khi chạy. Tệp crates/winsandbox, renderer.rs · M · dep: T8
- [x] **T9b** Kiểm thử âm tệp, mạng, tiến trình và dự phòng cục bộ. Ghi bằng chứng tại docs/decisions · M · dep: T9a
- [ ] ★ **Checkpoint 2** — [bằng chứng cách ly](../docs/decisions/001-appcontainer.md), tiếp tục thử cục bộ theo yêu cầu

## Giai đoạn 3: Mạng (NAV-01, WEB-01, SEC-01 một phần)
- [x] **T10** Broker HTTP cục bộ + bản ghi quyết định thư viện · M · dep: Checkpoint 2
- [x] **T11** TLS và kiểm thử chứng chỉ sai · M · dep: T10
- [ ] **T12a** Chuyển liên kết HTML qua IPC có giới hạn, kiểm tra dữ liệu sai · M · dep: T11
- [ ] **T12b** Tải qua broker khi sandbox đã sẵn sàng, lưu lịch sử và khôi phục cuộn. Kiểm thử tích hợp local · M · dep: T12a
- [ ] **T12c** Hiển thị liên kết, địa chỉ cuối và thử lại trên Slint. Kiểm tra UI và build Release · S · dep: T12b
- [ ] ★ **Checkpoint 3** — người dùng xem lại, lập task cho mốc kế

## Mốc chưa chia task
- [ ] M-A DOM/CSS/layout/paint · M-B Boa · M-C Chặn quảng cáo · M-D Cookie/Fetch/WebAuthn · M-E Media · M-F Chính sách tài nguyên · M-G Đóng gói
