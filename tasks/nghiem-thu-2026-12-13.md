# Nghiệm thu Otherwise 0.1.0 — 13/12/2026

**Kết luận: CHƯA NGHIỆM THU.** Cả ba lỗi người dùng báo đều tái hiện được, đã rõ nguyên nhân. Bảng trạng thái trong [checkpoint-final.md](checkpoint-final.md) có ba khẳng định không đúng với mã nguồn (xem mục 3).

Môi trường: commit `7e2f0dc`, Windows 11 build 26300 x64, bản đóng gói `dist/otherwise-win64/otherwise.exe`.

## 1. Cổng kiểm tra tự động

| Bước | Kết quả |
|---|---|
| `cargo fmt --all -- --check` | Đạt |
| `cargo clippy --locked --workspace --all-targets -- -D warnings` | Đạt |
| `cargo test --locked --workspace` | Đạt, khoảng 130 test, 0 lỗi |
| Test bị `#[ignore]` (8) | Chưa chạy: `filter_reload`, `upstream`, `denied_profile`, `save_test_profile`, `filters::swap_preserves_inflight`, `snapshot`, `tests::waiting_worker`, `probe` |

Bộ test đạt nhưng **không chứng minh duyệt web được**. Test `tabs::tests::only_exact_local_routes` khẳng định `https://music.youtube.com` phải bị chặn.

## 2. Ba lỗi đã báo

### 2.1. Không truy cập được Internet

