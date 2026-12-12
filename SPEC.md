# Otherwise Browser — Đặc tả sản phẩm và kỹ thuật

**Bản 0.1 · 12/12/2026 · Windows x64 · Chờ duyệt yêu cầu**

Otherwise là trình duyệt có engine do dự án tự xây dựng bằng Rust. Người dùng mở YouTube Music bằng tài khoản Premium, thu nhỏ cửa sổ để nghe nhạc, mở báo ở tab khác rồi quay lại mà không mất bài, vị trí đọc hay phiên đăng nhập. Đây là hành trình chính để đánh giá sản phẩm.

**Quyết định cần duyệt** gồm phạm vi tự xây, ranh giới bảo mật, tiêu chí nghe nhạc và cách đánh giá bộ nhớ. Tài liệu này thay thế các đề xuất dùng Firefox hoặc fork Southstar trong lịch sử thảo luận. Chưa có bản chạy hay kết quả đo của Otherwise.

## 1. Phạm vi và thứ tự ưu tiên

1. Bảo vệ tài khoản và dữ liệu. Nội dung web không được có quyền của giao diện trình duyệt.
2. Đăng nhập và phát qua trang chính thức. Không giảm chất lượng âm thanh, ngắt bài hoặc tự tải lại tab đang dùng để đạt chỉ tiêu RAM.
3. Giảm RAM toàn ứng dụng, CPU nền và độ trễ tương tác. Mỗi thay đổi hiệu năng phải có phép đo đối chứng.
4. Một giao diện, một chính sách tài nguyên tự động. Không buộc người dùng chọn chế độ.

**Tự xây** mô hình tài liệu, cầu nối JavaScript, vòng lặp sự kiện, điều phối CSS và layout, danh sách lệnh vẽ, điều hướng, quy tắc bảo mật, bộ nhớ, tích hợp media và giao diện. Được dùng thư viện chuyên biệt và API Windows. Không fork, nhúng hay khởi chạy trình duyệt khác để xử lý URL. Không Chromium, Electron, CEF, WebView2, Gecko, WebKit, Servo nguyên khối, Southstar hoặc V8. Không sao chép mã dự án tham khảo vào kho.

**Ngoài phạm vi bản đầu** gồm đa nền tảng, đồng bộ tài khoản Otherwise, cửa hàng extension, AI runtime, giao diện YouTube tự dựng, tải nhạc ngoại tuyến và trình trích xuất luồng riêng. Không ngầm chuyển sang trình duyệt khác khi trang lỗi.

## 2. Hành vi người dùng và điều kiện nghiệm thu

Mỗi mã yêu cầu phải có kết quả đạt, không đạt hoặc chưa thử, kèm phiên bản, môi trường và bằng chứng. Chưa thử không được tính là đạt.

