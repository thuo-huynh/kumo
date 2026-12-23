# Scrobble: một hàng đợi cho nhiều dịch vụ, key Last.fm là của người dùng

**Status**: accepted (#114, #115)

## Quyết định

- Lượt nghe đủ điều kiện nằm trong bảng `scrobbles`, mỗi dịch vụ một dòng riêng theo khoá (`service`, `started_at`, `video_id`). Dịch vụ này lỗi không giữ dịch vụ kia lại.
- Dữ liệu chờ gửi ở dạng của ListenBrainz; Last.fm đọc lại thành tên tham số của mình.
- Không nhúng API key Last.fm: repo công khai, và secret trong app desktop không giữ kín được. Người dùng dán key và secret của họ.
- Đăng nhập Last.fm bằng luồng desktop: Kumo xin token, mở trang cho phép trong trình duyệt, rồi đổi token lấy session khi người dùng quay lại bấm xác nhận.
- Key, secret, session và token được mã hoá bằng DPAPI, không vào bản sao lưu hay log.
- Chỉ thứ được ghi vào lịch sử nghe mới được xếp hàng, nên Private session, podcast, audiobook và Station không gửi gì. Last.fm không nhận bài từ 30 giây trở xuống.
- Mã lỗi Last.fm: 4, 9, 10, 13, 14, 26 là phải kết nối lại; 6, 7 là bỏ lượt nghe đó; còn lại thử lại sau.