- `check()` ở [crates/net/src/lib.rs:65-76](../crates/net/src/lib.rs#L65-L76) chỉ cho phép host `127.0.0.1`.
- `Page::resolve` ở [crates/otherwise/src/tabs.rs:51-59](../crates/otherwise/src/tabs.rs#L51-L59) chuyển mọi địa chỉ khác thành `Blocked`, tức trang "Ngoại tuyến".
- Thử thực tế: gõ `https://vnexpress.net/` rồi nhấn Enter thì ô địa chỉ bị đổi thành `otherwise:offline`. URL người dùng nhập bị mất, trái với SPEC §2 ("Khi lỗi mạng, giữ URL và nút thử lại").
- Trong mã **không có cờ hay biến môi trường nào** để mở Internet.

Mở cổng mạng vẫn chưa đọc được báo thật, vì còn các chặn sau:

| Chặn | Vị trí |
|---|---|
| Nội dung tài liệu giới hạn 64 KiB. Trang VnExpress hoặc YouTube lớn hơn nên trả `Error::Body`. | [net/src/lib.rs:383](../crates/net/src/lib.rs#L383) |
| Chỉ nhận HTML UTF-8. Không có ảnh, không có CSS ngoài (ghi chú A7). | net, engine |
| Thời gian chờ toàn cục 5 giây | [net/src/lib.rs:95-102](../crates/net/src/lib.rs#L95-L102) |
| TLS provider ghi chú "Loopback-only prototype… Revisit before enabling external TLS" | [net/src/lib.rs:78-85](../crates/net/src/lib.rs#L78-L85) |
| `resolve_address_bar` và `search_url` (H1) không được gọi từ ứng dụng | net/src/lib.rs |
| Liên kết chỉ được theo trong cùng origin (`resolve_link`) | net/src/lib.rs |

Theo SPEC §4 và §8, mở Internet là thay đổi mô hình phân quyền, thuộc nhóm **cần thống nhất trước**.

### 2.2. Còn thanh tiêu đề riêng

- Cửa sổ có style `0x16CF0000`, gồm `WS_CAPTION`. Slint chưa đặt `no-frame`.
- Kết quả là hai bộ nút thu nhỏ, phóng to và đóng: một bộ trên thanh tiêu đề Windows, một bộ trên thanh công cụ.
- Khi bỏ khung, phải tự làm vùng kéo cửa sổ và cạnh đổi kích thước. Dự án dùng Slint 1.19.1 `backend-winit`.

### 2.3. Giao diện khác mockup

Không so phần khung demo của mockup (dòng "Otherwise / 1·2·5 tab / Căn tâm / Thanh tối" và chân trang "Bản thử ngoại tuyến… / Đặt lại").

| Mockup | Bản chạy |
|---|---|
| Một hàng duy nhất. Tab nằm cùng hàng, tab đang mở chính là ô địa chỉ (có icon và nút đóng). | Hàng tab tách riêng, nút tab kéo hết chiều ngang |
| Nút biểu tượng: ←, ⟳ (đổi thành × khi đang tải), +, ⋯ | Nút chữ "Tải lại" và "Menu". Không có + và ⋯ |
| Không có nút Tiến. "Trang sau" nằm trong menu. | Có nút → riêng |
| Bảng màu riêng: sáng `#eaf0ed` / giấy `#fffdf7`, tối xanh `#19231f` | Theo `Palette` hệ thống (xám tối) |
| Bài đọc dùng chữ có chân, có dòng đầu trang | Chữ không chân, chỉ có tiêu đề và thân bài |
| Menu là danh sách tab, "Mở lại tab vừa đóng", "Trang sau" | Menu gồm lọc, tab mới, đóng tab, bài mẫu |

## 3. Khẳng định sai trong checkpoint-final.md

1. NAV-01 ghi "Bật cờ mở URL công khai để kiểm thử…". Cờ này không tồn tại.
2. M-H ghi "phân giải tìm kiếm Google tiếng Việt". Hàm có tồn tại nhưng không được nối vào ô địa chỉ.
3. UI-01 ghi "Thanh công cụ Slint một thanh". Thực tế có hai thanh (tiêu đề Windows và thanh công cụ), và hàng tab là hàng thứ ba khi có từ hai tab.

## 4. Phần hoạt động đúng

- Hàng tab chỉ hiện khi có từ hai tab.
- Bài mẫu `otherwise:river` hiển thị đúng dấu tiếng Việt.
- Renderer chạy trong tiến trình con (`otherwise.exe --renderer …`).
- Đóng cửa sổ thì không còn tiến trình `otherwise` nào.
- Phím Ctrl+L, Ctrl+T và Enter hoạt động.

## 5. Bảng trạng thái SPEC §2

| Mã | Trạng thái | Ghi chú |
|---|---|---|
| UI-01 | Không đạt | Còn thanh tiêu đề, bố cục khác mockup |
| NAV-01 | Không đạt | Không mở được URL HTTPS hay truy vấn, mất URL đã nhập |
| WEB-01 | Không đạt | Không vào được VnExpress hay Tuổi Trẻ |
| ADS-01 | Đạt cục bộ | Chưa thử trên trang thật |
| AUTH-01, PASS-01, MUS-01, VID-01 | Chưa thử | Bị chặn vì không có mạng |
| TAB-01 | Đạt cục bộ | Theo test chính sách |
| SEC-01 | Đạt cục bộ | Chỉ trong phạm vi loopback |
| PERF-01 | Đạt phần cửa sổ trống | Tab trống chưa sinh renderer, 4 kịch bản còn lại chưa đo |

Ảnh chụp lúc kiểm tra nằm trong thư mục scratchpad của phiên, không đưa vào kho.

## 6. Đã sửa sau biên bản (cùng ngày)

- **Thanh tiêu đề:** cửa sổ không khung, một hàng theo mockup (←, tải lại/dừng, tab hoặc ô địa chỉ, +, ⋯, thu nhỏ/phóng to/đóng). Kéo, đổi kích thước và nhấp đúp phóng to đã thử bằng chuột thật.
- **Internet:** mở HTTPS tới tên miền công khai. Vẫn chặn HTTP, IP thô, cổng lạ, tên `.local`. Nội dung vẫn đi qua broker và renderer AppContainer. `vnexpress.net` và `tuoitre.vn` tải được, chữ có dấu đúng.
- **Địa chỉ:** URL người dùng nhập được giữ khi lỗi; tên miền trần thành HTTPS; từ khóa thành tìm kiếm Google.
- **Trang thật:** tài liệu tối đa 1 MiB và bị cắt nếu lớn hơn; giới hạn node/lệnh vẽ cắt bớt thay vì làm lỗi cả trang; script ném lỗi thường không làm hỏng trang (script bị dừng do giới hạn tài nguyên vẫn làm hỏng tab).
- fmt, clippy `-D warnings` và toàn bộ test đạt.

**Còn tồn tại:** không có ảnh và CSS ngoài; trang hiện dạng chữ thô. Google Search yêu cầu JavaScript nên không dùng được. Chưa đăng nhập Google, YouTube Music, passkey, video: chưa thử và với engine hiện tại nhiều khả năng chưa chạy được. IME, trình đọc màn hình, DPI 100/150/200% chưa thử tay.