| Mã | Hành vi cần có | Cách xác nhận |
|---|---|---|
| UI-01 | Một thanh gồm Quay lại, Tải lại/Dừng, ô địa chỉ, menu và điều khiển cửa sổ. Chỉ hiện hàng tab khi có từ hai tab. | Mở và đóng tab thứ hai. Kiểm tra bàn phím, nhập tiếng Việt bằng IME, focus, DPI 100/150/200% và tên truy cập của mọi nút. Không che tên miền thật. |
| NAV-01 | Ô địa chỉ nhận URL hoặc truy vấn khi nhấn Enter. Không gửi ký tự khi đang gõ. | Thử URL HTTPS, tiếng Việt, chuyển hướng, Back/Forward, Ctrl+L/T/W, Ctrl+Tab, Alt+←/→, F5 và F11. Chuyển hướng phải cập nhật đúng địa chỉ. |
| WEB-01 | Đọc báo ở trang gốc, cuộn, theo liên kết, quay lại, chọn và sao chép chữ. | Kiểm thử bài có ảnh và dấu tiếng Việt trên VnExpress và Tuổi Trẻ. Ghi URL, ngày, lỗi bố cục. Quay lại đúng đoạn đang đọc nếu tài liệu không đổi. |
| ADS-01 | Chặn quảng cáo và theo dõi theo bộ lọc mặc định. Menu có một ngoại lệ theo site. | Trang thử có tài nguyên cần chặn và cần giữ. Máy chủ không nhận request bị chặn. Đổi ngoại lệ, tải lại, kiểm tra hai site độc lập và khả năng hoàn tác. Không phá đăng nhập hay player. |
| AUTH-01 | Đăng nhập Google trên trang thật, đi qua xác minh bổ sung nếu được yêu cầu và lưu phiên được phép. | Người dùng tự xác thực sau khi đạt SEC-01. Đóng toàn bộ ứng dụng rồi mở lại, kiểm tra tài khoản và thư viện. Thử đăng xuất. Nếu Google yêu cầu xác thực lại, ghi rõ nguyên nhân nếu biết. |
| PASS-01 | Hỗ trợ passkey khi Google và thiết bị cung cấp. | Thử xác nhận và hủy qua Windows WebAuthn. Kiểm tra origin, RP ID và thao tác hủy. Không tuyên bố hỗ trợ chỉ vì thấy nút đăng nhập. |
| MUS-01 | YouTube Music nhận Premium và phát playlist khi thu nhỏ hoặc đọc báo. | Kiểm tra trạng thái gói và thư viện. Phát 60 phút, chuyển bài thủ công và tự động, tạm dừng, khôi phục cửa sổ. Trước phát hành chạy 8 giờ. Không ngắt do UI, giải phóng tab hay treo tiến trình. |
| VID-01 | Xem video YouTube có hình và tiếng, tua, đổi chất lượng và toàn màn hình. | Chạy 30 phút ở 1080p60 trên máy và nội dung hỗ trợ. Xác nhận độ phân giải thực, số frame rớt, đồng bộ A/V trước và sau tua. Ghi rõ giải mã phần cứng hay phần mềm. |
| TAB-01 | Giữ tab phát media, form chưa lưu, gọi điện hoặc đang tải lên. Không thu hồi tab chỉ vì hết thời gian. | Mô phỏng thiếu RAM trên trang thử. Quay lại tab, kiểm tra âm thanh, dữ liệu nhập, vị trí cuộn và số lần tải lại. Nếu không xác định được trạng thái an toàn, giữ tab. |
| SEC-01 | Cách ly site, tiến trình, phiên và tài nguyên Windows. | Vượt các kiểm thử âm ở mục 4 trước khi dùng tài khoản. Không tiếp tục nếu chứng chỉ lỗi hay renderer chạy ngoài chính sách bảo vệ. |
| PERF-01 | Đo chi phí toàn ứng dụng và trả tài nguyên khi không cần. | Chạy ma trận mục 7. Khi thoát bình thường, không còn tiến trình Otherwise thường trú. |

**Mặc định đề xuất cần duyệt** là mở `https://music.youtube.com/` khi khởi động bình thường, tab mới trống, tìm kiếm Google khi gửi truy vấn. Không tự phát nhạc lúc khởi động. Khi lỗi mạng, giữ URL và nút thử lại. Không tự gửi lại biểu mẫu POST.

## 3. Tám quyết định kỹ thuật cần kiểm chứng

Các lựa chọn dưới đây là giả thuyết triển khai. Khi thay đổi phải giữ hành vi mục 2 và ghi lý do.

