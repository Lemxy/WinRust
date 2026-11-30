# Kiểm tra chấp nhận bản VN

Danh sách này dành cho kiểm thử trên máy ảo. Các ô chưa đánh dấu là việc cần chạy trong môi trường tương ứng, không phải kết quả đã xác nhận.

## Giao diện Windows 10/11

- [ ] Máy sạch chưa có `lang.txt`: bộ cài và plugin dùng tiếng Việt, kể cả khi Windows dùng tiếng Anh.
- [ ] Máy đã lưu `en`, `ru`, `ja`, `pt`, `zh`: giữ lựa chọn cũ; các danh sách có đủ sáu ngôn ngữ.
- [ ] Chọn Tiếng Việt từ bộ cài, topbar và Settings; các ứng dụng đang mở đổi theo trong khoảng một giây. Đóng/mở lại menu và cửa sổ có tiêu đề tạo sẵn.
- [ ] Khởi động lại: lựa chọn tiếng Việt được giữ. Thử tài khoản không có quyền ghi `lang.txt` và xem thông báo lỗi lưu.
- [ ] DPI 100%, 125%, 150%, 200%: dấu tiếng Việt rõ; nút, danh sách ngôn ngữ, menu và hộp thoại không chồng/cắt nội dung chính.
- [ ] Mở toàn bộ trang Trình quản lý tác vụ và Settings; kiểm tra tooltip, bảng, menu, số lượng, ngày/tháng và dấu thập phân.
- [ ] Trong thư mục tạm: thử sao chép, đổi tên, ZIP, 7z và Thùng rác; kiểm tra thông báo thành công/thất bại.
- [ ] Kiểm tra Alt+Space, tìm công cụ bằng tiếng Việt và đổi ngôn ngữ. Không dịch đường dẫn hay lệnh được thực thi.
- [ ] Xem trước debloat/purge và dọn đĩa. Không áp dụng thao tác xóa vĩnh viễn ngoài máy ảo có snapshot.

## Cập nhật có chữ ký

- [ ] Cài bản VN phiên bản N trên máy ảo, chọn `vi`, ghi lại các thành phần đã cài.
- [ ] Phát hành bản N+1 có khóa VN; chạy tác vụ cập nhật hoặc `WinRust.exe autoupdate` với quyền phù hợp.
- [ ] Chỉ thành phần đã cài được thay thế; khởi động lại chương trình và kiểm tra phiên bản mới cùng tiếng Việt.
- [ ] `lang.txt` không bị ghi đè. Nhật ký có kết quả cập nhật.
- [ ] Dùng fixture/local test server trong bản test để kiểm tra sai chữ ký, sai hash, hạ phiên bản và tải thất bại: không thay file hợp lệ bằng file bị từ chối. Không thay URL production để thử.
- [ ] Bản cài gốc chuyển sang VN bằng một lần cài thủ công; lần tiếp theo tự cập nhật từ kênh VN.

## GitHub Actions

- [ ] PR có macro thiếu `vi:` không vượt qua kiểm tra bản dịch.
- [ ] PR có lỗi test/build không được tự hợp nhất/phát hành.
- [ ] Xung đột upstream giữ PR để xử lý, không bỏ thay đổi VN.
- [ ] Sai hoặc thiếu secret dừng trước khi công bố release; không có khóa bí mật trong log/artifact.
- [ ] Main thay đổi trong lúc build: workflow không phát hành revision cũ.
- [ ] Release thành công có đủ ba file; chữ ký manifest được kiểm tra bằng khóa công khai đã nhúng.
