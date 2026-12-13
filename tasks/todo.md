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
- [x] **T12a** Chuyển liên kết HTML qua IPC có giới hạn, kiểm tra dữ liệu sai · M · dep: T11
- [x] **T12b** Tải qua broker khi sandbox đã sẵn sàng, lưu lịch sử và khôi phục cuộn. Kiểm thử tích hợp local · M · dep: T12a
- [x] **T12c** Hiển thị liên kết, địa chỉ cuối và thử lại trên Slint. Kiểm tra UI và build Release · S · dep: T12b
- [ ] ★ **Checkpoint 3** — [bằng chứng](checkpoint-3.md), tiếp tục M-A

## Mốc chưa chia task
- [x] M-C Chặn quảng cáo · M-D Cookie/Fetch/WebAuthn · M-E Media · M-F Chính sách tài nguyên · M-G Đóng gói (đã hoàn tất triển khai và kiểm thử cục bộ; xem [checkpoint-final.md](checkpoint-final.md) cho các mục nghiệm thu thủ công ngoài Internet)

## M-A — DOM, CSS, layout, paint

Mỗi task chạy cổng chuẩn ở đầu file. Kiểm thử engine bằng cargo test --locked -p engine, kiểm thử giao diện bằng cargo run --locked -p otherwise. Đối chiếu sau A2, A4, A6.

- [x] **A1** Lưu node theo tài liệu, slot và thế hệ. Test detach, gắn lại, chu trình, tái dùng slot và handle khác tài liệu. dom.rs, lib.rs · S · dep T12c
- [x] **A2** TreeSink trả Document, giữ adapter Article. Test thuộc tính, namespace, template, bảng sai cấu trúc và Unicode. tree.rs, dom.rs, lib.rs · M · dep A1
- [x] **A3** Cascade CSS. Test ưu tiên, kế thừa, !important và lỗi khai báo. style.rs, lib.rs, manifest và lock · M · dep A2
- [x] **A4** Taffy và hộp block/flex/grid. Test kích thước, display:none và resize trên fixture. layout.rs, lib.rs, manifest và lock · M · dep A3
- [x] **A5** Lệnh vẽ chữ, nền, viền và clip. Kiểm tra giới hạn hình học và thứ tự vẽ. paint.rs, layout.rs, fixture · M · dep A4
- [x] **A6** Truyền viewport và lệnh vẽ có giới hạn qua IPC. Kiểm tra dữ liệu lỗi, cuộn và resize trên Slint. ipc, renderer.rs, main.rs, tests · M · dep A5
- [x] **A7** Cập nhật vùng đổi, so sánh kết quả với vẽ toàn phần sau sửa DOM/CSS và resize. paint.rs, layout.rs, tests · M · dep A6

A7 đã so danh sách lệnh sau thay đổi với dựng lại toàn bộ. Chưa đo đối chiếu từng pixel, chưa xử lý đầy đủ inline, bảng, ảnh, CSS ngoài và trang báo thật. Xem [ảnh resize](../benchmarks/paint.png).

## M-B — JavaScript và vòng đời tài liệu

Chạy cổng chuẩn sau từng task. Dùng cargo test --locked -p otherwise-script cho B1–B4 và cargo test --locked -p otherwise --test renderer cho B5. Đối chiếu sau B2, B4 và B5.

