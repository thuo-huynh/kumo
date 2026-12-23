# Đăng nhập Spotify bằng phiên của web player, chỉ để đọc thư viện

**Status**: accepted (#136)

Người dùng muốn đưa thư viện Spotify về Kumo mà không phải xin và chờ file zip. API chính thức không hợp: ở Development Mode mỗi Client ID chỉ cho 5 người dùng và chủ app phải có Premium. Kumo làm như ShadeTube 0.17: dùng cookie phiên `sp_dc` và API nội bộ của web player.

## Quyết định

- Đăng nhập trên trang của Spotify trong một cửa sổ InPrivate riêng, hoặc dán cookie. Chỉ giữ `sp_dc`, mã hoá bằng DPAPI, không vào log hay bản sao lưu, và chỉ gửi tới `open.spotify.com` và `api-partner.spotify.com`. Phiên được thử trước khi lưu.
- Chỉ đọc bài đã thích, playlist, album và nghệ sĩ. Không ghi gì lên tài khoản. Catalog và nguồn phát vẫn là YouTube Music.
- Kết quả đi qua import có sẵn (nhiều danh sách, người dùng xem lại trước khi lưu). Bài đã khớp được nhớ theo URI trong `spotify_matches`, nên lần sau chỉ tìm bài mới.
- Đồng bộ một chiều và chỉ thêm: bài bị xoá bên Spotify không bị xoá trong Kumo.
- Playlist của người khác được liệt kê nhưng không chọn sẵn.
- Mỗi truy vấn được gọi bằng hash. Hash bị thu hồi thì Kumo đọc hash mới từ script của web player.
- Mã một lần (TOTP) ký yêu cầu token dùng secret có sẵn trong Kumo. Chỉ khi Spotify từ chối, Kumo mới tải danh sách secret công khai trên GitHub Gist; yêu cầu đó không kèm gì của người dùng.

## Hệ quả

- Spotify đổi API là có thể hỏng mà không báo trước, có thể trái điều khoản của họ. ShadeTube đã bỏ cách này từ 0.18. Import bằng zip vẫn được giữ làm đường không phụ thuộc vào nó.
- `sp_dc` mở được cả tài khoản, nên giao diện nhắc người dùng không gửi cho ai.
- Cần Windows, vì chỉ ở đó có DPAPI.