| Vấn đề | Lựa chọn đầu tiên | Bằng chứng cần có |
|---|---|---|
| Tiến trình | Bộ điều phối tin cậy quản lý cửa sổ, phiên và cấp quyền. Renderer giới hạn theo site, kể cả frame khác site. Khởi tạo dịch vụ media khi dùng. | Đo số tiến trình, bộ nhớ nền và khả năng phục hồi khi renderer dừng. Không ấn định trần process làm mất cách ly. |
| JavaScript | Thử boa_engine 0.22.0 qua lớp tích hợp của dự án. Điều phối task, microtask, timer và cập nhật hình theo tiêu chuẩn. | Chạy test262 chọn lọc và WPT cho Promise, module, event, Shadow DOM, custom elements. Đo parse, thực thi, heap và độ trễ trên trang thật. |
| DOM | Dùng TreeSink của html5ever 0.40.1 để ghi vào kho node tự xây. Handle có chỉ số và thế hệ, dữ liệu hiếm lưu riêng. Tracing liên kết DOM và JS. | Node bị gỡ vẫn truy cập được khi JS giữ. Sau khi bỏ tham chiếu, chu trình DOM–listener–JS thu hồi được. Handle cũ không trỏ nhầm node mới. |
| CSS và vẽ | Dùng cssparser và selectors cho cú pháp. Thử Taffy 0.16.1 cho block, flex và grid. Tự xử lý cascade, kế thừa, inline, chữ, bảng và invalidation. Giữ danh sách lệnh vẽ, chỉ cập nhật vùng đổi. | So ảnh với vẽ lại toàn phần sau đổi class, font, kích thước, cuộn và thay DOM. Nếu không xác định đúng vùng, vẽ lại đầy đủ. |
| Media | Tự tích hợp MSE. Ưu tiên Media Foundation, D3D11 và WASAPI. Lấy đồng hồ âm thanh làm mốc khi có tiếng. Giới hạn hàng đợi, có tín hiệu tạm dừng nguồn khi đầy. | Kiểm thử append, remove, abort, hết hạn mức, seek, hết dữ liệu, đổi thiết bị và mất GPU. Chỉ công bố giảm sao chép khi đã đo. |
| Xác thực | Phiên web do Otherwise quản lý. Cần cookie, lưu trữ theo origin, Fetch, WebCrypto, chuyển hướng và WebAuthn cho passkey. | Kiểm tra khả năng mở trang Google sớm, không nhập dữ liệu nhạy cảm. AUTH-01 và MUS-01 độc lập. OAuth token không được tính là phiên Premium. |
| Giao diện | Thử Slint 1.19.1 với software renderer cho thanh công cụ. Thử bề mặt nội dung riêng qua DirectComposition. | So với Win32 trên cùng nội dung và DPI nếu chi phí ghép bề mặt đáng kể. Đo lúc đứng yên, cuộn và khôi phục. Không duy trì vòng vẽ khi UI không đổi. |
| Bộ nhớ | Arena cho dữ liệu bố cục tạm, GC cho đối tượng có tham chiếu, buffer tái sử dụng, cache có ngân sách. Bắt đầu với allocator mặc định. | Tách riêng JS, DOM, style, ảnh giải mã, media, GPU và bộ nhớ chưa phân loại. Chỉ đổi allocator khi có bằng chứng phân mảnh hoặc giữ trang bộ nhớ. |

Các phiên bản là ứng viên đối chiếu ngày 12/12/2026. Chưa xác nhận toàn bộ có thể liên kết với nhau. Khi khởi tạo workspace, kiểm tra MSRV, giấy phép, tính năng tùy chọn và cây phụ thuộc. Chỉ thêm crate khi có phép thử sử dụng nó.

## 4. Hợp đồng giữa các thành phần

