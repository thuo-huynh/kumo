<p align="center"><img src="src-tauri/icons/128x128@2x.png" width="112" alt="Logo Kumo"></p>

<h1 align="center">Kumo</h1>

<p align="center">Trình phát nhạc cho Windows: nghe YouTube Music không cần tài khoản, thư viện nằm trên máy bạn.</p>

<p align="center"><a href="https://github.com/thuo-huynh/kumo/releases/latest"><b>Tải bản mới nhất</b></a></p>

![Trang chủ của Kumo với theme Volt](docs/screenshots/home-volt.jpg)

| Đang phát, lời chạy theo nhạc | Trang album, theme Giấy |
|---|---|
| ![Màn hình đang phát](docs/screenshots/now-playing.jpg) | ![Trang album với theme Giấy](docs/screenshots/album-paper.jpg) |

Bài hát, nghệ sĩ và bìa trong ảnh là dữ liệu mẫu.

## Cài đặt

Cần Windows 10 hoặc 11, 64-bit. Vào [Releases](https://github.com/thuo-huynh/kumo/releases/latest) và chọn một bản:

- **Bộ cài** (`…-setup.exe`): không cần quyền admin, tự báo khi có bản mới.
- **Portable** (`…-portable.zip`): giải nén rồi chạy `Kumo.exe`. Dữ liệu nằm trong thư mục `data` bên cạnh. Không tự cập nhật.

Kumo chưa có chứng chỉ ký mã của Windows, nên SmartScreen có thể chặn lần mở đầu. Bấm **More info**, rồi **Run anyway**.

## Tính năng

- **Nghe nhạc**: tìm bài hát, album, playlist, nghệ sĩ; nhiều hàng đợi, radio theo bài, video, bỏ qua đoạn quảng cáo bằng SponsorBlock.
- **Lời bài hát**: chạy theo từng dòng hoặc từng chữ, karaoke toàn màn hình, phiên âm tiếng Nhật, Hàn và Cyrillic.
- **Podcast, sách nói, radio internet** và file nhạc có sẵn trên máy. Podcast có lời thoại nếu feed hoặc YouTube có phụ đề.
- **Thư viện**: bài đã thích, playlist, playlist theo luật, tải về nghe offline, nhập và xuất playlist, lấy thư viện từ Spotify.
- **Hiểu gu của bạn, ngay trên máy**: thống kê nghe, nhìn lại năm, danh sách theo buổi trong ngày.
- **Nghe chung và điều khiển từ xa**: Jam với bạn bè, Blend ghép gu của hai người thành một playlist (trong Jam hoặc bằng file), dùng điện thoại cùng Wi-Fi làm remote, cast ra loa và TV.
- **Âm thanh**: equalizer, crossfade, AutoMix, chỉnh theo tai nghe, WASAPI exclusive. Phần lớn cần engine Native (xem dưới).
- **Giao diện**: 12 theme, tự tạo theme, màu theo bìa, mini player ba cỡ, phím tắt đổi được, tiếng Việt và tiếng Anh.

Danh sách đầy đủ: [`docs/FEATURES.md`](docs/FEATURES.md).

## Nên biết trước khi dùng

- **Engine âm thanh**: mặc định là **Native**, cần cho equalizer, crossfade, AutoMix, visualizer và WASAPI exclusive. Nếu nhạc lỗi hoặc không ra tiếng, chọn WebView2 trong Cài đặt. Bản 0.1.0 vẫn mặc định WebView2.
- **Chưa thử với thiết bị hoặc tài khoản thật**: cast, WASAPI exclusive, 256 kbps bằng tài khoản Premium, nhập file zip của Spotify.
- **YouTube Music**: Kumo dùng API không chính thức, nên có thể hỏng khi YouTube thay đổi. Nếu có `yt-dlp` trong PATH, Kumo dùng nó làm đường dự phòng.

## Dữ liệu và quyền riêng tư

Kumo không có tài khoản riêng và không gửi thống kê sử dụng. Thư viện, lịch sử nghe và cài đặt nằm ở `%LOCALAPPDATA%\Kumo`.

Để hoạt động, Kumo gọi thẳng tới YouTube Music và các dịch vụ của tính năng bạn dùng, ví dụ LRCLIB cho lời bài hát hay Apple cho danh mục podcast, và Genius, MusicBrainz khi bạn mở “Về bài hát này”. Đăng nhập YouTube Music, Spotify, Last.fm và ListenBrainz là tuỳ chọn.

## Phím tắt chính

| Phím | Việc |
|---|---|
| `Ctrl+K` | Tìm lệnh, bài hát, trang |
| `Space` | Phát / dừng |
| `Ctrl+→` / `Ctrl+←` | Bài sau / bài trước |
| `N` / `Q` | Màn hình đang phát / hàng đợi |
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
