# 009 · Windows WebAuthn qua webauthn.dll

D8b thêm crate FFI hẹp `crates/winwebauthn` dùng `windows-sys = "=0.61.2"` (`Win32_Foundation`, `Win32_System_LibraryLoader`, `Win32_UI_WindowsAndMessaging`) và `raw-window-handle = "=0.6.2"` (đã có trong `Cargo.lock` qua Slint/winit, không thêm gói bắc cầu mới).

- **Nạp động:** `LoadLibraryW("webauthn.dll")` và `GetProcAddress` một lần vào `OnceLock`, tự thoái lui về `Error::Unavailable` nếu DLL không có mặt trên môi trường cũ.
- **Biên `unsafe`:** Mọi `#[repr(C)]` struct đối chiếu theo `Windows Kits\10\Include\10.0.26100.0\um\webauthn.h`. Bộ đệm trả ra từ `WebAuthNAuthenticatorMakeCredential` và `WebAuthNAuthenticatorGetAssertion` được bọc bởi guard RAII (`AttestationGuard`, `AssertionGuard`) gọi `WebAuthNFreeCredentialAttestation` / `WebAuthNFreeAssertion` khi drop.
- **Cửa sổ chủ và hủy:** `otherwise::main` lấy `HWND` của cửa sổ Slint gắn cho `WindowsAuthenticator`. Mọi thao tác gắn `CancellationToken` (`WebAuthNGetCancellationId`), móc vào `Cancellation::set_hook` để gọi `WebAuthNCancelCurrentOperation` khi tab điều hướng, tải lại hoặc đóng; phản hồi trễ mang thế hệ cũ bị bỏ.
- **Giới hạn đã biết:** Phép thử tự động mới kiểm tra `WebAuthNGetApiVersionNumber`, `WebAuthNIsUserVerifyingPlatformAuthenticatorAvailable`, `WebAuthNGetCancellationId`/`WebAuthNCancelCurrentOperation` và hủy trước khi mở hộp thoại. Luồng xác thực sinh trắc học/security key thật cần người dùng thao tác trực tiếp trên máy có thiết bị.
