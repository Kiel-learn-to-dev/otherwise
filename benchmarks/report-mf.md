# Otherwise — báo cáo đo cơ sở M-F, 13/12/2026

**Đạt mục tiêu thử nghiệm cho kịch bản Cửa sổ trống (≤ 50 MiB).** Trung vị 60 giây trên bản Release hiện tại (`8865113`) là **7,863 MiB** Private Working Set toàn cây và **8,602 MiB** Private Bytes, không còn tiến trình Otherwise nào sau khi đóng cửa sổ.

| Kịch bản | Mục tiêu SPEC §7 | Trung vị WorkingSet MiB | Đỉnh WorkingSet MiB | Trung vị PrivateBytes MiB | CPU (giây) | Kết luận |
|---|---|---:|---:|---:|---:|---|
| Cửa sổ trống (60 giây, 12 mẫu) | ≤ 50 MiB | 7,863 | 7,863 | 8,602 | 0,172 | Đạt |
| Đọc báo | ≤ 100 MiB | — | — | — | — | Chưa thử |
| Nghe nhạc (mở / thu nhỏ) | ≤ 100 MiB | — | — | — | — | Chưa thử |
| Xem video 1080p60 | ≤ 250 MiB | — | — | — | — | Chưa thử |
| Vừa xem vừa đọc | ≤ 350 MiB | — | — | — | — | Chưa thử |

Các mẫu Private Working Set (MiB, mỗi 5 giây): `7.863, 7.863, 7.863, 7.863, 7.863, 7.863, 7.863, 7.863, 7.863, 7.863, 7.863, 7.809`.

Lệnh chạy từ thư mục gốc:

```powershell
cargo build --release --locked --workspace --target x86_64-pc-windows-msvc
powershell -NoProfile -ExecutionPolicy Bypass -File .\benchmarks\matrix.ps1 -Runs 1 -DurationSeconds 60 -IntervalSeconds 5
```

- Commit `8865113`, `rustc 1.100.1 (20ddd0171 2026-11-25)`, Windows 11 build 26300 (`10.0.26300.0`) x64 MSVC.
- CPU `AMD Ryzen AI 7 350 w/ Radeon 860M`, GPU `AMD Radeon(TM) 860M Graphics`, RAM 31,12 GiB.
- SHA256 bản Release (`.\target\x86_64-pc-windows-msvc\release\otherwise.exe`): `823C45AB73659D30D14A570DFF29E2594F544003B9C5147964A3E26B412A47DB`.
- `LingeringProcesses=0` xác nhận ngay sau `CloseMainWindow()`.
- Các kịch bản dài hạn (30 phút × 3 lượt, 8 giờ nghe nhạc, cuộn p95 ≤ 20 ms, khôi phục cửa sổ p95 ≤ 250 ms, rớt frame 1080p60) giữ nguyên trạng thái **Chưa thử** theo SPEC §2 và §7.
