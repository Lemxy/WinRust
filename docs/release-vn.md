# Thiết lập phát hành và tự cập nhật WinRust-VN

## Khóa ký: cấu hình một lần

Trình cập nhật VN tin khóa công khai trong `update-key-vn.pub`. Khóa gốc `update-key.pub` được giữ làm tài liệu upstream, không được dùng cho kênh VN. Chữ ký manifest Ed25519 khác chữ ký Authenticode của Windows.

Khi khởi tạo fork lần đầu, tạo khóa bằng:

```powershell
node scripts/setup-signing.mjs
```

Lệnh từ chối ghi đè khóa đã có. **Workspace triển khai hiện tại đã có khóa VN**; không tạo lại khóa. Khóa bí mật nằm tại `.tools/secrets/update-signing.key`, đã bị loại khỏi Git. Hãy sao lưu ngoại tuyến và không đính kèm vào issue, PR, log hoặc release.

Thêm nội dung tệp khóa vào Actions Secret tên `WINRUST_SIGNING_KEY_HEX` của repository `iamtayky/WinRust-VN`. Có thể dùng GitHub CLI sau khi đăng nhập:

```powershell
gh auth login
Get-Content -Raw -LiteralPath .tools/secrets/update-signing.key | gh secret set WINRUST_SIGNING_KEY_HEX --repo iamtayky/WinRust-VN
```

Lệnh trên truyền nội dung tệp trực tiếp vào stdin của GitHub CLI. Không in khóa ra terminal để sao chép. Workflow kiểm tra khóa bí mật khớp khóa công khai trước khi ký.

Chỉ commit khóa công khai. Mất khóa bí mật hoặc tự đổi khóa công khai sẽ làm bản đang cài không xác minh được cập nhật mới; khi đó cần cài bộ cài mới thủ công.

## Quyền GitHub Actions

- Bật workflows của fork trong tab Actions nếu GitHub đang tắt mặc định.
- Trong **Settings → Actions → General**, cho phép workflow tạo và phê duyệt pull request. Workflow chỉ yêu cầu `contents: write` và `pull-requests: write` ở các job thực sự cần ghi.
- Quy tắc bảo vệ nhánh phải cho phép bot hợp nhất PR sau kiểm tra. Workflow không bỏ qua quy tắc bảo vệ.
- Bật phương thức merge commit, vì quy trình dùng `gh pr merge --merge`.
- Job build không nhận khóa ký. Secret chỉ được truyền vào bước ký sau khi build/test đạt và revision đã ở nhánh main.

## Quy trình tự động

`sync-upstream.yml` chạy lúc **08:17 giờ Việt Nam hằng ngày**; GitHub có thể xếp hàng làm trễ lịch. Có thể chọn **Run workflow** để chạy ngay.

1. Lấy commit mới từ `Lemxy/WinRust` nhánh `main`.
2. Tạo hoặc dùng lại nhánh `sync/upstream-<commit>`, giữ thay đổi VN và mở PR về main.
3. Nếu có xung đột, hủy lần merge trong checkout, giữ mã VN, ghi danh sách tệp xung đột vào PR và dừng.
4. Nếu hợp nhất được, tăng phiên bản số của fork, cập nhật Cargo.lock rồi kiểm tra toàn bộ trên Windows. Quy trình gọi CI trực tiếp vì sự kiện do `GITHUB_TOKEN` tạo không tự kích hoạt CI khác.
5. Chỉ hợp nhất đúng commit đã kiểm tra nếu main chưa đổi. Sau đó build/test lại commit merge và phát hành.

PR có lỗi build, test hoặc thiếu tiếng Việt được giữ mở. Sửa trên nhánh đó rồi chạy lại workflow đồng bộ. Với xung đột, hợp nhất commit upstream được ghi trong `.github/upstream-sync.json` vào nhánh PR, giải quyết xung đột, bổ sung bản dịch và đẩy nhánh lên trước khi chạy lại.

Phiên bản VN tăng đơn điệu theo số `MAJOR.MINOR.PATCH`, cao hơn phiên bản upstream và các release VN hiện có. Không dùng hậu tố `-vn` vì bộ so sánh cập nhật hiện tại chỉ hỗ trợ phiên bản số.

## Phát hành thủ công

Dùng khi có sửa riêng của VN hoặc cần chạy lại sau lỗi phát hành:

```powershell
node scripts/bump-version.mjs
# Xem diff, commit và push lên main theo quy trình của repository.
gh workflow run release.yml --repo iamtayky/WinRust-VN --ref main
```

Hoặc chạy `scripts/release.ps1` từ checkout main sạch đã push. Script chỉ yêu cầu Actions phát hành; không tự commit tất cả thay đổi hoặc tự ký trên máy phát triển.

`release.yml` kiểm tra lại bản dịch, cấu hình kênh, build và test, yêu cầu revision được kiểm tra vẫn là main hiện tại, rồi tải artifact để ký. Thiếu/sai secret thì dừng. Các file được tải lên draft trước, sau đó mới công bố release để tránh trình cập nhật nhìn thấy bộ tài sản chưa đủ.

Mỗi release gồm `WinRust.exe`, `manifest.txt`, `manifest.sig`. Không bao giờ tải khóa bí mật lên release.

Nếu còn draft sau một lỗi tải lên, kiểm tra draft trên GitHub trước khi xóa hoặc hoàn tất thủ công. Workflow từ chối ghi đè release hoặc draft cùng phiên bản. Nếu main đã nhận upstream nhưng lần phát hành thất bại, chạy lại **Release WinRust-VN**; không cần chờ upstream có commit mới.

## Chuyển từ bản gốc

Người dùng cần chạy bộ cài VN một lần để đổi nguồn cập nhật và khóa xác thực. Không bỏ qua xác minh chữ ký, không tin đồng thời release gốc để tránh ghi đè mất bản dịch. Giữ nguyên tệp `lang.txt`; nếu đã chọn tiếng Anh, người dùng chọn lại Tiếng Việt trong bộ cài.
