# Kế hoạch triển khai: Otherwise Browser

**Nguồn:** [SPEC.md](../SPEC.md) bản 0.1 (12/12/2026) · **Trạng thái:** đang triển khai offline · **Lập ngày:** 12/12/2026

## Tổng quan

SPEC mô tả cả một trình duyệt, từ DOM, JS, media đến đăng nhập Google. Kế hoạch này chỉ chia nhỏ **ba giai đoạn đầu** (offline → cách ly → mạng), đủ để kiểm chứng các giả thuyết rủi ro nhất. Phần còn lại là mốc có câu hỏi thực nghiệm cần trả lời, chưa chia thành task. Lập task chi tiết cho chúng bây giờ chỉ là phỏng đoán.

Mỗi task là một lát dọc: chạy được, kiểm thử được, và có một commit riêng. Mỗi task ghi mã yêu cầu SPEC §2 mà nó đóng góp. Task chỉ đóng góp một phần thì ghi rõ là "một phần". Không task nào được coi là đạt cả mã yêu cầu khi mới đạt một phần.

## Hiện trạng đã kiểm tra (12/12/2026)

| Mục | Kết quả |
|---|---|
| Git | Chưa có commit nào. Toàn bộ mã đang untracked. |
| `cargo test --locked --workspace` | Đạt: 3 test của `engine`. |
| `crates/otherwise/src/main.rs` | Chỉ có `fn main() {}`, không có `mod tabs`. 3 test của [tabs.rs](../crates/otherwise/src/tabs.rs) **không được biên dịch hay chạy**. |
| `cargo fmt --all -- --check` | **Không đạt.** Mã chưa được format. |
| `cargo clippy --locked ... -D warnings` | Thoát 0, nhưng còn 2 cảnh báo unused dependency (`engine`, `slint`) ở manifest của `otherwise`. |
| Chưa có | UI Slint, IPC, tiến trình renderer, sandbox, mạng, `docs/decisions/`, `benchmarks/`, CI. |

## Quyết định kiến trúc cho kế hoạch này

- **Tách lib/bin trong `otherwise`.** Logic tab và view-model nằm trong `lib.rs` để kiểm thử được. `main.rs` chỉ khởi động. Cách này tránh `dead_code` khi chạy `clippy -D warnings` mà không cần `#[allow]`.
- **Một executable, nhiều vai trò** (SPEC §5.2). Renderer là cùng `otherwise.exe` chạy với cờ `--renderer`.
- **Cách ly trước mạng.** Không nạp nội dung từ Internet khi chưa có kiểm thử âm SEC-01 (SPEC §2, SEC-01). Phase 2 đứng trước Phase 3 vì lý do này.
- **Crate chỉ được thêm khi có phép thử dùng nó** (SPEC §3). Mỗi dependency mới ghi lý do, giấy phép và kết quả `cargo tree` trong `docs/decisions/`.
- **Cổng kiểm tra chuẩn** của mọi task, theo SPEC §5.3. Chạy trong PowerShell 7 và dừng khi mã thoát khác 0:
  ```powershell
  cargo fmt --all -- --check
  cargo clippy --locked --workspace --all-targets -- -D warnings
  cargo test --locked --workspace
  cargo build --locked --workspace
  ```
  Các task dưới đây gọi cổng này là **Cổng chuẩn** và chỉ ghi thêm kiểm tra riêng của task.

## Đồ thị phụ thuộc

```
T0 baseline ─ T1 cổng chuẩn xanh ─ T2 cửa sổ + thanh công cụ ─ T3 hiển thị bài (engine)
                                                                     │
                                  ┌──────────────────────────────────┤
                                  │                                  │
                           T4 địa chỉ + phím tắt              T5 hàng tab giữ trạng thái
                                  └──────────────┬───────────────────┘
                                          T6 đo RAM/DPI/tên truy cập
                                                 │
                                        ★ Checkpoint 1 (offline)
                                                 │
                    T7 hợp đồng IPC ─ T8 renderer riêng ─ T9 spike AppContainer
                                                 │
                                        ★ Checkpoint 2 (cách ly)
                                                 │
                    T10 broker HTTP cục bộ ─ T11 TLS ─ T12 mở trang http(s) cục bộ
                                                 │
                                        ★ Checkpoint 3 (mạng)
                                                 │
                               Mốc M-A … M-G (chưa chia task)
```

T4 và T5 độc lập với nhau sau T3 và có thể làm song song. Các task còn lại tuần tự.