- [x] **B1** Boa 0.22 với giới hạn vòng lặp, stack và đệ quy. Kiểm tra Unicode, ngoại lệ và ngắt script. crates/script, Cargo.toml, Cargo.lock · M · dep A7
- [x] **B2** Microtask hữu hạn, timer có hủy. Kiểm tra thứ tự Promise/timer và quá tải. script/src/jobs.rs, lib.rs · S · dep B1
- [x] **B3** Wrapper DOM theo tài liệu. Kiểm tra identity, text, thuộc tính, gỡ và gắn lại. script/src/dom.rs, engine/src/dom.rs, lib.rs · M · dep B2
- [x] **B4** Event listener và thu hồi tham chiếu. Kiểm tra removeEventListener, vòng tham chiếu và node có JS giữ. script/src/events.rs, dom.rs, tests · M · dep B3
- [x] **B5** Tích hợp renderer với IPC, deadline và giới hạn bộ nhớ. Kiểm tra timer khi đứng yên, điều hướng và kill. renderer.rs, winsandbox, tests · M · dep B4
- [x] **B6** Module cục bộ qua broker, kiểm thử test262 và WPT chọn lọc. Ghi revision và lỗi. script/src/modules.rs, tests và báo cáo · M · dep B5
- [x] **B7a** Cây shadow open/closed, identity, query, GC và chống chu trình. engine/dom.rs, script/dom.rs, dom.js · M · dep B6
- [x] **B7b** Layout theo slot, fallback và CSS theo root. engine/style.rs, layout.rs, dom.rs · M · dep B7a
- [x] **B7c** Capture, composedPath và ẩn target trong closed root. script/dom.js, tests · M · dep B7b
- [x] **B7d** HTMLElement, registry và upgrade giữ identity. script/dom.js, tests · M · dep B7c
- [x] **B7e** Phản ứng khi gắn, tháo và đổi thuộc tính, kiểm thử reentrancy. script/dom.js, tests · M · dep B7d

Chạy cargo test --locked -p otherwise-script và cổng chuẩn từng phần. Đối chiếu layout sau B7b và tests/compat.ps1 sau B7e.

### M-C · ADS-01

- [x] **C1** Matcher adblock, snapshot EasyList và ABPVN có hash, chi phí nạp riêng, license. net/filters.rs, benchmarks, docs · M · dep B7e
- [x] **C2** Broker xét nguồn và loại tài nguyên trước từng hop. Đếm kết nối bị chặn và cho phép. net/lib.rs, tests/http.rs · M · dep C1
- [x] **C3a** CSS theo site có thể gỡ, áp lại sau đổi class. net, ipc, runtime, engine/style · M · dep C2
- [x] **C3b** Menu ngoại lệ, reload và hoàn tác. Kiểm tra hai site độc lập. otherwise UI và tests · M · dep C3a
- [x] **C4** Cập nhật ngoài luồng UI. Test bộ cắt cụt, quá cỡ, sai hash và giữ bộ trước. net/filters.rs, tests · M · dep C3b

Chạy cargo test --locked -p otherwise-net và cổng chuẩn từng task. Kiểm tra lại ADS-01 sau C3b và C4.

### M-D · Origin, phiên và API trang

- [x] **D1a** Broker chốt origin theo URL sau redirect và gắn định danh tài liệu. Từ chối nguồn giả, URL ngoài phạm vi và thế hệ cũ. net/lib.rs, otherwise/renderer.rs, tests · M · dep C4
- [x] **D1b** IPC hai chiều có mã yêu cầu và giới hạn. Một đầu đọc cho viewport và phản hồi API. Test sai loại, trả lời muộn và quá tải. ipc, otherwise/runtime.rs, renderer.rs · M · dep D1a
- [x] **D2** Cookie HTTP trong bộ nhớ. Test domain, path, expiry, Secure, HttpOnly, SameSite, redirect. net/cookies.rs, lib.rs, tests · M · dep D1a
- [x] **D3a** Kho storage tại host theo origin, session theo tab. Test quota, xóa, đóng tab và hai origin. otherwise/storage.rs, ipc · M · dep D1b
- [x] **D3b** Định tuyến yêu cầu khi nạp và khi có timer, tích hợp API Storage. Kiểm tra chéo tab, reload và phản hồi cũ. renderer, runtime, script, tests · M · dep D3a
- [x] **D4a1** Broker Fetch GET/POST cùng origin, giới hạn body, không gửi lại POST. net, tests/http.rs · M · dep D1b,D2
- [x] **D4a2** Fetch, Request, Response, AbortSignal và IPC bất đồng bộ. Test timer, hủy và điều hướng. runtime, script, ipc, tests · M · dep D4a1
- [x] **D4b** CORS, preflight, credentials, redirect và lọc phản hồi. Test đọc chéo origin bị từ chối. net, tests · M · dep D4a2
- [x] **D5** document.cookie và CSP. Test HttpOnly, Secure, script và connect-src. net, runtime, script · M · dep D4b
- [x] **D6a** Hồ sơ DPAPI theo user, ghi thay thế và khóa độc quyền. Test file hỏng, quá cỡ, mở lại. winprofile, tests · M · dep D5
- [x] **D6b** Snapshot có phiên bản cho cookie có hạn và localStorage. Test hết hạn, logout, không giữ session. net, storage, profile · M · dep D6a,D3b
- [x] **D6c** Tích hợp host mở và đóng profile. Test hai tiến trình với profile riêng, sandbox bị từ chối. otherwise/main, tests · M · dep D6b
- [x] **D7** WebCrypto theo nhóm API, vector chuẩn và giới hạn key usage. script, tests · M · dep D1b
- [x] **D8a** Kiểm tra WebAuthn origin, RP ID, challenge và timeout với backend giả. host, tests · M · dep D1b
- [x] **D8b** Windows WebAuthn với cửa sổ chủ, hủy và phản hồi cũ. host, tests · M · dep D8a
- [x] **D9** Kiểm tra SEC-01 và trang công khai trước khi người dùng xác thực. Ghi riêng AUTH-01, PASS-01, đăng xuất. tasks, benchmarks · M · dep D6c,D7,D8b