- **Điều hướng và IPC.** Bộ điều phối cấp định danh tab, tài liệu và thế hệ điều hướng. Kiểm tra loại thông điệp, độ dài, quyền và chủ sở hữu trước khi xử lý. Giới hạn hàng đợi. Hủy công việc cũ và bỏ phản hồi trễ sau điều hướng. Dữ liệu chia sẻ phải có thời điểm trả buffer rõ ràng.
- **Mạng.** Thử một runtime dùng chung với HTTP và TLS qua thư viện Rust. Bộ điều phối xác định origin từ tài liệu đã xác nhận. Xét chính sách mạng và lọc từng request trước khi tải, kể cả sau redirect. Tôn trọng TLS, CSP, CORS, SameSite, Secure, HttpOnly và phân vùng lưu trữ. Không tải dự đoán mặc định.
- **Chặn nội dung.** Thử crate adblock 0.13.7 với EasyList và ABPVN. Tách chi phí bộ lọc khỏi chi phí trang. Chia sẻ tập quy tắc bất biến khi an toàn, áp CSS theo site. Kiểm tra phiên bản và giấy phép trước phân phối. Khi cập nhật lỗi, giữ bộ hợp lệ trước đó.
- **Media.** JS và DOM không đồng bộ chờ thiết bị âm thanh. Hàng đợi chỉ giữ dữ liệu cần cho phát và tua. Khi giảm bộ nhớ, thu hồi ảnh ngoài vùng nhìn và bề mặt tái tạo được trước. Không làm mất dữ liệu player còn cần. Video tạm ẩn vẫn phải giữ âm thanh và tính đúng đắn của timeline.
- **Biên tin cậy.** Renderer không được tự đọc hồ sơ, tệp cá nhân, mở tiến trình con hoặc gửi yêu cầu mạng ngoài bộ điều phối. Thử AppContainer với quyền tối thiểu. IPC không tin nội dung từ renderer. Frame khác origin không được đọc DOM, cookie hay storage của nhau nếu không được phép. Trình xử lý media cũng nhận dữ liệu không tin cậy.
- **Kiểm thử âm SEC-01.** Trang thử A không đọc được dữ liệu riêng của B. Tệp ngoài vùng được cấp bị từ chối. Tin IPC sai thế hệ, quá lớn hoặc sai quyền bị loại. TLS sai tên miền bị từ chối. Nhật ký, ảnh chụp, báo cáo lỗi và benchmark không chứa mật khẩu, token, cookie, chuỗi truy vấn riêng tư hay dữ liệu passkey.
- **Lỗi.** Renderer lỗi chỉ hiển thị lỗi ở tài liệu bị ảnh hưởng. Không tự gửi lại biểu mẫu. Nếu không tạo được sandbox, chỉ cho phép bài thử cục bộ tin cậy, không mở Internet. Nếu Google từ chối engine, ghi nhận rào cản, không giả mạo trình duyệt hay nhập phiên từ ứng dụng khác.

## 5. Quy trình build trên Windows

**Trạng thái hiện tại.** Thư mục dự án mới có tài liệu. Chưa có Cargo workspace, mã nguồn, Git hay CI. Đã kiểm tra sự hiện diện của rustc và Cargo 1.100.1, rustfmt, Clippy, target x86_64-pc-windows-msvc, MSVC Build Tools và Windows SDK 10.0.26100.0. Chưa thử liên kết hay chạy executable.

### 5.1. Kiểm tra môi trường ngay trên máy

Dùng PowerShell 7. Với mọi lệnh native bên dưới, dừng khi mã thoát khác 0. Không coi một lệnh sau thành công là bằng chứng cho lệnh trước.

```powershell
Set-Location -LiteralPath 'D:\Otherwise Browswer'
rustup show active-toolchain
rustc -Vv
cargo -V
rustup component list --installed
rustup target list --installed
$vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
& $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
Get-ChildItem -LiteralPath "${env:ProgramFiles(x86)}\Windows Kits\10\Lib" -Directory
```

Phải tìm thấy toolchain MSVC x64, rustfmt, Clippy, đường dẫn Visual Studio và SDK. Xác nhận liên kết bằng bản chạy tối thiểu sau khi có mã. Không tự cài hoặc thay toolchain mặc định của máy.

### 5.2. Cấu trúc dự kiến khi bắt đầu triển khai

```text
SPEC.md                       Yêu cầu và tiêu chí nghiệm thu
rust-toolchain.toml           Pin 1.100.1, rustfmt và clippy
Cargo.toml                    Workspace, edition 2024, resolver 3
Cargo.lock                    Khóa phụ thuộc của ứng dụng
crates/otherwise/             Binary otherwise, giao diện và điều phối
crates/engine/                DOM, JS, style, layout, paint và media
crates/*/tests/               Kiểm thử tích hợp theo crate
tests/fixtures/               HTML, JS, ảnh và media có quyền sử dụng
docs/decisions/               Lý do thay đổi kiến trúc
benchmarks/                   Kịch bản và kết quả đã loại dữ liệu riêng tư
target/                       Sản phẩm build cục bộ, không đưa vào Git
```

Chỉ tạo module khi có chức năng đi kèm. Có thể tách nhiều vai trò tiến trình từ cùng executable. Tên package và binary giao diện dùng trong lệnh bên dưới là `otherwise`.

### 5.3. Lệnh sau khi có manifest và mã nguồn

