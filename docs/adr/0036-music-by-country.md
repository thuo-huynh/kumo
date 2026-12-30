# Gợi ý nhạc theo nơi người dùng sống

**Status**: accepted

Trang chủ theo Spotify hiện nhạc Brazil cho một người sống ở Việt Nam, dù Kumo đã gửi múi giờ và ngôn ngữ của máy. Các mục này có vẻ đi theo quốc gia của tài khoản. Người dùng muốn nhạc họ hiểu được lời: nhạc trong nước và nhạc US-UK.

## Quyết định

- **Quốc gia nghe nhạc** là thiết lập đã có cho Podcast và Đài: theo Windows, đổi được ở đó và ở trang sắp lại Trang chủ.
- Trang chủ có thêm mục "Đang nghe nhiều ở…" cho quốc gia đó, Hoa Kỳ và Vương quốc Anh, ở cả hai Nguồn Trang chủ. Dữ liệu là Bảng xếp hạng của YouTube Music: playlist video rồi nghệ sĩ. Mỗi mục tắt và sắp lại được như mọi mục khác. Ở nguồn YouTube Music, quốc gia của người dùng không có mục riêng vì đã nằm trong trang Bảng xếp hạng.
- Yêu cầu Bảng xếp hạng kèm `formData.selectedValues` là mã quốc gia. Quốc gia YouTube Music không có thì nó trả bảng toàn cầu; Kumo nhận ra và bỏ mục đó.
- Khi tài khoản Spotify thuộc quốc gia khác, **Mục theo vùng** bị ẩn: mục có tên như Bảng xếp hạng hay Nghệ sĩ phổ biến, và mục chỉ gồm playlist của biên tập viên Spotify (`37i9dQZF1D…`). Mục có mix riêng (`37i9dQZF1E…`), nghe gần đây và "Giống…" luôn được giữ.
- Quốc gia của tài khoản được đọc từ tên bảng "50 bài hát hàng đầu tại…" trên chính Trang chủ Spotify và được nhớ đến khi đăng xuất. Chưa biết thì không ẩn gì.

## Hệ quả

- Thay hai điểm của [ADR-0035](0035-home-source.md): Bảng xếp hạng của YouTube Music chọn được quốc gia, và Trang chủ theo Spotify có thêm mục lấy từ YouTube Music. Mục của hai nguồn vẫn không bị trộn vào nhau.
- Cách nhận ra Mục theo vùng dựa vào tên và địa chỉ, chưa được thử với câu trả lời thật của Spotify. Mục chung nhưng không khớp thì vẫn hiện; mục hợp gu nhưng chỉ gồm playlist của biên tập viên thì bị ẩn.
- Bảng xếp hạng là của video, nên có lẫn video không phải bài hát phát hành.

## Đã cân nhắc

- Gửi `gl` hay múi giờ khác: không đổi được gì.
- Đọc quốc gia bằng một truy vấn khác của Spotify: thêm một API không chính thức có thể hỏng.
- Đoán ngôn ngữ người dùng hiểu từ Library: phức tạp, dễ sai hơn một lựa chọn quốc gia.