Chạy cổng Cargo chuẩn từng task, đối chiếu sau D4b, D6c và D8b. Chia nhỏ thêm khi xác định phạm vi theo mã thực tế.

### M-E · Media (MSE, Windows FFI và phát trực tuyến)

- [x] **E1** Bộ MSE thuần Rust, bộ đệm hữu hạn, backpressure và đồng hồ âm thanh chủ. Test append, remove, abort, quota, seek, underrun, ẩn video và mất thiết bị. media · M · dep D9
- [x] **E2** Crate FFI `winmedia` nạp động Media Foundation, D3D11 và WASAPI có RAII guard và kiểm tra mất thiết bị. winmedia, docs/decisions/010-media.md · M · dep E1
- [x] **E3** Gắn `MediaSource`, `SourceBuffer`, `HTMLMediaElement` vào JS và báo `media_active` về host. script, otherwise, tests · M · dep E1,E2

### M-F · Chính sách tài nguyên và đo RAM (TAB-01, PERF-01)

- [x] **F1** Chính sách tài nguyên tự động: không thu hồi theo thời gian, bảo vệ tab đang mở, phát media, form chưa lưu, I/O và trạng thái chưa rõ. policy, tabs, tests · M · dep E3
- [x] **F2** Kịch bản đo RAM toàn cây tiến trình (`WorkingSetPrivate` và `PrivateBytes`) và báo cáo cơ sở M-F. benchmarks/matrix.ps1, report-mf.md · S · dep F1

### M-G · Đóng gói và nghiệm thu cuối (SPEC §5.3)

- [x] **G1** Pipeline đóng gói phát hành, `THIRD_PARTY_NOTICES.txt`, checksum, tài liệu nâng cấp/cập nhật bảo mật và bảng nghiệm thu cuối. scripts/package.ps1, docs/decisions/011-packaging-and-updates.md, checkpoint-final.md · M · dep F2

### M-H · Hoàn thiện UI-01, NAV-01, WEB-01 và kiểm tra log SEC-01

- [x] **H1** Hàm che giấu bí mật URL/log (`redact_url`), kiểm tra log SEC-01 và bộ phân giải tìm kiếm tiếng Việt (`search_url`, `resolve_address_bar`). crates/net · S · dep G1
- [x] **H2** Thanh điều khiển cửa sổ một thanh + nút Dừng/Tải lại + phím F11 + chữ bài đọc chọn/sao chép được. otherwise/main.rs, tabs.rs · M · dep H1

### M-I · Sửa theo biên bản nghiệm thu 13/12/2026

- [x] **I1** Bỏ khung Windows, một hàng theo mockup, crate `winchrome` cho kéo/đổi kích thước. otherwise/main.rs, tabs.rs, winchrome · M · dep H2
- [x] **I2** Mở HTTPS công khai qua broker (không IP thô, không cổng lạ), giữ URL khi lỗi, nối `resolve_address_bar`. net/lib.rs, tabs.rs · M · dep I1
- [x] **I3** Trang thật không còn làm hỏng tab: tài liệu tới 1 MiB, cắt bớt thay vì lỗi, lỗi script thường bị bỏ qua, mã hóa Latin-1. net, engine, ipc, runtime · M · dep I2