Chỉ tạo khóa lần đầu khi workspace mới chưa có Cargo.lock. Các lần build thường lệ phải giữ lockfile. Khi thay dependency, duyệt thay đổi manifest và lockfile cùng nhau.

```powershell
if (-not (Test-Path -LiteralPath '.\Cargo.lock')) {
    cargo generate-lockfile
    if ($LASTEXITCODE -ne 0) { throw 'Không tạo được Cargo.lock' }
}
cargo metadata --locked --format-version 1 --no-deps
cargo tree --locked --workspace -e features
cargo fmt --all -- --check
cargo check --locked --workspace --all-targets
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
cargo build --locked --workspace
cargo run --locked --package otherwise --bin otherwise
```

Đóng cửa sổ thử trước khi chạy tiếp. Dùng cấu hình Release để đo, ghi lại phiên bản toolchain, mã commit, feature, CPU, GPU, driver, RAM, bản Windows và DPI.

```powershell
cargo test --release --locked --workspace --target x86_64-pc-windows-msvc
cargo build --release --locked --workspace --target x86_64-pc-windows-msvc
$exe = '.\target\x86_64-pc-windows-msvc\release\otherwise.exe'
Get-FileHash -LiteralPath $exe -Algorithm SHA256
& $exe
```

**Điều kiện phát hành.** Build sạch từ cùng commit và lockfile trên máy Windows x64 thứ hai. Kiểm tra DLL, helper, tài nguyên, giấy phép, thông báo nguồn và hash. Chạy trên máy không có môi trường dev. Kiểm tra khởi động, phát nhạc, tắt hẳn, nâng cấp giữ hồ sơ và khả năng quay lại bản trước. Có quy trình cập nhật bảo mật trước khi dùng tài khoản hằng ngày. Không phát hành chỉ vì biên dịch thành công.

## 6. Quy ước mã và chiến lược kiểm thử

Tên module, hàm và biến theo `snake_case`, kiểu theo `UpperCamelCase`. Lỗi dữ liệu ngoài trả về `Result` hoặc trạng thái rỗng có nghĩa. Không dùng panic cho lỗi trang. Mặc định cấm unsafe trong logic thuần Rust. FFI Windows nằm sau API hẹp, mỗi khối unsafe giải thích điều kiện an toàn, vòng đời và thread sở hữu.

Ví dụ kiểm tra số byte tối thiểu trước khi cấp phát. Bộ đệm thật còn phải xét stride, định dạng và tổng hạn mức đang dùng.

```rust
fn rgba_bytes(width: usize, height: usize, limit: usize) -> Option<usize> {
    let bytes = width.checked_mul(height)?.checked_mul(4)?;
    (bytes > 0 && bytes <= limit).then_some(bytes)
}
```

Kiểm tra 1920 × 1080 trả 8.294.400 byte khi đủ hạn mức. Kích thước bằng 0, phép nhân tràn hoặc thiếu 1 byte hạn mức đều trả None.

| Tầng | Bài kiểm tra bắt buộc | Điều kiện đạt |
|---|---|---|
| Unit bằng Rust | Handle hết hạn, overflow, bộ nhớ đệm, origin, cookie, lọc URL, hàng đợi media | Có trường hợp bình thường, biên và dữ liệu lỗi cho từng quy tắc. |
| DOM và JS | Tạo, gỡ rồi dùng lại node trong JS. Chu trình listener. Promise lồng nhau. Callback sau điều hướng. Lặp mở/đóng tài liệu 100 lần. | Kết quả và thứ tự đúng. Không truy cập nhầm document. Đo số node còn sống và giải thích phần còn giữ. |
| Chuẩn web | Chọn tập cố định từ WPT và test262 theo phần đã công bố. Ghi revision, test đã bỏ qua và lý do. | Không có regression chưa giải thích. Báo riêng tương thích ngôn ngữ và Web API. |
| Hiển thị | Trang có dấu tiếng Việt, đổi font, flex/grid, cuộn, thay kích thước và DPI. | Kết quả vẽ từng vùng khớp với vẽ toàn bộ trong dung sai đã ghi của máy thử. |
| Mạng và media | Máy chủ cục bộ lập lại được, MSE chia segment, dữ liệu lỗi, mất mạng rồi khôi phục, seek, minimize. | Không treo, không crash, hàng đợi hữu hạn. Có log thời gian, hình và âm thanh thực. |
| Thử đầu cuối | Kiểm tra UI-01 đến PERF-01. Chạy trang công khai sau khi kiểm chứng cách ly, thử tài khoản sau SEC-01. | Mỗi mã có bằng chứng. Đăng nhập do người dùng trực tiếp thực hiện. Không lưu bí mật vào fixture. |

