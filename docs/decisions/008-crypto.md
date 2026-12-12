# 008 · WebCrypto qua ring trong otherwise-script

D7 thêm `crypto.getRandomValues`, `crypto.randomUUID` và `crypto.subtle` vào `otherwise-script` bằng `ring = "=0.17.14"` (đã khóa sẵn trong `Cargo.lock` cho `rustls`, giấy phép ISC/MIT-style, không thêm phụ thuộc bắc cầu mới vào workspace).

- `#![forbid(unsafe_code)]` được giữ nguyên ở `crates/script`.
- Nhóm thuật toán hỗ trợ: `SHA-256`/`384`/`512`, `HMAC`, `AES-GCM` (128/256, IV 12 byte, tag 128 bit), `ECDSA` (`P-256`+`SHA-256`, `P-384`+`SHA-384`), `Ed25519`, `PBKDF2` (tối đa 1.000.000 vòng) và `HKDF`.
- Mọi bộ đệm đầu vào/đầu ra giới hạn 65.536 byte mỗi lần gọi; mỗi realm tối đa 256 khóa. Khóa tạo với `extractable = false` không cho phép `exportKey`, và mọi phép toán kiểm tra bit `usages` trước khi thực thi.
- Đã kiểm chứng bằng vector chuẩn RFC 4231, RFC 5869, RFC 6070, NIST SHA-256 và AES-128-GCM cùng các phép thử âm cho giới hạn và quyền khóa.
