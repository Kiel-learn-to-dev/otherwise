# 010 · Media Foundation, D3D11 và WASAPI qua FFI

E2 thêm crate FFI hẹp `crates/winmedia` chỉ phụ thuộc `windows-sys = "=0.61.2"` (`Win32_Foundation`, `Win32_System_LibraryLoader`, `Win32_System_Com`), không thêm gói ngoài nào vào `Cargo.lock`.

- **Nạp động:** `LoadLibraryW` + `GetProcAddress` cho `mfplat.dll` (`MFStartup`/`MFShutdown`), `d3d11.dll` (`D3D11CreateDevice`) và `ole32.dll` (`CoInitializeEx`/`CoUninitialize`/`CoCreateInstance`/`CoTaskMemFree`). Nếu thiếu DLL hoặc thiết bị âm thanh (môi trường headless), trả về `MediaBackendError::Unavailable` hoặc `NoAudioDevice` có kiểu, không panic.
- **Biên `unsafe` và RAII:** Mọi con trỏ COM bọc trong `ComPtr` tự gọi `IUnknown::Release`; phiên Media Foundation và COM MTA giải phóng qua `MediaFoundationGuard` và `ComApartment`. Các chỉ số vtable (`ID3D11Device::GetDeviceRemovedReason` slot 39, `IMMDeviceEnumerator::GetDefaultAudioEndpoint` slot 4, `IMMDevice::Activate` slot 3, `IAudioClient::GetMixFormat` slot 8) đối chiếu từ Windows SDK `10.0.26100.0\um`.
- **Giới hạn đã biết:** E2 xác minh khởi tạo runtime Media Foundation, tạo thiết bị D3D11 (phần cứng hoặc WARP) kèm kiểm tra mất thiết bị, và truy vấn định dạng mix WASAPI mặc định. Giải mã phần cứng H.264/VP9/AV1, vòng lặp render âm thanh liên tục 60 phút/8 giờ và đo rớt khung hình 1080p60 cần bổ sung khi nối pipeline giải mã đầy đủ ở giai đoạn tiếp theo.
