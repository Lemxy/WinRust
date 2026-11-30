# WinRust-VN

**Giao diện Windows gọn nhẹ bằng Rust, có đầy đủ tiếng Việt.**

Tiếng Việt | [English](README.en.md) | [Русский](README.ru.md) | [日本語](README.ja.md) | [Português](README.pt-BR.md) | [简体中文](README.zh.md)

WinRust-VN là bản Việt hóa của [Lemxy/WinRust](https://github.com/Lemxy/WinRust), dành cho Windows 10/11 x64. Một bộ cài chứa thanh tác vụ, quản lý tệp, tìm kiếm NTFS, Trình quản lý tác vụ, Cài đặt, trình xem ảnh và công cụ dọn đĩa.

[Tải bản VN](https://github.com/iamtayky/WinRust-VN/releases) · [GitHub Actions](https://github.com/iamtayky/WinRust-VN/actions) · [Báo lỗi](https://github.com/iamtayky/WinRust-VN/issues)

Nếu chưa có release, bạn có thể tải artifact `WinRust-<commit>` từ lần build thành công trong Actions hoặc tự build theo hướng dẫn bên dưới.

> WinRust có thể tắt Windows Search, ẩn thanh tác vụ gốc và thay Explorer làm shell nếu bạn chọn thành phần tương ứng. Bộ cài chưa có chữ ký Authenticode nên SmartScreen có thể cảnh báo. Hãy đọc mô tả thay đổi và thử trên máy ảo trước khi thay shell. Bộ cài cố tạo điểm khôi phục trước khi thay đổi.

## Các thành phần

| Thành phần | Chức năng |
|---|---|
| topbar + ReShell | Thanh tác vụ, Start, đồng hồ, lịch, cài đặt nhanh và phím tắt |
| rust-search | Tìm tệp NTFS, mở ứng dụng và chạy lệnh bằng Alt+Space |
| rtaskmgr-win32 | Quản lý tiến trình, hiệu năng, dịch vụ và ứng dụng khởi động |
| rust-explorer + rs-shell | Quản lý tệp, màn hình nền, sao chép, ZIP và 7z; tùy chọn thay Explorer |
| rust-settings | Cài đặt màn hình, âm thanh, mạng, thiết bị và ngôn ngữ |
| wiztree / rs-du | Phân tích dung lượng và dọn đĩa |
| photoview | Xem ảnh |
| debloat | Tắt các thành phần nền với khả năng hoàn tác |
| purge | Xóa ứng dụng cài sẵn; không thể hoàn tác |

Trình duyệt thử nghiệm `plugins/chrome-rs` chưa nằm trong bộ cài và chưa thuộc đợt Việt hóa này. Nội dung ứng dụng bên ngoài, tên thiết bị, dữ liệu người dùng và thông báo do Windows cung cấp giữ ngôn ngữ của nguồn đó.

## Cài đặt và dùng thử

1. Tải `WinRust.exe` từ **releases của WinRust-VN** và chạy với quyền quản trị.
2. Chọn **Nhanh (đề xuất)** để cài các thành phần thông dụng, giữ Explorer và không xóa ứng dụng Windows.
3. Hoặc chọn **Tùy chỉnh (nâng cao)** để chọn từng thành phần. Đọc cảnh báo trước khi thay Explorer, dùng debloat hoặc purge. Bỏ chọn một thành phần đã cài sẽ gỡ thành phần đó.
4. Chờ bộ cài hoàn tất và xem kết quả từng thành phần.

Khi chưa cài, bạn có thể chọn **Dùng thử 15 phút không cần cài**. Thanh tác vụ, Start và cài đặt nhanh chạy từ thư mục tạm; kết thúc dùng thử sẽ khôi phục thanh tác vụ Windows.

Nếu Windows Search không tồn tại trên hệ thống, bước đó được bỏ qua kèm cảnh báo.

## Ngôn ngữ

Bản VN mặc định **Tiếng Việt** khi chưa có lựa chọn được lưu, trên mọi ngôn ngữ Windows. Nếu máy đã lưu lựa chọn như `en`, bản VN tôn trọng lựa chọn đó.

Bạn có thể đổi ngôn ngữ tại:

- Danh sách ngôn ngữ ở góc bộ cài.
- **Cài đặt thanh tác vụ → Ngôn ngữ**.
- **Cài đặt → Cá nhân hóa → Ngôn ngữ giao diện**.

Lựa chọn được lưu tại `%ProgramData%\WinRust\lang.txt`, dùng mã `vi`, `en`, `ru`, `ja`, `pt` hoặc `zh`. Chấp nhận cả `vi-VN` và `vi_VN`. Các chương trình theo dõi thay đổi trong khoảng một giây. Menu hoặc tiêu đề cột được tạo khi mở sẽ đổi ở lần mở tiếp theo.

Nếu không ghi được tệp ngôn ngữ, giao diện có thể chỉ đổi tạm trong cửa sổ hiện tại. Chạy bộ cài với quyền quản trị rồi chọn lại.

## Cập nhật mà vẫn giữ tiếng Việt

WinRust-VN dùng kênh cập nhật **iamtayky/WinRust-VN**, tách khỏi release của dự án gốc. Thay đổi upstream được hợp nhất vào mã nguồn VN, kiểm tra rồi build lại; không tải đè bằng file thực thi chưa có bản dịch.

Sau khi cài, tác vụ `WinRust-update` kiểm tra ở lúc khởi động và hằng ngày. Trình cập nhật kiểm tra chữ ký Ed25519 của manifest cùng SHA-256 của bộ cài, chỉ thay các chương trình đã được cài. Chương trình đang chạy dùng bản mới ở lần khởi động tiếp theo. Lựa chọn ngôn ngữ được giữ nguyên.

**Đang dùng bản gốc?** Cài thủ công bản VN một lần để chuyển sang kênh và khóa xác thực VN. Bản gốc không thể tự tin cậy khóa ký mới.

Nhật ký: `%ProgramData%\plugin-launcher\install.log`, các dòng `autoupdate:`. Muốn tắt tự cập nhật, vô hiệu hóa tác vụ `WinRust-update` trong Task Scheduler.

Quy trình tự phát hành cần được bật và cấu hình secret một lần trên GitHub: xem [thiết lập phát hành VN](docs/release-vn.md). Không có secret hợp lệ thì workflow không thể phát hành bản cập nhật.

## Gỡ bỏ và khôi phục

- Chạy bộ cài, chọn **Gỡ WinRust** để khôi phục Windows Search, thanh tác vụ, Trình quản lý tác vụ gốc và Explorer theo dữ liệu đã sao lưu.
- Hoặc mở **Cài đặt Windows → Ứng dụng → Ứng dụng đã cài → WinRust → Gỡ cài đặt**.
- Có thể gỡ riêng từng thành phần bằng dòng lệnh bên dưới.

Nếu không có thanh tác vụ hoặc màn hình nền: nhấn **Ctrl+Alt+Del → Trình quản lý tác vụ → Chạy tác vụ mới**, chạy `explorer.exe`, sau đó mở bộ cài để gỡ WinRust.

Các ứng dụng bị `purge` xóa vĩnh viễn không được khôi phục khi gỡ WinRust; cần cài lại từ Store hoặc winget.

## Build và kiểm tra

Cần Windows x64, Rust stable MSVC, Visual Studio C++ Build Tools cùng Windows SDK, và Node.js 22 trở lên cho các script kiểm tra. Dùng Developer PowerShell của Visual Studio.

```powershell
git clone https://github.com/iamtayky/WinRust-VN.git
cd WinRust-VN
git remote add upstream https://github.com/Lemxy/WinRust.git
node --test scripts/check-translations.test.mjs scripts/release.test.mjs scripts/maintenance.test.mjs
node scripts/check-translations.mjs
node scripts/check-release-config.mjs
powershell -ExecutionPolicy Bypass -File scripts\build-all.ps1
cargo test --workspace
cargo test --manifest-path plugins/rust-search/Cargo.toml
```

Kết quả: `target\release\plugin-launcher.exe`, chứa toàn bộ chương trình trong `payload.txt`. Đổi tên bản phân phối thành `WinRust.exe`. Không cần cài chương trình để chạy build và unit test.

Nếu workspace có Rust/C++ cài riêng trong `.tools`, dùng `powershell -ExecutionPolicy Bypass -File scripts\with-toolchain.ps1` để build; thêm `test --workspace` hoặc `test --manifest-path plugins/rust-search/Cargo.toml` vào cuối lệnh để chạy test. Script chỉ đặt môi trường cho tiến trình hiện tại, không thay PATH hệ thống.

`plugins/rust-search` có Cargo workspace riêng vì cần `panic = "unwind"`. Script build toàn bộ đã xử lý phần này. `chrome-rs` không được build trong bộ cài.

## Đóng góp bản dịch

Chuỗi dịch nằm trong mã Rust, dùng cơ chế hiện có:

```rust
t!("Открыть", "Open", vi: "Mở")
tf!("{} файлов", "{} files", vi: "{} tệp", count)
```

Giữ các nhánh `ja:`, `pt:`, `zh:` hiện có và thêm `vi:` phía sau. Giữ nguyên tên, số lượng và kiểu tham số định dạng. Tên lệnh, đường dẫn, giao thức và khóa cấu hình không được dịch.

Mọi bộ chọn dùng `Lang::ALL`. CI chặn phát hành khi có lời gọi dịch thiếu nhánh `vi:` hoặc tham số định dạng không khớp. Khi upstream thêm chuỗi mới, cần bổ sung tiếng Việt rồi chạy lại workflow đồng bộ nếu kiểm tra chưa đạt.

[Danh sách kiểm tra giao diện và cập nhật](docs/qa-vn.md) dành cho người kiểm thử; build và unit test không thay thế việc kiểm tra trên máy ảo Windows.

## Giấy phép và tác giả

WinRust-VN dựa trên công sức của tác giả và cộng đồng [WinRust](https://github.com/Lemxy/WinRust). Giữ nguyên giấy phép kép [MIT](LICENSE-MIT) / [Apache-2.0](LICENSE-APACHE) và [danh sách người đóng góp](CONTRIBUTORS.md).
