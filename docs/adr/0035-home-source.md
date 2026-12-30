# Nguồn Trang chủ: YouTube Music hoặc Spotify, không trộn

**Status**: accepted (#231), sửa một phần bởi [ADR-0036](0036-music-by-country.md)

Trang chủ của Kumo chỉ có vài mục, trong khi YouTube Music và Spotify đều có sẵn nhiều mục gợi ý. Người đã đăng nhập Spotify còn muốn thấy những mục Spotify làm riêng cho mình.

## Quyết định

- **Nguồn Trang chủ** là nơi các mục gợi ý được lấy: YouTube Music hoặc Spotify. Nó không đổi Catalog, tìm kiếm hay nguồn phát.
- Chưa chọn gì thì dùng Spotify khi đã đăng nhập, ngược lại là YouTube Music. Đã chọn thì giữ lựa chọn. Spotify hết phiên thì Trang chủ dùng YouTube Music, và lựa chọn vẫn được giữ cho lần đăng nhập sau.
- Hai nguồn không trộn mục. Mục Kumo tự làm (nghe gần đây, dành cho bạn) và kệ Library có ở cả hai. "Nghệ sĩ giống…", Nghe nhanh và Album mới chỉ có ở YouTube Music, vì mục của Spotify được giữ đúng thứ tự Spotify chọn.
- Nhãn trên thanh tiêu đề luôn nói nguồn đang dùng và tình trạng Spotify; menu của nó đổi nguồn, đồng bộ, đăng nhập và bật Private session.
- **YouTube Music** gồm ba trang ghép lại theo thứ tự Khám phá, trang chủ, Bảng xếp hạng; trùng tên thì giữ mục đầu, và chỉ báo lỗi khi cả ba đều lỗi. Kumo tự gửi yêu cầu cho ba trang này để kèm `hl`: `set_language` của `ytmusic-rs` 0.1.1 không có tác dụng. Các yêu cầu khác vẫn để tiếng Anh, vì bộ đọc có chỗ dựa vào chữ tiếng Anh.
- **Spotify** dùng truy vấn `home` của web player, đi qua đường đăng nhập và hash của ADR-0028, kèm múi giờ và ngôn ngữ. Bỏ podcast, sách nói, mục không tên và mục đã có trọn trong Library.
- Một playlist gợi ý mở được bằng địa chỉ của nó, chỉ đọc, và lưu được vào Library thành một bản chụp. Tên và nghệ sĩ của những bài chỉ mới hiện ra được nhớ trong `spotify_seen`, để tìm bài trên YouTube Music khi tới lượt phát.
- Trong cách sắp Trang chủ, mục Spotify được nhớ theo địa chỉ, mục YouTube Music theo tên, kệ Library theo khoá riêng. Vì vậy mỗi nguồn giữ chỗ của mình khi đổi qua lại, và kệ Library giữ chỗ khi đổi ngôn ngữ.
- Các trang đọc được của Spotify được lưu để hiện ngay lần sau, và bị xoá khi đăng xuất hoặc hết phiên.

## Hệ quả

- Kumo đọc thêm trang chủ và playlist của tài khoản Spotify, rộng hơn ADR-0028, nhưng vẫn không ghi gì lên tài khoản. Rủi ro của API không chính thức ở đó cũng áp dụng ở đây.
- Bảng xếp hạng của YouTube Music đi theo quốc gia đã chọn ([ADR-0036](0036-music-by-country.md)); gửi `gl` không đổi được, phải gửi `formData`.
- Đổi ngôn ngữ thì tên mục YouTube Music đổi theo, nên cách sắp của riêng các mục đó mất tác dụng.

## Đã cân nhắc

- Trộn cả hai nguồn vào một trang: nhiều mục hơn, nhưng không rõ mục nào từ đâu và hay trùng.
- MusicBrainz và ListenBrainz làm nguồn thứ ba như ShadeTube: ít nội dung, để sau.
