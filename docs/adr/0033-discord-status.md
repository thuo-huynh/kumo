# Trạng thái Discord: một ứng dụng chung của Kumo, không đăng nhập

**Status**: accepted

Trước đây mỗi người dùng phải tự tạo một ứng dụng trên trang nhà phát triển của Discord rồi dán Application ID vào Kumo. Người dùng muốn bật là dùng được, và trạng thái trông giống Spotify trên Discord.

## Quyết định

- Application ID của ứng dụng "kumo" nằm sẵn trong mã nguồn. Khác với key Last.fm (ADR-0027), nó không đi kèm secret và ai xem trạng thái cũng đọc được, nên để trong repo công khai được. Ô nhập ID riêng bị bỏ.
- Kumo gửi bài đang nghe qua pipe của app Discord trên cùng máy. Discord biết đó là trạng thái của ai, nên không có đăng nhập và Kumo không giữ token nào.
- Mặc định tắt. Private session không gửi gì.
- Dưới tên người dùng là tên bài. Thẻ hồ sơ có ảnh bìa, tên bài, Artist, album, thanh thời gian, nút nghe trên YouTube Music và nút tải Kumo. Chỉ id YouTube có nút nghe (ADR-0019). Ảnh bìa không có địa chỉ HTTPS thì thay bằng logo Kumo.

## Đã cân nhắc

- Đăng nhập Discord bằng Social SDK: có thể không cần app Discord đang mở, nhưng phải kèm SDK, giữ token và thêm một bước cho phép.
- Giữ ô Application ID trong phần nâng cao: thêm một tuỳ chọn mà hầu như không ai cần.

## Hệ quả

- App Discord trên máy phải đang chạy; bản web không nhận được.
- Ứng dụng "kumo" bị xoá thì trạng thái của mọi người dùng ngừng hiện cho đến khi có bản Kumo mới.
- Tên hiện sau "Đang nghe" đổi được trên trang của Discord mà không cần phát hành lại Kumo.
