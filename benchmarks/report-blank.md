# Otherwise — cửa sổ trống, 12/12/2026

**Đạt mục tiêu thử nghiệm cho cửa sổ trống.** Trung vị ba lượt là 7,758 MiB Private Working Set toàn cây, dưới 50 MiB. Chưa đo trang web, media hoặc độ mượt.

| Lượt | Trung vị MiB | Đỉnh mẫu MiB | Giây 60 MiB | CPU tiến trình (giây) |
|---|---:|---:|---:|---:|
| 1 | 7,797 | 7,801 | 7,758 | 0,063 |
| 2 | 7,746 | 7,746 | 7,684 | 0,078 |
| 3 | 7,758 | 7,762 | 7,707 | 0,203 |

Chạy từ thư mục gốc bằng PowerShell 7.

~~~powershell
cargo build --release --locked --workspace --target x86_64-pc-windows-msvc
./benchmarks/blank.ps1
~~~

Mỗi lượt khởi động mới, một tab trống, không mạng hay hồ sơ. Lấy mẫu CIM mỗi 5 giây trong 60 giây, cộng các PID cùng thời điểm rồi lấy trung vị 12 mẫu. Đỉnh là giá trị lớn nhất trong các mẫu, có thể bỏ lỡ đỉnh lúc khởi động. Kiểm thử Debug chạy song song ở một số thời điểm, không nằm trong cây Release. Không còn tiến trình Otherwise sau khi đóng. CPU thấp khi đứng yên, chưa đo số khung vẽ.

- Commit ece8cd6, rustc/Cargo 1.100.1, Windows 11 Home Single Language build 26300, x64 MSVC, 168 DPI (175%), RAM khả dụng cho hệ điều hành 31,12 GiB.
- Ryzen AI 7 350, Radeon 860M, driver 32.0.22076.3. Slint 1.19.1 với std, compat-1-2, backend-winit, renderer-software.
- SHA256 86DCAC3848B122951371A6031198A3AB60A7A04C0F19B8277C81D37EBB068A83.

## Kiểm tra offline

12 test đạt ở Debug và Release. Đã chạy cửa sổ thật. [Bài mẫu](river.png) hiển thị dấu tiếng Việt. Mở từ Menu hoặc nhập otherwise:river rồi Enter. Mô phỏng sự kiện phím qua Slint trong bản thử Debug xác nhận Ctrl+L chọn hết, Enter, Alt+←/→, F5, Ctrl+T, Ctrl+Tab, Ctrl+W và khôi phục vị trí 100 px. Chưa thử cuộn đến cuối bằng chuột thật.

[Thanh công cụ](toolbar.png) có nhãn chữ và tên truy cập trong mã. Kiểm tra trực quan cửa sổ trống bằng SLINT_SCALE_FACTOR ở [100%](scale-1.png), [150%](scale-1.5.png), [200%](scale-2.png) không thấy chồng nút. Chưa thử đổi DPI Windows thật, IME tiếng Việt và trình đọc màn hình. Nút hệ thống nằm trên thanh tiêu đề gốc riêng, chưa đạt yêu cầu một thanh của UI-01. Tải lại đồng bộ, chưa có tải mạng để dừng. Các tiêu chí ngoài phạm vi offline chưa thử.
