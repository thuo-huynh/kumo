# Phone remote: HTTP không mã hoá trong mạng nội bộ, token cho mọi request

Điện thoại mở một trang do Kumo phục vụ (axum) trên địa chỉ LAN của máy. Tắt mặc định; trạng thái bật nằm trong `remote.json`, ngoài Settings, để khôi phục bản sao lưu không tự mở mạng.

- QR chứa mã ghép 128 bit, dùng một lần, hết hạn sau 5 phút. Đổi lấy token 256 bit trong cookie `HttpOnly`; máy chỉ lưu hash. Thu hồi có hiệu lực ngay.
- Mọi request khác (trang, asset, WebSocket, audio) phải có token, đến từ địa chỉ mạng nội bộ, gọi đúng `ip:port` (chống DNS rebinding); WebSocket còn kiểm `Origin`.
- Điện thoại chỉ gửi được một tập tin nhắn đóng (điều khiển Player, nhận / trả âm thanh). Không có Tauri IPC nào đi qua mạng.
- Audio trên điện thoại được proxy từ `*.googlevideo.com`, chỉ cho thiết bị đang giữ đầu ra.

**Status**: accepted

**Considered Options**

- HTTPS với chứng chỉ tự ký: điện thoại cảnh báo mỗi lần, dạy người dùng bỏ qua cảnh báo.

**Rủi ro**

- Không có TLS: người nghe lén được Wi-Fi (mạng công cộng, mạng không mật khẩu) có thể lấy cookie và điều khiển Kumo đến khi thiết bị bị thu hồi. UI cảnh báo chỉ bật trên mạng tin tưởng.
- Kẻ nghe lén cũng thấy mã ghép nếu điện thoại dùng nó trước chủ nhân.
