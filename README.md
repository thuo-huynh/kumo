<p align="center"><img src="src-tauri/icons/128x128@2x.png" width="112" alt="Logo Kumo"></p>

<h1 align="center">Kumo</h1>

<p align="center">Trình phát nhạc cho Windows: nghe YouTube Music không cần tài khoản, thư viện nằm trên máy bạn.</p>

<p align="center"><a href="https://github.com/thuo-huynh/kumo/releases/latest"><b>Tải bản mới nhất</b></a></p>

![Trang chủ của Kumo với theme Volt](docs/screenshots/home-volt.jpg)

| Đang phát, lời chạy theo nhạc | Trang album, theme Giấy |
|---|---|
| ![Màn hình đang phát](docs/screenshots/now-playing.jpg) | ![Trang album với theme Giấy](docs/screenshots/album-paper.jpg) |
| **Visualizer toàn màn hình** | **Về bài hát này: câu chuyện, sample, cover, remix** |
| ![Visualizer kiểu cực quang](docs/screenshots/visualizer.jpg) | ![Hộp Về bài hát này](docs/screenshots/about-song.jpg) |
| **Dành cho bạn: danh sách ghép theo gu** | **Thống kê nghe, ngay trên máy** |
| ![Trang Dành cho bạn với theme Hoàng hôn](docs/screenshots/made-for-you.jpg) | ![Trang thống kê nghe](docs/screenshots/stats.jpg) |
| **Podcast có lời thoại và chapter** | **Blend: ghép gu của hai người** |
| ![Trang một tập podcast với theme Mây đêm](docs/screenshots/podcast.jpg) | ![Trang Blend](docs/screenshots/blend-volt.jpg) |
| **Equalizer và âm thanh** | **12 theme, tự tạo thêm được** |
| ![Cài đặt âm thanh với equalizer](docs/screenshots/equalizer.jpg) | ![Cài đặt giao diện với theme Tử đằng](docs/screenshots/themes.jpg) |

Bài hát, nghệ sĩ, podcast và số liệu trong ảnh là dữ liệu mẫu.

## Cài đặt