---

## Giai đoạn 0: Điểm xuất phát

### Task 0: Đã chốt baseline Git (8af9f96, phương án a)

**Mô tả:** Trước T0, repo chưa có commit. Mã đã viết sẵn (engine, tabs, workspace) chưa được duyệt trong kế hoạch này. `/build auto` cần cây làm việc sạch trước khi commit từng task, nên phải chốt một commit gốc.

**Tiêu chí chấp nhận:**
- [ ] Người dùng chọn một trong hai cách: (a) commit toàn bộ hiện trạng làm baseline `chore: baseline`, hoặc (b) chỉ commit các file kế hoạch/spec trước, phần mã giữ untracked đến khi T1.
- [ ] `git status --porcelain` rỗng sau khi chốt, ngoại trừ file người dùng chủ động giữ lại và nêu rõ.
- [ ] `Otherwise-Browser-Hoi-thoai.md` (đã nằm trong `.gitignore`) và `target/` không bị đưa vào.

**Kiểm tra:** `git log --oneline` có ít nhất một commit; `git status --short`.
**Phụ thuộc:** không. **Phạm vi:** XS. **Không tự thực hiện** nếu chưa có xác nhận.

---

## Giai đoạn 1: Lát cắt offline (UI-01, NAV-01, WEB-01, TAB-01 một phần)

Mục tiêu: `otherwise.exe` mở cửa sổ Slint, có thanh công cụ và tab, hiển thị `tests/fixtures/river.html` qua `engine`. Giai đoạn này cũng đưa hai dependency đang không dùng (`slint`, `engine`) vào dùng thật.

### Task 1: Đưa chuỗi lệnh SPEC §5.3 về trạng thái xanh trên mã hiện có

**Mô tả:** Format mã, tách `otherwise` thành lib + bin để 3 test tab chạy được, và xử lý cảnh báo manifest. Không thêm tính năng.

**Tiêu chí chấp nhận:**
- [ ] `cargo fmt --all -- --check` thoát 0.
- [ ] `cargo test --locked --workspace` chạy cả 3 test của `engine` và 3 test của `tabs`.
- [ ] `cargo clippy --locked --workspace --all-targets -- -D warnings` thoát 0 và không còn cảnh báo `dead_code`.

**Kiểm tra:** Cổng chuẩn; đếm số test chạy là 6.
**Phụ thuộc:** T0. **File:** `crates/otherwise/src/lib.rs` (mới), `main.rs`, `tabs.rs`, `Cargo.toml` (ghi nhận lý do giữ hoặc bỏ dependency tạm), `engine/src/*.rs` (chỉ format). **Phạm vi:** S.
**Lưu ý:** cảnh báo unused dependency của `slint` chỉ hết khi T2 dùng nó. Nếu cần, T1 bỏ dependency tạm rồi T2 thêm lại, và ghi rõ trong commit.

### Task 2: Cửa sổ Slint với thanh công cụ (UI-01 một phần)

**Mô tả:** Mở cửa sổ bằng Slint (backend winit, software renderer). Một thanh gồm Quay lại, Tải lại/Dừng, ô địa chỉ, menu và điều khiển cửa sổ. Trạng thái nút lấy từ view-model dựa trên `Tabs` (ví dụ `back_enabled`). Đây cũng là **spike rủi ro** cho câu hỏi "Slint có chạy và liên kết được trên máy này không".

**Tiêu chí chấp nhận:**
- [ ] `cargo run --locked --package otherwise --bin otherwise` mở cửa sổ có đủ thanh công cụ. Mọi nút có tên truy cập (accessible label).
- [ ] View-model có test: nút Quay lại bị tắt khi `past` rỗng và bật sau khi điều hướng. Có thêm một test cho trường hợp ngược lại.
- [ ] Không còn vòng vẽ chạy liên tục khi UI không đổi (quan sát CPU nền lúc đứng yên).

**Kiểm tra:** Cổng chuẩn; chạy tay và chụp ảnh cửa sổ vào `benchmarks/` (không có dữ liệu riêng tư).
**Phụ thuộc:** T1. **File:** `ui/*.slint`, `build.rs`, `lib.rs`, `main.rs`, `Cargo.toml`. **Phạm vi:** M.
**Rủi ro:** nếu Slint không liên kết được, dừng và viết `docs/decisions/` đề xuất Win32 thuần trước khi đi tiếp (SPEC §3, dòng Giao diện).