Mỗi lỗi đã sửa cần bài kiểm thử tái hiện hoặc quy trình tái hiện thủ công nếu phụ thuộc thiết bị. Trước khi chấp nhận thay đổi, chạy bài thử liên quan và chuỗi kiểm tra Cargo phù hợp. Mỗi hành vi quan trọng có ít nhất một phép thử thành công và một phép thử thất bại. Không dùng tỷ lệ phủ dòng để thay thế nghiệm thu sản phẩm.

## 7. Đo RAM, độ mượt và độ ổn định

Các mốc dưới đây là **mục tiêu nghiên cứu** cho bản Release trên cùng một máy tham chiếu, chưa phải cam kết. Dùng MiB (1.048.576 byte). Mốc 100 MiB được quy ước từ thảo luận “tầm 100 MB”. Không áp chỉ tiêu shell cho toàn bộ website.

| Kịch bản | Điều kiện | Mục tiêu Private Working Set toàn cây |
|---|---|---:|
| Cửa sổ trống | Một tab trống, ổn định 60 giây | ≤ 50 MiB |
| Đọc báo | Một bài cố định có ảnh, cuộn từ đầu đến cuối | ≤ 100 MiB |
| Nghe nhạc | Một playlist Premium, xác nhận có hay không giải mã video, đo riêng mở và thu nhỏ | ≤ 100 MiB |
| Xem video | Một video 1080p60 ở chất lượng cố định | ≤ 250 MiB |
| Vừa xem vừa đọc | Video tiếp tục phát và một tab báo đang dùng | ≤ 350 MiB |

**Cách đo.** Dùng hồ sơ thử riêng. Giữ nguyên URL, trạng thái đăng nhập, cache nóng/lạnh, chất lượng media và độ phân giải. Chạy từng cấu hình ba lần, luân phiên thứ tự, mỗi lần 30 phút ngoài bài cửa sổ trống. Lấy mẫu mỗi 5 giây, cộng các tiến trình đang sống cùng thời điểm. Báo trung vị 10 phút cuối của từng lần và trung vị của ba lần. Ghi thêm đỉnh toàn phiên và mẫu riêng quanh chuyển bài. Không cộng các giá trị đỉnh xảy ra ở thời điểm khác nhau.

**Khi thu nhỏ**, dùng Private Bytes để đánh giá phần bộ nhớ riêng còn cam kết, đối chiếu với Private Working Set, độ trễ khôi phục và hành vi nghe nhạc. Mốc trong bảng chỉ áp cho Private Working Set. Theo dõi GPU riêng, tránh cộng trùng bộ nhớ chia sẻ. Ghi CPU toàn máy do Otherwise sử dụng, thời gian phản hồi phím, p95 thời gian khung hình khi cuộn, lần tải lại ngoài ý muốn, lỗi tiếng và khung hình rớt. Chạy dài 8 giờ và lưu xu hướng thay vì suy diễn rò rỉ từ một mẫu.

**Ngưỡng đề xuất để duyệt** trên màn hình 60 Hz với bài thử cục bộ cố định gồm p95 khoảng cách giữa các khung khi cuộn ≤ 20 ms, p95 khôi phục cửa sổ đến khi nhận được nhập liệu ≤ 250 ms qua 20 lần thử, tỷ lệ rớt frame 1080p60 dưới 1% sau khi ổn định và sai lệch hình–tiếng ≤ 100 ms trên clip chuẩn. Phân biệt gián đoạn do mạng với lỗi ứng dụng.