Cần Windows 10 hoặc 11, 64-bit. Vào [Releases](https://github.com/thuo-huynh/kumo/releases/latest) và chọn một bản:

- **Bộ cài** (`…-setup.exe`): không cần quyền admin, tự báo khi có bản mới.
- **Portable** (`…-portable.zip`): giải nén rồi chạy `Kumo.exe`. Dữ liệu nằm trong thư mục `data` bên cạnh. Không tự cập nhật.

Kumo chưa có chứng chỉ ký mã của Windows, nên SmartScreen có thể chặn lần mở đầu. Bấm **More info**, rồi **Run anyway**.

## Tính năng

### Mới trong 0.3.0

- **Nghe thử**: giữ chuột lên một bài hoặc bìa để nghe 20 giây; nhả ra thì nhạc đang phát chạy tiếp đúng chỗ.
- **Về bài hát này**: mô tả từ Genius, cùng các bài sample, cover, remix và bản live.
- **Discord** hiện bài đang nghe với bìa và thanh thời gian, chỉ cần bật trong Cài đặt. Bạn bè có thể vào Jam ngay từ đó nếu bạn cho phép.
- **Link mời Jam** mở thẳng Kumo, và lượt nghe có thể gửi vào lịch sử YouTube Music.

### Nghe nhạc

- Tìm bài hát, album, playlist, nghệ sĩ; duyệt theo thể loại và tâm trạng; dán link YouTube để mở.
- Tối đa 10 hàng đợi, mỗi hàng đợi nhớ vị trí riêng. Radio theo bài, nghệ sĩ hoặc thể loại; tự phát tiếp bài tương tự khi hết hàng đợi.
- Xem video, bỏ qua đoạn quảng cáo bằng SponsorBlock, đổi nguồn khi Kumo phát nhầm bài.
- Nhận diện bài đang phát quanh bạn hoặc trên máy.

### Lời bài hát

- Chạy theo từng dòng hoặc từng chữ, karaoke toàn màn hình, phiên âm tiếng Nhật, Hàn và Cyrillic.
- Chọn bản lời khác, tự canh thời gian, dùng file `.lrc`, tạo ảnh chia sẻ từ vài câu hát.

### Podcast, sách nói, radio và file trên máy

- Podcast có chapter, và có lời thoại nếu feed hoặc YouTube có phụ đề. Cắt khoảng lặng, làm rõ giọng nói (engine Native).
- Sách nói miễn phí từ LibriVox, nhớ chỗ đang nghe. Đài radio internet trên khắp thế giới.
- Podcast và đài phổ biến ở nước bạn, sách nói nghe nhiều nhất và mới thêm theo ngôn ngữ.
- File MP3, FLAC, M4A và WAV trên máy: duyệt theo thư mục, album, nghệ sĩ, sửa tag và bìa.

### Thư viện

- Bài đã thích, playlist, album, nghệ sĩ, và playlist theo luật tự cập nhật.
- Tải về nghe offline; playlist được giữ offline tự tải thêm bài mới.
- Lấy thư viện từ Spotify; nhập playlist từ M3U, XSPF, CSV hoặc link YouTube; xuất ra M3U8, CSV, XSPF, JSON.
- Sao lưu và khôi phục toàn bộ dữ liệu.

### Hiểu gu của bạn, ngay trên máy

- Trang chủ theo YouTube Music, hoặc theo Spotify khi bạn đăng nhập; đổi ngay trên thanh tiêu đề.
- Bảng xếp hạng nhạc của nước bạn sống, cùng Mỹ và Anh, ngay trên Trang chủ.
- Danh sách theo buổi trong ngày, daily mix, bài thích đã lâu không nghe, khám phá bài mới.
- Thống kê nghe, giờ hay nghe, lịch sử từng ngày, nhìn lại năm. Nhập được lịch sử từ Spotify, Last.fm và ListenBrainz.
- Chặn bài hoặc nghệ sĩ, tạm ẩn một bài 30 ngày, phiên riêng tư không ghi lịch sử.

### Nghe chung và nhiều thiết bị

- **Jam**: nghe cùng lúc với bạn bè qua link mời, mã hoá đầu cuối, không cần tài khoản.
- **Blend**: ghép gu của hai người thành một playlist, trong Jam hoặc bằng file.
- Dùng điện thoại cùng Wi-Fi làm remote, hoặc phát nhạc ngay trên điện thoại. Cast ra loa và TV qua Chromecast, DLNA, Sonos.
- Gửi lượt nghe lên Last.fm và ListenBrainz.

### Âm thanh

Phần này cần engine Native, là engine mặc định.

- Equalizer 10 dải, crossfade, phát liền mạch, AutoMix khớp nhịp, âm lượng đều giữa các bài.
- Chỉnh theo tai nghe (AutoEq), crossfeed, chọn thiết bị đầu ra, WASAPI exclusive.
- Visualizer toàn màn hình: phổ, vòng, sóng, cực quang.

### Giao diện

- 12 theme, tự tạo theme, màu theo bìa, ánh nền chuyển động, chỉnh cỡ giao diện.
- Mini player ba cỡ, bảng lệnh `Ctrl+K`, phím tắt đổi được, phím media và nút trên taskbar.
- Tiếng Việt và tiếng Anh.

Danh sách đầy đủ, kể cả phần chưa làm: [`docs/FEATURES.md`](docs/FEATURES.md).

## Nên biết trước khi dùng

- **Engine âm thanh**: mặc định là **Native**. Nếu nhạc lỗi hoặc không ra tiếng, chọn WebView2 trong Cài đặt. Máy đã dùng 0.1.0 giữ engine đang chọn.
- **Hiệu ứng chuyển động** tốn khoảng 30 đến 60% một nhân CPU khi đang phát. Muốn nhẹ máy, chọn ánh nền Đứng yên, thanh tua thẳng và tắt viền sáng trong Cài đặt: còn khoảng 5%.
- **Chưa thử với thiết bị, dịch vụ hoặc tài khoản thật**: vào Jam từ Discord, gửi lịch sử YouTube Music, mô tả từ Genius, cast, WASAPI exclusive, 256 kbps bằng tài khoản Premium, nhập file zip của Spotify, ẩn mục theo vùng trên Trang chủ Spotify, danh sách sách nói từ archive.org.
- **YouTube Music**: Kumo dùng API không chính thức, nên có thể hỏng khi YouTube thay đổi. Nếu có `yt-dlp` trong PATH, Kumo dùng nó làm đường dự phòng.

## Dữ liệu và quyền riêng tư

Kumo không có tài khoản riêng và không gửi thống kê sử dụng. Thư viện, lịch sử nghe và cài đặt nằm ở `%LOCALAPPDATA%\Kumo`.

Để hoạt động, Kumo gọi thẳng tới YouTube Music và các dịch vụ của tính năng bạn dùng, ví dụ LRCLIB cho lời bài hát hay Apple cho danh mục podcast, radio-browser.info cho đài, LibriVox và archive.org cho sách nói, và Genius, MusicBrainz khi bạn mở “Về bài hát này”. Đăng nhập YouTube Music, Spotify, Last.fm và ListenBrainz là tuỳ chọn.

## Phím tắt chính

| Phím | Việc |
|---|---|
| `Ctrl+K` | Tìm lệnh, bài hát, trang |
| `Space` | Phát / dừng |
| `Ctrl+→` / `Ctrl+←` | Bài sau / bài trước |
| `N` / `Q` | Màn hình đang phát / hàng đợi |
| `P` | Nghe thử bài đang trỏ tới |
| `Ctrl+M` | Mini player |

## Tự build

Cần Node.js LTS, Rust 1.89 trở lên và Visual Studio Build Tools (kèm C++ và CMake).

```powershell
npm install
npm run tauri dev
```

Build bộ cài và phát hành: [`docs/RELEASE.md`](docs/RELEASE.md). Kumo viết bằng Rust (Tauri 2) và React; quyết định kiến trúc ở [`docs/adr/`](docs/adr/), thuật ngữ ở [`GLOSSARY.md`](GLOSSARY.md).

## Đóng góp

Báo lỗi, đề xuất tính năng hoặc gửi code: xem [`CONTRIBUTING.md`](CONTRIBUTING.md) (English included). Lỗi bảo mật thì báo riêng tư theo [`SECURITY.md`](SECURITY.md).

## License

Mã nguồn Kumo theo giấy phép [MIT](LICENSE).

Kumo lấy cảm hứng và dùng lại một số thành phần của [ShadeTube](https://github.com/shadesofdeath/ShadeTube); các phần đó theo BSD-4-Clause. This product includes software developed by shadesofdeath. Các thành phần khác: [`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md).

Kumo là dự án độc lập, không liên kết với Google, YouTube hay Spotify. Bạn tự chịu trách nhiệm tuân thủ điều khoản của các dịch vụ mình dùng.