### Task 3: Hiển thị bài mẫu qua `engine` (WEB-01 một phần)

**Mô tả:** Tab ở trang `otherwise:river` nạp `river.html`, gọi `engine::read_fixture`, hiển thị tiêu đề và đoạn văn có dấu tiếng Việt, cuộn được, và lưu `scroll` theo tab. Trang không hợp lệ hiện thông báo Ngoại tuyến.

**Tiêu chí chấp nhận:**
- [ ] Bài mẫu hiển thị đúng dấu tiếng Việt (so với ảnh chụp tham chiếu bằng mắt, ghi lại môi trường).
- [ ] Cuộn đến cuối và quay lại tab khác rồi trở lại giữ đúng vị trí cuộn (kiểm thử trên view-model, có một ca âm: cuộn vượt giới hạn bị chặn).
- [ ] Nội dung vượt 64 KiB hoặc thiếu tiêu đề/đoạn văn hiện trạng thái lỗi có nghĩa, không panic.

**Kiểm tra:** Cổng chuẩn; chạy tay.
**Phụ thuộc:** T2. **File:** `ui/*.slint`, `lib.rs`, `tabs.rs`, `tests/fixtures/`. **Phạm vi:** M.

### Task 4: Ô địa chỉ và phím tắt (NAV-01 một phần)

**Mô tả:** Ô địa chỉ chỉ điều hướng khi nhấn Enter, không gửi gì khi đang gõ. Hỗ trợ Back/Forward, Ctrl+L, Alt+←/→, F5. Chỉ các route cục bộ đã có trong `Page::resolve`; URL ngoài chuyển sang trang Ngoại tuyến và không lộ chuỗi truy vấn riêng tư vào địa chỉ.

**Tiêu chí chấp nhận:**
- [ ] Gõ từng ký tự không thay đổi `Page` (test). Nhấn Enter mới điều hướng (test).
- [ ] Ctrl+L chọn toàn bộ ô địa chỉ; Alt+←/→ và F5 hoạt động (kiểm tra tay, ghi nhận).
- [ ] Nhập tiếng Việt bằng IME vào ô địa chỉ không mất ký tự (kiểm tra tay trên Windows, ghi phiên bản).

**Phụ thuộc:** T3. **File:** `ui/*.slint`, `lib.rs`, `tabs.rs`. **Phạm vi:** M.

### Task 5: Hàng tab chỉ hiện khi có từ hai tab (UI-01, TAB-01 một phần)

**Mô tả:** Ctrl+T mở tab, Ctrl+W đóng, Ctrl+Tab đổi tab. Hàng tab chỉ hiện khi có từ hai tab. Mỗi tab giữ trang, lịch sử, bản nháp địa chỉ và vị trí cuộn riêng.

**Tiêu chí chấp nhận:**
- [ ] Mở tab thứ hai thì hàng tab xuất hiện; đóng về một tab thì ẩn đi (test view-model).
- [ ] Đóng tab cuối cùng thoát ứng dụng có kiểm soát; đóng chỉ số không tồn tại không làm gì (đã có ở `tab_identity`, giữ nguyên).
- [ ] Đổi qua lại giữa hai tab giữ nguyên cuộn và bản nháp của từng tab.

**Phụ thuộc:** T3 (song song được với T4). **File:** `ui/*.slint`, `lib.rs`, `tabs.rs`. **Phạm vi:** M.

### Task 6: Đo cơ sở RAM, DPI và tên truy cập (PERF-01, UI-01 một phần)

**Mô tả:** Viết kịch bản đo Private Working Set toàn cây tiến trình cho kịch bản "Cửa sổ trống", ổn định 60 giây, theo SPEC §7. Ghi kết quả có môi trường đầy đủ. Kiểm tra bố cục ở DPI 100/150/200%. Chưa tối ưu gì, chỉ lấy số liệu gốc.

**Tiêu chí chấp nhận:**
- [ ] `benchmarks/` có kịch bản chạy lại được và một báo cáo ghi phiên bản toolchain, commit, CPU, GPU, RAM, bản Windows, DPI. Báo cáo không chứa dữ liệu riêng tư.
- [ ] Số đo cửa sổ trống được báo kèm mục tiêu ≤ 50 MiB và kết luận đạt/không đạt. Không đạt thì không chỉnh số.
- [ ] Mã yêu cầu nào chưa thử được ghi "chưa thử", không tính là đạt.

