# Checkpoint cuối (M-G) — 13/12/2026

Otherwise 0.1.0, Windows 11 build 26300 (`10.0.26300.0`) x64 MSVC, Rust `1.100.1 (20ddd0171 2026-11-25)`, commit nền `c5bb796`. Cổng SPEC §5.3 Debug và Release (`x86_64-pc-windows-msvc`), kịch bản đo RAM 60 giây ([report-mf.md](../benchmarks/report-mf.md)) và pipeline đóng gói ([package.ps1](../scripts/package.ps1)) đều đạt.

## Các mốc kỹ thuật đã hoàn thành

- **M-A / M-B / M-C:** DOM + CSS cascade + Taffy layout + paint diff, Boa JS + microtask/timer + Shadow DOM + Custom Elements, adblock EasyList/ABPVN + ngoại lệ theo site.
- **M-D (`8e8b411` .. `fbed5ff`):** Hồ sơ DPAPI theo user (`winprofile`), WebCrypto (`ring`), xác thực WebAuthn tại host + FFI `winwebauthn` gắn cửa sổ chủ và hủy, kiểm chứng SEC-01 cục bộ.
- **M-E (`17e2935` .. `d2db3c5`):** Bộ MSE thuần Rust + đồng hồ âm thanh chủ (`media`), probe Media Foundation / D3D11 / WASAPI (`winmedia`), cầu nối JS `MediaSource` / `HTMLMediaElement` báo `media_active` về host (`tests/media.rs`).
- **M-F (`8865113` .. `a133c79`):** Chính sách tài nguyên tự động (`policy.rs` bảo vệ tab đang mở, phát media, form chưa lưu, I/O và trạng thái chưa rõ — `tests/policy.rs`), đo RAM cây tiến trình Release 7,863 MiB WorkingSet / 8,602 MiB PrivateBytes với 0 tiến trình rớt lại sau thoát (`benchmarks/matrix.ps1`).
- **M-G (`ddb2b5e`):** Đóng gói `dist/otherwise-win64/` (`otherwise.exe`, `filters-local/`, `THIRD_PARTY_NOTICES.txt`, `manifest.json`, `SHA256SUMS.txt`) và tài liệu nâng cấp/cập nhật bảo mật ([011-packaging-and-updates.md](../docs/decisions/011-packaging-and-updates.md)).
- **M-H (`c5bb796` + H2):** Che giấu bí mật URL/log (`redact_url`), phân giải tìm kiếm tiếng Việt (`search_url`, `resolve_address_bar`), nút Dừng/Tải lại + nút điều khiển cửa sổ một thanh, phím F11 toàn màn hình và vùng bài đọc chọn/sao chép được (`read-only: true`).

## Bảng trạng thái nghiệm thu SPEC §2

Theo SPEC §2, yêu cầu nào chưa thử trên điều kiện thực tế bên ngoài **không** được tính là đạt toàn phần.

| Mã | Trạng thái | Bằng chứng tự động / cục bộ | Phần còn lại (nghiệm thu người dùng / máy thứ hai) |
|---|---|---|---|
| UI-01 | Đạt cục bộ, chưa thử IME/trình đọc màn hình | Cửa sổ không khung, một hàng gồm Quay lại, Tải lại/Dừng, tab/ô địa chỉ, +, ⋯ và 3 nút cửa sổ; kéo, đổi kích thước, nhấp đúp phóng to (13/12/2026, đã chụp ảnh kiểm tra). Hàng tab chỉ có khi từ 2 tab. | IME tiếng Việt tay, trình đọc màn hình, DPI 100/150/200%. |
| NAV-01 | Đạt một phần | Ô địa chỉ nhận URL HTTPS, tên miền trần và từ khóa; giữ URL khi lỗi; Back/Forward, Ctrl+L/T/W/Tab, Alt+←/→, Alt+1–9, F5, Esc, F11. | Google Search trả trang yêu cầu JavaScript nên chưa dùng được kết quả; chuyển hướng tới tên miền khác chưa kiểm thử rộng. |
| WEB-01 | Chưa đạt toàn phần | Tải được vnexpress.net và tuoitre.vn qua HTTPS, hiển thị chữ tiếng Việt có dấu. | Chưa có ảnh, CSS ngoài; bố cục là văn bản thô; chưa kiểm tra bài báo cụ thể và theo liên kết ngoài cùng origin. |
| ADS-01 | Chưa đạt toàn phần | Matcher EasyList/ABPVN, ngoại lệ theo site, hoàn tác (`otherwise-net` `tests/filters.rs`, `tests/http.rs`). | Kiểm thử thực địa trên trang báo/player thật. |
| AUTH-01 | Chưa thử (site thật) | Cookie/CORS/CSP/storage/DPAPI/WebCrypto đã qua test cục bộ (`tests/profile.rs`, `tests/crypto.rs`). | Người dùng tự đăng nhập Google thật, kiểm tra phiên sau khởi động lại và đăng xuất. |
| PASS-01 | Chưa thử (thiết bị thật) | Kiểm tra origin/RP ID/challenge/timeout tại host (`tests/webauthn.rs`), FFI `winwebauthn` (`009-webauthn.md`). | Xác nhận và hủy passkey qua Windows Hello / khóa bảo mật thật. |
| MUS-01 | Chưa đạt toàn phần | MSE + audio clock + ẩn video + `media_active` (`crates/media`, `tests/media.rs`) và probe WASAPI/MF (`winmedia`). | Phát YouTube Music Premium liên tục 60 phút (và 8 giờ trước phát hành) khi thu nhỏ và đọc báo. |
| VID-01 | Chưa thử (clip thật) | Sync frame `<= 100 ms`, drop/hold, D3D11 probe (`crates/media`, `winmedia`). | Giải mã và phát video 1080p60 30 phút, đo frame rớt (< 1%) và đồng bộ A/V thực tế. |
| TAB-01 | Đạt cục bộ (cần thử tải thật) | Chính sách tự động bảo vệ media, form, I/O, trạng thái chưa rõ và active tab (`tests/policy.rs`), khôi phục scroll khi mở lại. | Mô phỏng thiếu RAM trong phiên sử dụng thật dài hạn. |
| SEC-01 | Đạt cục bộ (chưa mở Internet) | AppContainer (`001-appcontainer.md`), TLS (`002-http.md`), IPC/origin/cookie/CORS/CSP, chặn renderer đọc `state.bin` (`tests/profile.rs`), chặn `rpId` giả (`tests/webauthn.rs`), che giấu token/cookie trong URL/log (`redact_url`). | Kiểm chứng trên site Internet thật và ký số / cập nhật bảo mật trước dùng hằng ngày. |
| PERF-01 | Đạt phần cửa sổ trống | Release cửa sổ trống 7,863 MiB ≤ 50 MiB, 0 tiến trình rớt lại ([report-mf.md](../benchmarks/report-mf.md)). | Đo lại 4 kịch bản còn lại (đọc báo, nghe nhạc, video, vừa xem vừa đọc), p95 cuộn ≤ 20 ms, khôi phục ≤ 250 ms, build sạch trên máy Windows x64 thứ hai. |

SHA256 bản Release (`otherwise.exe` trong `dist/otherwise-win64/`): `8B7379C6449988C06855A37DAA4013F67913B866E159742B9A1D732CE57BDAAA`
