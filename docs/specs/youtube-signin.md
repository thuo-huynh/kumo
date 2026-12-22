# Spec: đăng nhập YouTube, chỉ để nghe 256 kbps

Trạng thái: **đã được người dùng duyệt** phạm vi dưới đây (#57, #97). Đã viết mã; **chưa chạy thử với tài khoản Premium thật hay trên Windows**.

## Phạm vi

- Đăng nhập và đăng xuất, chỉ để lấy luồng âm thanh 256 kbps của YouTube Premium (itag 774 Opus, 141 AAC).
- Tắt mặc định ("Chất lượng tối đa" trong Cài đặt).
- Không đọc playlist hay lượt thích, không ghi gì lên tài khoản, không gửi lịch sử nghe.

Ngoài phạm vi: đọc và đồng bộ Library, dán cookie thủ công (cách C), OAuth.

## Đăng nhập

Một cửa sổ WebView2 riêng mở trang đăng nhập của Google. Cửa sổ này:

- không có capability nào, nên trang trong đó không gọi được lệnh của Kumo (cũng không đọc được `kumo-cover`);
- có thư mục dữ liệu riêng và chạy InPrivate, nên WebView2 không ghi cookie ra đĩa (kể cả ở chế độ portable, khi thư mục WebView2 bị ép dùng chung).

Khi tới `music.youtube.com` và đã có phiên, Kumo lấy cookie của `youtube.com`, đóng cửa sổ và xoá thư mục.

## Bảo mật

- Cookie chỉ nằm trong `youtube-session.bin`, mã hoá bằng DPAPI. Không nằm trong `settings.json`, database, bản sao lưu hay log. Nơi không có DPAPI thì không đăng nhập được.
- Frontend chỉ biết "đã đăng nhập hay chưa".
- Cookie chỉ gửi trong request `/player` tới `https://music.youtube.com`, không theo redirect. Không gửi tới googlevideo, điện thoại điều khiển, thiết bị cast hay Jam.
- Thiết bị cast nhận URL ẩn danh, không nhận URL lấy bằng phiên đăng nhập.
- Đăng xuất xoá file phiên và thư mục của cửa sổ đăng nhập.

## Phát

Chỉ khi đã đăng nhập **và** bật Chất lượng tối đa: hỏi `/player` (client `WEB_REMIX`) kèm phiên, chọn 774 rồi 141, giải chữ ký và `n` bằng player script (QuickJS của `innertube-rs`), thử URL trước khi dùng. Cách làm theo ShadeTube.

Bất cứ lỗi nào cũng quay về luồng ẩn danh như cũ, và nhãn codec ghi "không Max" kèm lý do (phiên bị từ chối, bài hoặc tài khoản không có bản 256, lỗi khác). Phát lỗi rồi thử lại thì dùng luồng ẩn danh. `yt-dlp` không dùng cho phiên đăng nhập, vì nó đòi cookie ở file không mã hoá.

## Độ chắc chắn

Đã kiểm (tháng 12/2026, không đăng nhập): `/player` `WEB_REMIX` trả URL mã hoá; `innertube-rs` 0.14.1 giải ra chữ ký đúng dạng (DER) với player `e03ac44d`.

Chưa kiểm: `n` giải ra có đúng không (không tới được googlevideo từ máy phát triển); tài khoản Premium có nhận được 774/141 không; Google có cho đăng nhập trong WebView2 không. ShadeTube ghi nhận (tháng 12/2026) chạy được, không cần PO token, nhưng bằng bộ giải khác. [Hướng dẫn PO token của yt-dlp](https://github.com/yt-dlp/yt-dlp/wiki/PO-Token-Guide) nói thuê bao Premium không cần PO token cho luồng.

## Rủi ro

- Dùng API không chính thức với tài khoản thật có thể vi phạm điều khoản YouTube và làm tài khoản bị hạn chế.
- Google đổi player hoặc cách xác thực thì tính năng hỏng; nhạc vẫn phát ở chất lượng thường.
- Kumo không tự làm mới cookie; phiên hết hạn thì đăng nhập lại.
