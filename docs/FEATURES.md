# Danh mục tính năng Kumo (đối chiếu ShadeTube)

Bảng đối chiếu toàn bộ tính năng của ShadeTube (`README.md` + `docs/DEVELOPMENT.md` §3.1–3.97) với lộ trình Kumo.
Cột **Kumo** ghi mốc dự kiến:

- **M1** — phạm vi đã chốt, đang xây (xem `README.md`).
- **M2** — trải nghiệm nghe & giao diện: lyrics, Now Playing, mini player, theme studio, phím tắt, cá nhân hoá.
- **M3** — âm thanh nâng cao & thông minh: engine Rust native, EQ/crossfade/AutoMix, radio, thống kê, Blend, remote, cast, visualizer.
- **M4** — nội dung mở rộng: tải offline, local files, podcast, audiobook, video, nhập từ dịch vụ khác, scrobble.
- **M5** — giao diện mới toàn app (ADR-0029), kèm Lịch sử nghe, Duyệt thể loại và vài tính năng nhỏ.
- **Sau** — nền tảng khác (Linux, macOS, Android) và tính năng phụ.
- **Không làm** — không nằm trong kế hoạch.

## Catalog & khám phá

| Tính năng ShadeTube | Kumo | Ghi chú |
|---|---|---|
| Catalog YouTube Music (search, album, artist, playlist, home, moods) | **M1** | Ẩn danh, không cần tài khoản |
| Catalog MusicBrainz (thay thế / chuyển trong Settings) | **Sau** | |
| Search: top result + songs / albums / artists / playlists, cập nhật khi gõ | **M1** | |
| Search kinds (chọn loại kết quả, xem tất cả) | **M2** | |
| Duyệt theo thể loại và tâm trạng, tìm gần đây lưu trên máy | **M5** | Private session không ghi |
| Trang Artist: top songs, album, single, toàn bộ đĩa nhạc | **M1** | Đĩa nhạc đầy đủ để M2 |
| Trang Search, trang Album, Catalog playlist | **M1** | |
| Dán link YouTube / YouTube Music / MusicBrainz (Ctrl+V) để mở hoặc phát | **M2** | |
| Trang chủ (Home feed), ẩn/hiện & sắp xếp shelf, ghim album/playlist/artist | **M1** feed / **M2** tuỳ biến | |
| Trang chủ gồm Khám phá và Bảng xếp hạng, tên mục theo ngôn ngữ, nghe gần đây, dành cho bạn, nghệ sĩ tương tự (#232 đến #235) | **0.3.2** | |
| Trang chủ theo Spotify, menu nguồn trên thanh tiêu đề, mở và lưu playlist gợi ý của Spotify (#236 đến #238) | **0.3.2** | ADR-0035 |
| Bảng xếp hạng theo nơi người dùng sống cùng Hoa Kỳ và Vương quốc Anh; ẩn mục theo vùng của Spotify khi tài khoản thuộc nước khác | **Sau 0.3.2** | ADR-0036 |
| Phát hiện bài sai (Wrong match?), đổi nguồn YouTube, nhớ lựa chọn | **M2** | M5 thêm ô tìm tự do, tìm cả video và dán link (#134) |
| Song credits (performer, writer, producer, label) | **M2** | |
| Upcoming releases (album sắp phát hành, đếm ngược) | **M2** | Tắt mặc định trên Trang chủ từ M5, vì phải gửi tên nghệ sĩ ra ngoài |
| About the song (Genius, sample / cover / remix) | **0.3.0** | Quan hệ giữa các bài lấy từ MusicBrainz khi Genius không có (#219) |
| Song preview (giữ chuột nghe 20 giây) | **0.3.0** | Luôn phát qua WebView2, ra thiết bị mặc định của Windows, không qua EQ (#218) |
| Lịch sử nghe YouTube Music | **M2** | Cần đăng nhập YouTube Music |
| Đăng nhập YouTube Music (lịch sử, like, playlist đồng bộ) | **M2** | Có luồng 256 kbps, và gửi lượt nghe vào lịch sử (#220). Like và playlist chưa có |
| Backup audio source (Piped / Invidious / SoundCloud khi YouTube lỗi) | **M2** | M1 đã có fallback yt-dlp |

## Phát nhạc & hàng đợi

| Tính năng ShadeTube | Kumo | Ghi chú |
|---|---|---|
| Stream audio, play / pause, seek, volume, next / prev | **M1** | WebView2 `<audio>` sau interface `AudioEngine` |
| Queue: Play next, Add to queue, sửa thứ tự, xoá, xem hàng đợi | **M1** | |
| Shuffle (giữ thứ tự gốc), Repeat off / all / one | **M1** | |
| Nhiều queue (tối đa 10, mỗi queue có vị trí / shuffle / repeat riêng) | **M3** | |
| Song preview: giữ chuột 20 giây, nhả ra phát tiếp đúng chỗ cũ | **M2** | |
| Song-change notification | **M2** | |
| Phát lại bài lỗi, tự chuyển bài kế tiếp | **M1** | |
| Radio & autoplay khi hết queue | **M3** | |
| Radio builder (tối đa 5 artist / bài / thể loại / mood, thanh trượt quen↔khám phá) | **M3** | |
| Smart shuffle & Enhance (trộn bài phù hợp vào queue / playlist) | **M3** | |
| Học gợi ý (taste model trên máy: bài nghe hết, skip, like, block, giờ nghe) | **M3** | |
| Blocklist (chặn bài / artist khỏi gợi ý tự động) | **M2** | |
| Snooze bài 30 ngày | **M2** | |
| Private session (không ghi lịch sử, thống kê, scrobble) | **M2** | |
| Bộ lọc nội dung & thể loại (ẩn nhạc AI, bỏ qua explicit, lọc `genre:rock`) | **M2** | Chỉ có explicit; lọc nhạc AI và `genre:` bỏ vì không có nguồn đáng tin (ADR-0014) |

## Thư viện local

| Tính năng ShadeTube | Kumo | Ghi chú |
|---|---|---|
| Liked Songs | **M1** | |
| Library playlist (tạo, đổi tên, xoá, thêm / xoá / sắp xếp bài) | **M1** | |
| Saved album, Followed artist | **M1** | |
| Library dạng lưới / danh sách, sắp xếp (gần đây, mới thêm, A→Z, người tạo) | **M2** | M1 dạng danh sách + lưới cơ bản |
| Bộ lọc nhanh trong Library | **M2** | |
| Kéo thả bài vào playlist / Liked Songs / queue | **M2** | |
| Rule-based playlist ("đã thích, nghe < 10 lần, 150–175 BPM") | **M3** | |
| Smart lists / Made for you (daylist, daily mix, favourites tháng, khám phá, forgotten likes, best all-time / năm) | **M3** | |
| Nhiều playlist trong sidebar, sidebar co giãn / thu thành icon rail | **M2** | |

## Lyrics

| Tính năng ShadeTube | Kumo | Ghi chú |
|---|---|---|
| Synced lyrics từ LRCLIB hoặc file `.lrc`, bấm dòng để nhảy, nudge timing | **M2** | |
| Full-screen karaoke (tô từng dòng theo nhịp) | **M2** | |
| Lyrics picker (chọn kết quả khác, tải file, tắt cho bài đó) | **M2** | |
| Share card (vài dòng lyrics + bìa) | **M2** | |
| Word-by-word lyrics (Apple Music, KuGou, NetEase, LRCLIB; duet, bè; thứ tự nguồn) | **M4** | |
| Lyrics từ YouTube Music khi LRCLIB không có lời đồng bộ | **M5** | |
| Lyrics của bài hát cho music video của nó, tự canh theo tiếng | **M5** | |
| Romanization (Nhật, Hàn, Cyrillic) | **M4** | |
| Lyrics tools: tự canh thời gian bằng cách gõ nhịp, gửi LRCLIB, tìm bài từ câu hát | **M4** | |

## Âm thanh nâng cao

| Tính năng ShadeTube | Kumo | Ghi chú |
|---|---|---|
| Engine audio Rust native (thay WebView2) | **M3** | cpal + symphonia (dự kiến), sau cùng interface `AudioEngine` |
| Equalizer 10 dải + preset | **M3** | |
| Crossfade thông minh, album gapless, bỏ khoảng lặng cuối bài | **M3** | |
| Volume normalization | **M3** | M5 thêm 4 mức: -19, -14, -11 và -7 LUFS (#133) |
| Playback speed không đổi cao độ | **M3** | |
| Chọn thiết bị đầu ra | **M3** | |
| Opus / Vorbis decoder riêng | **M3** | |
| WASAPI exclusive (theo sample rate gốc của bài) | **M3** | |
| Max quality (YouTube Premium 256 kbps) | **M3** | Đăng nhập chỉ để phát; chưa thử với tài khoản Premium thật ([spec](specs/youtube-signin.md)) |
| Badge codec + bitrate trên player bar | **M3** | |
| AutoMix (khớp beat / bar / phrase, bassline swap) | **M3** | |
| Headphone correction (AutoEq, import ParametricEQ / Equalizer APO, profile theo thiết bị) | **M3** | |
| Headphone crossfeed | **M3** | |
| BPM (đọc tag hoặc đo trên máy) | **M3** | |
| Musical key (Camelot / tên) & Smart reorder | **M3** | |
| Visualizer full-screen (spectrum, ring, wave, aurora) | **M3** | |
| SponsorBlock (bỏ qua intro / sponsor / self-promo) | **M2** | |
| Tự dừng khi rút tai nghe / Bluetooth, giảm âm lượng khi có cuộc gọi | **M2** | |

## Thống kê & chia sẻ

| Tính năng ShadeTube | Kumo | Ghi chú |
|---|---|---|
| Listening stats (7 ngày, 30 ngày, tất cả; top bài / artist / album) | **M3** | |
| Year in review (Wrapped) + share card | **M3** | |
| Heatmap giờ nghe | **M3** | |
| Lịch sử nghe trên máy: theo ngày, lọc theo nguồn, tìm | **M5** | |
| Artist world map + country charts | **Sau** | |
| Import lịch sử nghe (Spotify, Last.fm, ListenBrainz) | **M4** | |

## Nội dung mở rộng

| Tính năng ShadeTube | Kumo | Ghi chú |
|---|---|---|
| Tải offline (file gốc, không re-encode), Liked / playlist / album giữ offline tự đồng bộ | **M4** | |
| Song cache (bài đã nghe giữ trong cache giới hạn dung lượng) | **M4** | |
| Local files (MP3, FLAC, M4A/ALAC, AAC, WAV, WMA), duyệt theo thư mục, sửa tag & bìa | **M4** | |
| Podcasts (Apple directory, RSS, subscribe, episode, show notes, tải offline) | **M4** | |
| Podcast phổ biến theo quốc gia (bảng xếp hạng Apple) (#239) | **0.3.2** | |
| Audiobooks (LibriVox, theo ngôn ngữ / thể loại, chapter, nghe tiếp, tải offline) | **M4** | |
| Sách nói nghe nhiều nhất và mới thêm, theo ngôn ngữ (archive.org) (#241) | **0.3.2** | |
| Chapter & transcript podcast, speaker name, Trim silence, Voice boost | **M4** | Feed không có transcript thì lấy phụ đề của cùng tập trên YouTube (ADR-0030) |
| Internet radio (radio-browser.info, yêu thích, bài đang phát) | **M4** | |
| Đài phổ biến theo quốc gia, được bình chọn nhiều, nút thể loại (#240) | **0.3.2** | |
| Video mode (Now Playing, cửa sổ always-on-top, đồng bộ với audio) | **M4** | |
| Official music video cho bài audio-only | **M4** | |
| Nhận diện bài hát (nghe vài giây từ máy / phòng thu) | **M4** | |

## Nhập / xuất & đồng bộ

| Tính năng ShadeTube | Kumo | Ghi chú |
|---|---|---|
| Đăng nhập Spotify, đồng bộ liked, playlist, album, artist về Library và Trang chủ, tìm bài khi phát (#136, #137) | **M4** | |
| Import Spotify (my_spotify_data.zip: liked, playlist, album, artist) | **M4** | |
| Import Deezer / Apple Music / TIDAL | **M4** | |
| Xuất playlist / Liked / album / queue ra M3U8, CSV, XSPF, JSON | **M4** | |
| Nhập M3U, XSPF, CSV (Exportify / TuneMyMusic / Soundiiz), link playlist YouTube | **M4** | |
| Scrobble Last.fm, ListenBrainz; Discord "Listening to" | **M4** | Host một Jam có thể cho người khác vào phòng từ Discord (#221) |
| Đồng bộ like & playlist lên YouTube Music | **M4** | |
| Listen together (Jam, MQTT E2EE, không tài khoản, host điều khiển) | **M3** | |
| Blend (playlist chung từ gu của hai người, điểm taste-match) | **M3** | Trong Jam, hoặc trao đổi qua file (M5) |
| Phone remote (QR, trình duyệt cùng Wi-Fi, Play in this browser) | **M3** | Dùng lại UI React |
| Cast (Chromecast, Google / Nest, Android TV, DLNA, Sonos) | **M3** | |

## Giao diện & cá nhân hoá

| Tính năng ShadeTube | Kumo | Ghi chú |
|---|---|---|
| Dark / light / system theme | **M1** | Bộ Night-sky riêng của Kumo |
| Accent theo bìa album hoặc cố định | **M1** | |
| Theme studio: preset (AMOLED, Nordic, Sepia, Graphite, Pastel, Snow), theme tự tạo, color picker, bo góc, font UI, xuất / nhập theme | **M2** | |
| Accent lan ra title bar, taskbar, tray icon | **M2** | |
| UI scale 80–150% (Ctrl + / −) | **M2** | |
| List density (compact / comfortable) | **M2** | |
| Smooth scrolling | **M2** | |
| Sidebar co giãn, icon rail (Ctrl+B), chỗ cho playlist | **M2** | |
| Page transitions, micro-interactions, collapsing page headers | **M2** | |
| Overlay family: menu, dialog, toast, tooltip | **M1** cơ bản / **M2** đầy đủ | Radix UI |
| Player bar đầy đủ (progress, volume, nút lặp / shuffle, codec badge) | **M1** | |
| Now Playing full-screen | **M2** | |
| Mini player (3 cỡ: strip, bìa vuông, rộng có lyrics) | **M2** | |
| Edge light (vệt sáng theo accent chạy quanh cửa sổ khi phát) | **M5** | Bật sẵn, tắt được |
| Mica Windows 11 | **Sau** | |
| Song-change notification | **M2** | |
| Command palette (Ctrl+K), điều hướng bàn phím toàn app, phím tắt tuỳ chỉnh, global hotkeys | **M2** | |
| Media keys, lock-screen controls, taskbar buttons & progress | **M2** | |
| Tray icon, start with Windows (tuỳ chọn chạy ẩn tray) | **M2** | M5 thêm icon khay một màu (#135) |
| Ngôn ngữ | **M1** vi / en | Thêm ngôn ngữ khác: **Sau** |
| Settings page đầy đủ (Catalog, Playback, Appearance, Language, About…) | **M1** cơ bản / **M2** đầy đủ | |
| Welcome screen (chọn catalog / import) | **M2** | |

## Mạng, dữ liệu & hệ thống

| Tính năng ShadeTube | Kumo | Ghi chú |
|---|---|---|
| Proxy HTTP / SOCKS5 (user / pass), bỏ qua system proxy, Test connection | **M2** | |
| Crash reports cục bộ (không tự upload) | **M2** | |
| Backup / khôi phục dữ liệu người dùng | **M2** | |
| Installer per-user (không cần admin), bản portable, tự cập nhật | **M2** | Tauri NSIS/MSI |
| Không telemetry, không tài khoản của Kumo, dữ liệu ở máy | **M1** | Nguyên tắc thiết kế |
| Support card ("Buy me a coffee") | **Không làm** | Đặc thù của ShadeTube |

## Nền tảng

| Tính năng ShadeTube | Kumo | Ghi chú |
|---|---|---|
| Windows 10/11 x64 | **M1** | Ưu tiên duy nhất |
| Linux (GTK 4, .deb / Flatpak / AppImage) | **Sau** | Tauri hỗ trợ, chưa lên kế hoạch |
| macOS (Apple Silicon) | **Sau** | |
| Android (phone layout) | **Sau** | UI React có thể tái dùng cho phone remote trước |

## Khác biệt kỹ thuật có chủ đích

- ShadeTube là C++20 + Direct2D (Windows) / GTK4 (Linux); Kumo là Rust + Tauri 2 + React/WebView2 (ADR-0001).
- Engine audio: WebView2 trước, Rust native sau (ADR-0003); do đó EQ / crossfade / AutoMix / WASAPI exclusive thuộc M3, không có ở M1.
- Quy tắc hiệu năng riêng (ADR-0004): virtualize list, ảnh đúng kích thước, gradient thay blur lớn, không chạy nền khi ẩn.
- Giao diện gần đen nhiều theme (ADR-0029, thay Night-sky từ M5), logo mây + sóng âm riêng (ADR-0002).