**Phụ thuộc:** T4, T5. **File:** `benchmarks/*.ps1`, `benchmarks/report-*.md`. **Phạm vi:** S.

### ★ Checkpoint 1 — Offline
- [ ] Cổng chuẩn xanh; tổng số test đã chạy được ghi lại.
- [ ] Mở `otherwise.exe`, đọc bài mẫu, đổi tab, quay lại đúng vị trí cuộn.
- [ ] Báo cáo T6 có số đo cơ sở. Thoát bình thường không còn tiến trình Otherwise.
- [ ] **Người dùng xem lại** trước khi sang Phase 2.

---

## Giai đoạn 2: Cách ly trước mạng (SEC-01)

### Task 7: Hợp đồng IPC có định danh và thế hệ (SEC-01 một phần)

**Mô tả:** Crate thuần Rust `ipc` định nghĩa thông điệp có loại, `tab_id`, `doc_id`, `generation`, quyền và độ dài tối đa, kèm bộ mã hóa/giải mã có kiểm tra. Chưa có tiến trình thật, chỉ là luật và test (SPEC §4, Điều hướng và IPC).

**Tiêu chí chấp nhận:**
- [ ] Thông điệp đúng được chấp nhận; sai thế hệ, quá lớn, loại không có quyền, hoặc cắt cụt đều bị loại với lỗi có kiểu (mỗi trường hợp một test).
- [ ] Hàng đợi có giới hạn; đầy thì từ chối chứ không tăng bộ nhớ.
- [ ] `#![forbid(unsafe_code)]`; không panic với dữ liệu ngẫu nhiên (thêm test thuộc tính hoặc fuzz nhẹ).

**Phụ thuộc:** Checkpoint 1. **File:** `crates/ipc/{Cargo.toml,src/lib.rs}`, `Cargo.toml` workspace. **Phạm vi:** S–M.

### Task 8: Renderer chạy trong tiến trình riêng (SEC-01, TAB-01 một phần)

**Mô tả:** Bộ điều phối khởi chạy `otherwise.exe --renderer`, bắt tay qua IPC, gửi nội dung fixture, nhận `Article` về. Phản hồi trễ sau điều hướng bị bỏ. Renderer dừng bất ngờ chỉ làm lỗi tài liệu đó và có nút thử lại, không gửi lại biểu mẫu (SPEC §4, Lỗi).

**Tiêu chí chấp nhận:**
- [ ] Bài mẫu hiển thị y như T3 nhưng được parse trong tiến trình riêng.
- [ ] Kill tiến trình renderer: tab hiện lỗi cục bộ, các tab khác không bị ảnh hưởng, thử lại thành công (test tích hợp).
- [ ] Phản hồi mang thế hệ cũ bị bỏ (test); lặp mở/đóng tài liệu 100 lần không để lại tiến trình mồ côi.

**Phụ thuộc:** T7. **File:** `crates/otherwise/src/{lib.rs,renderer.rs,main.rs}`, `crates/otherwise/tests/`. **Phạm vi:** M.

### Task 9: Spike AppContainer cho renderer (SEC-01) — **rủi ro cao**

**Mô tả:** Chạy renderer trong AppContainer với quyền tối thiểu. FFI Windows đặt sau một API hẹp, mỗi khối `unsafe` giải thích điều kiện an toàn, vòng đời và thread sở hữu (SPEC §6). Nếu không tạo được sandbox, chỉ cho phép trang cục bộ tin cậy và **không** mở Internet.

**Tiêu chí chấp nhận:**
- [ ] Kiểm thử âm do renderer tự thử trong sandbox: đọc tệp ngoài vùng được cấp bị từ chối; tạo tiến trình con bị từ chối; mở kết nối mạng bị từ chối.
- [ ] Khi tạo sandbox thất bại, bộ điều phối chuyển sang chế độ chỉ-cục-bộ, ghi rõ lý do, không âm thầm chạy ngoài sandbox.
- [ ] `docs/decisions/` có bản ghi: cách làm, giới hạn đã biết, những gì chưa kiểm chứng.

**Phụ thuộc:** T8. **File:** `crates/winsandbox/*` (mới, nơi duy nhất cho `unsafe`), `renderer.rs`, `docs/decisions/*.md`. **Phạm vi:** L, tách tiếp thành 9a (tạo tiến trình trong AppContainer) và 9b (các kiểm thử âm) khi bắt đầu.
**Rủi ro:** cần `doubt-driven-development` và người dùng xác nhận trước khi merge, vì thay đổi quyền tiến trình.

