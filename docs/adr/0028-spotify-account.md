# Đăng nhập Spotify bằng phiên của web player, chỉ để đọc thư viện

**Status**: accepted (#136, #137)

Người dùng muốn đưa thư viện Spotify về Kumo mà không phải xin và chờ file zip. API chính thức không hợp: ở Development Mode mỗi Client ID chỉ cho 5 người dùng và chủ app phải có Premium. Kumo làm như ShadeTube 0.17: dùng cookie phiên `sp_dc` và API nội bộ của web player.

## Quyết định

- Đăng nhập trên trang của Spotify trong một cửa sổ InPrivate riêng, hoặc dán cookie. Chỉ giữ `sp_dc`, mã hoá bằng DPAPI, không vào log hay bản sao lưu, và chỉ gửi tới `open.spotify.com` và `api-partner.spotify.com`. Phiên được thử trước khi lưu.
- Chỉ đọc bài đã thích, playlist, album và nghệ sĩ; từ [ADR-0035](0035-home-source.md) đọc thêm trang chủ và playlist gợi ý. Không ghi gì lên tài khoản. Catalog và nguồn phát vẫn là YouTube Music.
- Đồng bộ tự chạy (người dùng yêu cầu ngày 23/12/2026): ngay sau khi đăng nhập, 20 giây sau khi mở Kumo và cứ 6 giờ một lần.
- Đồng bộ không tìm gì trên YouTube Music. Mọi thứ vào Library ngay với tên, ảnh bìa và địa chỉ của Spotify (`spotify:…`, ADR-0019), theo thứ tự của Spotify, và hiện trên Trang chủ. ShadeTube 0.17 cũng làm vậy; khác ở chỗ Kumo lưu xuống đĩa nên mất mạng vẫn thấy.
- Bản trong Catalog chỉ được tìm khi cần: phát bài (và chuẩn bị bài kế tiếp trong Queue), mở album hay nghệ sĩ, tải offline, xuất M3U8, hoặc mở radio, credits, "Sai bài?" từ menu. Bản khớp nhất được dùng luôn, không hỏi, và được nhớ theo URI trong `spotify_matches`.
- Tìm được thì id của Catalog thay địa chỉ Spotify ở mọi nơi trong một giao dịch: playlist (giữ nguyên vị trí), lịch sử, tải offline, chặn, lyrics. Nhờ vậy radio, gợi ý, Jam dùng được bài đó như mọi bài khác. Queue đang mở được giao diện thay tương ứng; địa chỉ cũ vẫn phát được qua bảng `sources`.
- Bài YouTube Music không có vẫn nằm trong danh sách. Bấm phát thì Kumo báo và sang bài kế tiếp.
- Thứ đã đưa vào được ghi trong `spotify_placed`, nên bài hay playlist người dùng xoá khỏi Kumo không bị thêm lại.
- Với thư viện của chính người dùng thì chỉ thêm: bài bị xoá bên Spotify vẫn còn trong Kumo. Playlist của người khác thì theo đúng bản của họ, nhưng chỉ bỏ những bài do đồng bộ đưa vào, và chỉ khi đã đọc đủ playlist.
- Mỗi truy vấn được gọi bằng hash. Hash bị thu hồi thì Kumo đọc hash mới từ script của web player.
- Mã một lần (TOTP) ký yêu cầu token dùng secret có sẵn trong Kumo. Chỉ khi Spotify từ chối, Kumo mới tải danh sách secret công khai trên GitHub Gist; yêu cầu đó không kèm gì của người dùng.

## Hệ quả

- Spotify đổi API là có thể hỏng mà không báo trước, có thể trái điều khoản của họ. ShadeTube đã bỏ cách này từ 0.18. Import bằng zip vẫn được giữ làm đường không phụ thuộc vào nó.
- `sp_dc` mở được cả tài khoản, nên giao diện nhắc người dùng không gửi cho ai.
- Cần Windows, vì chỉ ở đó có DPAPI.
