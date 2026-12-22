# Spec (bản nháp): đăng nhập YouTube Music

Trạng thái: **chờ người dùng duyệt** (issue #57). Chưa viết mã.

## Vấn đề

Kumo đang đọc Catalog không đăng nhập, nên không có lịch sử nghe, lượt thích và playlist của tài khoản YouTube Music.

## Phạm vi đề xuất

1. Đăng nhập và đăng xuất.
2. Đọc: playlist và lượt thích của tài khoản, hiện tách khỏi Library cục bộ.
3. Ghi (bật riêng, mặc định tắt): thích / bỏ thích, lịch sử nghe.

Library cục bộ không bao giờ bị tài khoản ghi đè. Private session không ghi lịch sử.

## Cách đăng nhập

| Cách | Ưu | Nhược |
|---|---|---|
| **A. Cửa sổ WebView2 riêng mở music.youtube.com, Kumo giữ cookie (đề xuất)** | Người dùng đăng nhập trên trang của Google; không cần đăng ký gì | Cookie có quyền rộng trên tài khoản; Google có thể chặn đăng nhập trong webview nhúng (chưa thử) |
| B. OAuth device code | Quyền hẹp hơn, thu hồi được | Cần tự tạo client Google; nhiều báo cáo lỗi 400 khi dùng token OAuth với API nội bộ ([ytmusicapi #682](https://github.com/sigma67/ytmusicapi/discussions/682)) |
| C. Người dùng tự dán header từ trình duyệt | Dễ làm (`ytmusic-rs` đã đọc được) | Khó dùng, dễ lộ cookie |

Bước đầu tiên là spike cách A: đăng nhập được không, `ytmusic-rs` đọc được playlist không, phiên sống bao lâu.

## Bảo mật

- Cookie chỉ lưu bằng Windows Credential Manager hoặc DPAPI; không nằm trong `settings.json`, database, bản sao lưu, log hay crash report.
- Cửa sổ đăng nhập không có IPC của Kumo (không capability nào), dùng thư mục dữ liệu WebView2 riêng.
- Frontend không bao giờ nhận cookie; mọi request có đăng nhập đi từ Rust.
- Đăng xuất xoá cookie đã lưu và thư mục dữ liệu của cửa sổ đăng nhập.
- Cookie chỉ gửi tới `*.youtube.com`.

## Rủi ro

- Dùng API nội bộ với tài khoản thật có thể vi phạm điều khoản YouTube và làm tài khoản bị hạn chế.
- Google đổi cách xác thực thì tính năng hỏng mà không báo trước.

## Cần người dùng quyết

1. Chọn cách đăng nhập (đề xuất A, sau spike).
2. Có ghi ngược lên tài khoản không, hay chỉ đọc (đề xuất: chỉ đọc ở bản đầu).
3. Chấp nhận rủi ro tài khoản ở trên không.