### ★ Checkpoint 2 — Cách ly
- [ ] Cổng chuẩn xanh; các kiểm thử âm SEC-01 của IPC và sandbox đạt.
- [ ] Ghi rõ mục SEC-01 nào đã đạt, chưa đạt, chưa thử (cách ly site, TLS sai tên miền sẽ ở Phase 3).
- [ ] **Người dùng xem lại.** Không sang Phase 3 nếu sandbox chưa dùng được hoặc chưa chấp nhận chế độ chỉ-cục-bộ.

---

## Giai đoạn 3: Mạng qua bộ điều phối (NAV-01, WEB-01, SEC-01 một phần)

### Task 10: Broker HTTP cục bộ và bản ghi quyết định thư viện

**Mô tả:** Viết `docs/decisions/` chọn thư viện HTTP/TLS (kiểm tra giấy phép, MSRV, `cargo tree --locked --workspace -e features`). Bộ điều phối tải tài nguyên qua một máy chủ thử cục bộ lập lại được. Mọi request, kể cả sau redirect, đi qua điểm lọc duy nhất. Renderer không có đường mạng riêng (SPEC §4, Mạng).

**Tiêu chí chấp nhận:**
- [ ] Tải trang từ máy chủ thử cục bộ qua broker; redirect được lọc lại ở từng bước (test: redirect sang đích bị cấm bị chặn).
- [ ] Không tải dự đoán; không gửi lại POST khi tải lại (test).
- [ ] Cây phụ thuộc và giấy phép được ghi lại; chỉ thêm đúng crate cần cho phép thử này.

**Phụ thuộc:** Checkpoint 2. **File:** `crates/net/*`, `docs/decisions/*.md`, `Cargo.toml`. **Phạm vi:** M.

### Task 11: TLS và kiểm thử chứng chỉ sai (SEC-01)

**Mô tả:** HTTPS qua broker với xác minh chứng chỉ. Chứng chỉ thử sinh lúc chạy test, không lưu bí mật vào kho.

**Tiêu chí chấp nhận:**
- [ ] Chứng chỉ hợp lệ cho đúng tên → tải thành công.
- [ ] Sai tên miền, hết hạn, hoặc không tin cậy → bị từ chối, hiển thị lỗi và không có đường bỏ qua trong bản mặc định.
- [ ] Nhật ký không chứa URL kèm chuỗi truy vấn riêng tư, cookie hay token (kiểm tra bằng test quét log).

**Phụ thuộc:** T10. **File:** `crates/net/*`, `crates/net/tests/`. **Phạm vi:** M.

### Task 12: Mở trang http(s) thử cục bộ từ ô địa chỉ (NAV-01, WEB-01 một phần)

**Mô tả:** Ô địa chỉ nhận URL của máy chủ thử (và truy vấn đi tìm kiếm theo mặc định đề xuất trong SPEC, nếu được duyệt) khi nhấn Enter, tải qua broker, đưa vào renderer, hiển thị. Lỗi mạng giữ nguyên URL kèm nút thử lại.

**Tiêu chí chấp nhận:**
- [ ] Mở trang thử có dấu tiếng Việt, theo liên kết, quay lại về đúng vị trí cuộn khi tài liệu không đổi.
- [ ] Redirect cập nhật đúng địa chỉ; mất mạng giữ URL và có nút thử lại.
- [ ] Mã yêu cầu nào chưa thử trên báo thật (VnExpress, Tuổi Trẻ) ghi "chưa thử". Chỉ trang cục bộ mới được tính là bằng chứng ở bước này.

**Phụ thuộc:** T11. **File:** `lib.rs`, `tabs.rs`, `renderer.rs`, `ui/*.slint`, tests. **Phạm vi:** M.
**Giới hạn đã biết:** `engine::read_fixture` chỉ đọc `h1` và `p` của tài liệu tin cậy. Hiển thị trang thật cần mốc M-A.

### ★ Checkpoint 3 — Mạng
- [ ] Cổng chuẩn xanh; kiểm thử âm TLS và redirect đạt.
- [ ] Bảng trạng thái từng mã yêu cầu SPEC §2: đạt / không đạt / chưa thử, kèm phiên bản và bằng chứng.
- [ ] **Người dùng xem lại** và lập task chi tiết cho mốc kế tiếp.

