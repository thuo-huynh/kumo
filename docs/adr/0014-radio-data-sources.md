# Nguồn gợi ý: radio của YouTube Music; không lọc nhạc AI, không lọc theo thể loại

Spike #84, chạy live từ máy cloud Linux ngày 22/12/2026 (InnerTube ẩn danh, client `WEB_REMIX`).

**Status**: accepted

## Đã chọn

| Cần | Nguồn | Kiểm chứng |
| --- | --- | --- |
| Radio theo Track | `next` với `playlistId = RDAMVM<videoId>`, `params = wAEB` | 50 Track mỗi trang |
| Radio theo Artist | `browse` trang Artist → `startRadioButton` (`RDEM…`) → `next` | 50 Track |
| Radio theo Album | `browse` Album → `urlCanonical` (`OLAK5uy_…`) → `next` với `RDAMPL<id>` | 50 Track |
| Thể loại, mood làm hạt giống | `browse FEmusic_moods_and_genres` → trang category → playlist biên tập (`RDCLAK…`) → `next` | 12 mood, 27 thể loại; playlist trả Track |

Mẫu phản hồi đã cắt gọn nằm ở `src-tauri/tests/fixtures/radio/`.

Chỉ id của hạt giống được gửi đi; việc lọc và xếp hạng chạy trên máy (`src-tauri/src/radio`).

## Bỏ bộ lọc nhạc AI

- Phản hồi InnerTube ẩn danh không có nhãn AI nào.
- Danh sách cộng đồng Soul Over AI (CC BY 4.0, 1279 kênh YouTube) đã tuyên bố ngừng duy trì, mục mới nhất là 16/02/2026, tự ghi là "probabilistic assessments". Dự án kế nhiệm (Zoundhub) không có file dữ liệu ở đường dẫn công bố nào thử được.
- Lọc theo danh sách cũ vừa bỏ sót nhạc mới vừa có thể ẩn nhầm nghệ sĩ thật, nên bỏ.

## Bỏ bộ lọc `genre:`

- Track trong Catalog không mang thể loại.
- Category của YouTube Music chỉ cho vài trăm Track trong playlist biên tập của mỗi thể loại: đủ để làm hạt giống, không đủ để biết một Track bất kỳ thuộc thể loại nào.
- iTunes, MusicBrainz và Deezer bị môi trường cloud chặn nên chưa kiểm chứng được. Đây là việc làm lại đầu tiên nếu muốn có bộ lọc: đo độ khớp Track → thể loại trên thư viện thật trước khi làm.

Vì vậy #89 không thêm bộ lọc nào. Lọc explicit, chặn và Snooze giữ nguyên.

## Rủi ro

- Endpoint không chính thức (như ADR-0005): YouTube đổi cấu trúc thì radio và autoplay dừng, Queue không bị ảnh hưởng.
- Radio phụ thuộc vùng và thuật toán của YouTube; không đảm bảo lặp lại được.
- Nhãn explicit chỉ có khi YouTube gắn.
