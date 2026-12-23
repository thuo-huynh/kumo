# Video: luồng chỉ có hình chạy theo đồng hồ của engine audio

Bật video không đổi nguồn tiếng. Tiếng vẫn do engine đang dùng phát (EQ, gapless, AutoMix giữ nguyên). Hình là một thẻ `<video muted>` riêng, chạy đuổi theo.

## Lấy luồng

`get_basic_info` của innertube-rs trả sẵn các định dạng chỉ có hình, đã có URL. Spike ngày 2026-12-23 (`cargo test --test live video_streams -- --ignored --nocapture`) với hai music video: có H.264, VP9 và AV1 từ 144p tới 1080p; một bài có tới 2026p.

- Chọn 720p trở xuống theo mặc định: khoảng 1 Mb/s, H.264 (`avc1`) trước vì hầu hết máy giải mã bằng phần cứng.
- URL đi qua cùng `CachedResolver` và cùng kiểm tra 403 như audio.
- Lấy luồng hình lỗi thì tắt hình, không đụng tới tiếng.

## Đồng bộ

Cứ mỗi `timeupdate` của engine (khoảng 250 ms) so vị trí hình với vị trí tiếng (`src/lib/videoSync.ts`):

| Lệch | Làm gì |
| --- | --- |
| dưới 40 ms | chạy đúng tốc độ của tiếng |
| 40 ms tới 1 giây | tăng hoặc giảm tốc độ hình tối đa 10% |
| trên 1 giây | nhảy tới vị trí của tiếng |

Tiếng không bao giờ bị chỉnh, vì tai nhận ra còn mắt thì không.

Sau một lần nhảy, thời gian nhảy được cộng vào đích của lần sau, để hình đáp xuống đúng chỗ tiếng sẽ tới.

## Trong giao diện

- Nút Video nằm ở Now Playing và ở mini player cỡ vuông và rộng. Mini player là cửa sổ luôn ở trên, nên không có thêm cửa sổ thứ hai.
- Cửa sổ ẩn thì gỡ `src`: ngừng tải và ngừng giải mã. Hiện lại thì lấy lại từ vị trí của tiếng.
- Bài chỉ có audio (`MUSIC_VIDEO_TYPE_ATV`) có hình là ảnh bìa đứng yên, nên không chiếu. Kumo tìm music video cho nó, và chỉ chắc khi: đúng Artist, tiêu đề chỉ gồm tên bài, tên Artist và chữ như "Official MV", không phải bản live, remix hay cover, và YouTube Music ghi là `MUSIC_VIDEO_TYPE_OMV`.
- Chắc thì chuyển ngay khi người dùng bấm nút Video; bài kế tiếp trong Queue chỉ hiện nút. Không chắc thì đưa danh sách để chọn.
- Music video thay cả tiếng, vì bản dựng của nó thường khác bản audio. Hai bản dài gần bằng nhau (3 giây) thì phát tiếp tại chỗ, khác thì phát từ đầu. Lịch sử nghe vẫn ghi bài gốc. Qua bài khác thì bài đó trở lại bản audio.

## Đã đo

Chromium trên Linux, VP9 720p30 tự tạo, đồng hồ tiếng **giả lập** nhanh hơn 0,05% và báo trễ ngẫu nhiên tới 20 ms:

| Lúc | Về dưới 80 ms sau | Lệch lớn nhất trong 3 giây cuối |
| --- | --- | --- |
| Bắt đầu | 0,3 giây | 39 ms |
| Seek 30 giây | 0,5 giây | 41 ms |
| Pause rồi phát tiếp | 0,3 giây | 42 ms |

Rớt 2 trên 917 khung hình.

Kumo bản release trên Windows 11 ngày 2026-12-23, luồng thật từ YouTube (1280×676):

| | Engine WebView | Engine native |
| --- | --- | --- |
| Lệch: trung vị / p95 / lớn nhất | 36 / 36 / 37 ms | 29 / 33 / 44 ms |
| Dưới 80 ms, từ lúc bấm nút Video | 5,5 giây | 5,3 giây |
| Dưới 80 ms sau khi seek tới 60% | 3,5 giây | 5,3 giây |
| Dưới 80 ms sau pause rồi phát tiếp | 0,3 giây | 0,3 giây |
| Khung hình rớt trong 60 giây | 0 / 1506 | 1 / 1543 |
| CPU không video / có video (% một nhân) | 9–12 / 41 | 14 / 44 |
| CPU có bật video, cửa sổ thu nhỏ | 5 | 6 |
| RAM private không video / có video | 242 / 252 MB | 197 / 268 MB |

Lệch này là so với vị trí engine báo; độ trễ của loa không nằm trong đó.

**Status**: accepted