**Quyết định.** So sánh bản cơ sở và bản chỉ thay một yếu tố. Chỉ giữ tối ưu khi cải thiện vượt dao động giữa các lần chạy mà không mất chức năng hoặc độ mượt. Nếu vượt mục tiêu RAM, xác định thành phần giữ bộ nhớ trước khi đổi thư viện. Nếu Google Login hoặc Premium chưa hoạt động, trạng thái sản phẩm vẫn là thử nghiệm, dù RAM thấp.

## 8. Ranh giới và quy trình duyệt

- **Luôn làm** — Ghi lý do thay đổi spec, kiểm tra phụ thuộc trực tiếp và bắc cầu, giới hạn dữ liệu bên ngoài, đo trước và sau tối ưu, giữ bằng chứng không chứa thông tin tài khoản.
- **Cần thống nhất trước** — Thay kiến trúc engine, thay mô hình phân quyền, thay đổi dữ liệu hồ sơ không tương thích, thêm dịch vụ thường trú, thay mục tiêu sản phẩm hoặc phát hành ra ngoài.
- **Không làm** — Nhúng engine bị loại trừ, nhập cookie từ trình duyệt khác, giả mạo trình duyệt để vượt chặn đăng nhập, bỏ kiểm tra TLS, lưu bí mật vào kho, ép trim Working Set hoặc GC định kỳ để làm đẹp số đo, xóa kiểm thử lỗi để cho qua bản build.

**Quy trình** — Duyệt đặc tả → duyệt kế hoạch kỹ thuật → duyệt danh sách công việc có phép xác nhận → triển khai từng phần và nghiệm thu. Đây là bước đặc tả. Các điều kiện kỹ thuật bắt buộc đã nêu trong tài liệu, chưa lập backlog hoặc tạo mã nguồn.

**Các điểm cần người dùng duyệt** gồm trang khởi động, bộ chỉ tiêu đề xuất và quy ước dùng thư viện Rust độc lập cùng API Windows. Khả năng Google chấp nhận engine, chi phí surface Slint và hiệu năng Boa là câu hỏi thực nghiệm của nhóm phát triển.

## 9. Nguồn đối chiếu

- Quy trình [Cargo build](https://doc.rust-lang.org/cargo/commands/cargo-build.html), [Cargo test](https://doc.rust-lang.org/cargo/commands/cargo-test.html), [Clippy](https://doc.rust-lang.org/clippy/usage.html).
- [TreeSink của html5ever](https://github.com/servo/html5ever/blob/HEAD/markup5ever/interface/tree_builder.rs), [Boa GC](https://github.com/boa-dev/boa/blob/HEAD/core/gc/src/lib.rs), [Boa jobs](https://docs.rs/boa_engine/latest/boa_engine/job/), [Taffy](https://github.com/DioxusLabs/taffy).
- [API vẽ lại Slint](https://docs.rs/slint/latest/slint/platform/software_renderer/enum.RepaintBufferType.html), [benchmark UI độc lập](https://github.com/HeyVasily/rust-desktop-comparison/blob/HEAD/docs/desktop-results.md). Số liệu UI không đại diện cho trình duyệt.
- [MSE](https://www.w3.org/TR/media-source-1/), [D3D11 và Media Foundation](https://learn.microsoft.com/en-us/windows/win32/medfound/supporting-direct3d-11-video-decoding-in-media-foundation), [DirectComposition](https://learn.microsoft.com/en-us/windows/win32/directcomp/architecture-and-components).
- [AppContainer](https://learn.microsoft.com/en-us/windows/win32/secauthz/appcontainer-isolation), [Site Isolation](https://hacks.mozilla.org/2021/05/introducing-firefox-new-site-isolation-security-architecture/), [WebAuthn](https://learn.microsoft.com/en-us/windows/win32/webauthn/-webauthn-portal), [đăng nhập Google](https://support.google.com/accounts/answer/7675428?hl=en).
- [Web Platform Tests](https://github.com/web-platform-tests/wpt), [test262](https://github.com/tc39/test262), [adblock-rust](https://github.com/brave/adblock-rust), [ABPVN](https://github.com/abpvn/abpvn).
