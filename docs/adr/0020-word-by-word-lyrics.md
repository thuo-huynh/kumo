# Lyrics theo từng từ: LRCLIB trước, lưu dạng LRC mở rộng

LRCLIB nay trả kèm `lyricsfile` (YAML) và cờ `hasWordSync`. Kumo dùng luôn nguồn đã có này, không thêm dịch vụ nào.

- **Lưu**: đổi YAML sang LRC mở rộng (`[00:01.00]<00:01.00>One <00:01.50>two`) và cất ở đúng cột `synced`. Không phải đổi database, và file `.lrc` mở rộng người dùng tự nạp cũng tô được từng từ.
- **Chọn bản**: ưu tiên bản có từng từ khi lệch thời lượng không quá 2 giây. Lệch hơn thì có thể là bản thu khác, khi đó bản theo dòng khớp hơn vẫn thắng.
- **Lùi**: không có từng từ, hoặc YAML hỏng, thì dùng lời theo dòng như trước.
- **Bè / duet**: `lyricsfile` không ghi ai hát. Kumo đọc quy ước `v1:`, `v2:` và `[bg:…]` của LRC mở rộng, nên hiện chỉ có tác dụng với file tự nạp.

## Nguồn

| Nguồn | Từng từ | Bè / duet | Tình trạng |
| --- | --- | --- | --- |
| LRCLIB | có (`lyricsfile`) | không | Dùng. 16 trên 20 kết quả cho "shallow lady gaga bradley cooper" có từng từ (2026-12-23); con số cho nhạc Việt chưa đo |
| Apple Music | chưa kiểm | chưa kiểm | Chưa thử được từ máy phát triển |
| KuGou | chưa kiểm | chưa kiểm | Chưa thử được từ máy phát triển |
| NetEase | chưa kiểm | chưa kiểm | Chưa thử được từ máy phát triển |

Phần đổi thứ tự nguồn chờ có nguồn thứ hai.

**Status**: accepted