---

## Mốc tiếp theo (chưa chia task)

Thứ tự gợi ý theo rủi ro. Mỗi mốc kết thúc bằng một câu trả lời thực nghiệm.

| Mốc | Nội dung | Câu hỏi cần trả lời | Mã yêu cầu |
|---|---|---|---|
| M-A | DOM đầy đủ (TreeSink, handle có thế hệ), cascade CSS, Taffy, danh sách lệnh vẽ, vẽ vùng đổi | Taffy 0.16.1 đủ cho trang báo thật không? So với vẽ toàn phần có khớp không? | WEB-01 |
| M-B | Boa: spike liên kết và chạy script, tích hợp task/microtask/timer, test262 chọn lọc | Boa liên kết được với phần còn lại không? Parse, heap và độ trễ có chấp nhận được trên trang thật không? | WEB-01, AUTH-01 |
| M-C | adblock-rust với EasyList/ABPVN, ngoại lệ theo site | Chặn đúng mà không phá đăng nhập hay player không? | ADS-01 |
| M-D | Cookie, storage theo origin, Fetch, WebCrypto, WebAuthn | Google có chấp nhận engine không? Đây là câu hỏi thực nghiệm, không phải cam kết. | AUTH-01, PASS-01 |
| M-E | MSE, Media Foundation/D3D11/WASAPI, đồng hồ âm thanh | Phát liên tục 60 phút rồi 8 giờ không ngắt; hàng đợi có chặn thật không? | MUS-01, VID-01 |
| M-F | Chính sách tài nguyên tự động, không thu hồi tab media/form | Giữ ngân sách RAM mà không ngắt bài. | TAB-01, PERF-01 |
| M-G | Đóng gói, build sạch trên máy thứ hai, cập nhật bảo mật | Bản phát hành chạy trên máy không có môi trường dev. | Điều kiện phát hành §5.3 |

## Rủi ro và cách giảm

| Rủi ro | Mức | Cách giảm |
|---|---|---|
| Slint hoặc surface nội dung không liên kết/chạy tốt trên máy này | Cao | T2 là spike đầu tiên; nếu thất bại, viết ghi chú quyết định và cân nhắc Win32 trước khi đi tiếp. |
| Không dựng được AppContainer | Cao | T9 có chế độ chỉ-cục-bộ; Phase 3 không mở khi chưa giải quyết. |
| Google không chấp nhận engine | Cao | Không giả mạo trình duyệt. Trạng thái sản phẩm vẫn là thử nghiệm (SPEC §7). Kiểm tra sớm bằng M-D thay vì để đến cuối. |
| Boa không đủ nhanh/đủ chuẩn | Cao | Spike M-B đo trước khi cam kết; ghi lại lý do nếu đổi. |
| Mốc RAM 50/100/250/350 MiB là mục tiêu nghiên cứu | Trung bình | T6 lấy số gốc sớm; không chỉnh số đo, không trim working set (SPEC §8). |
| Phụ thuộc bắc cầu hoặc giấy phép không phù hợp | Trung bình | Kiểm tra `cargo tree` và giấy phép ở mỗi task thêm crate. |
| Phiên bản crate trong SPEC là ứng viên, chưa chắc liên kết được với nhau | Trung bình | Chỉ thêm khi có phép thử. Hiện mới `html5ever` và `slint` được thêm. |

## Câu hỏi cần bạn trả lời

1. **Baseline Git (T0):** commit toàn bộ hiện trạng làm baseline, hay chỉ commit spec/kế hoạch trước và để mã đi qua T1?
2. **SPEC vẫn ghi "Chờ duyệt yêu cầu".** Bạn đã duyệt đặc tả chưa? Ba điểm §8 cần xác nhận: trang khởi động (`https://music.youtube.com/` khi mở bình thường), bộ chỉ tiêu RAM/độ mượt đề xuất, và quy ước dùng thư viện Rust độc lập cùng API Windows.
3. **Nếu Slint không chạy được trên máy này (T2):** dừng và hỏi, hay chuyển ngay sang Win32?
4. **Cho phép T9 chạy ở chế độ chỉ-cục-bộ** nếu không tạo được AppContainer, hay coi đó là điều kiện dừng toàn dự án?
5. Mốc **M-D (Google/WebAuthn)** có nên được thử sớm hơn M-A để biết sớm Google có chấp nhận engine không, đổi lại hiển thị trang thật đến muộn hơn?
