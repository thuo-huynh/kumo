# Lyrics theo từng từ: LRCLIB trước, NetEase tùy chọn, lưu dạng LRC mở rộng

LRCLIB nay trả kèm `lyricsfile` (YAML) và cờ `hasWordSync`. Kumo dùng luôn nguồn đã có này. NetEase là nguồn thứ hai, mặc định tắt.

- **Lưu**: đổi YAML sang LRC mở rộng (`[00:01.00]<00:01.00>One <00:01.50>two`) và cất ở đúng cột `synced`. Không phải đổi database, và file `.lrc` mở rộng người dùng tự nạp cũng tô được từng từ.
- **Chọn bản**: ưu tiên bản có từng từ khi lệch thời lượng không quá 2 giây. Lệch hơn thì có thể là bản thu khác, khi đó bản theo dòng khớp hơn vẫn thắng.
- **Lùi**: không có từng từ, hoặc YAML hỏng, thì dùng lời theo dòng như trước.
- **Bè / duet**: `lyricsfile` không ghi ai hát. Kumo đọc quy ước `v1:`, `v2:` và `[bg:…]` của LRC mở rộng, nên hiện chỉ có tác dụng với file tự nạp.

## Nguồn

Thử ngày 2026-12-23 với 12 bài (5 bài Việt):

| Nguồn | Từng từ | Bè / duet | Kết luận |
| --- | --- | --- | --- |
| LRCLIB | có, tìm thấy cho 11/12 bài, đủ cả 5 bài Việt | không | Mặc định |
| NetEase | có (`yrc`), không cần khóa; nhạc Việt thường chỉ có theo dòng | không | Người dùng tự bật |
| KuGou | có (`krc`), nhưng bị xáo mã; chỉ tìm ra 1/12 bài khi hỏi theo tên | không | Không dùng |
| Apple Music | có thể có cả duet | chưa kiểm | Không dùng: trả 401, cần tài khoản hoặc token của Apple |

Con số đếm mọi kết quả tìm được cho mỗi bài, chưa lọc theo đúng bản thu.

## Thứ tự

Cài đặt chọn một trong ba: chỉ LRCLIB, LRCLIB rồi NetEase, NetEase rồi LRCLIB. Nguồn đầu tiên có từng từ thắng; không nguồn nào có thì lấy lời theo dòng của nguồn đứng trước. Một nguồn lỗi không làm hỏng nguồn kia.

NetEase tắt sẵn vì nó thấy tên bài và nghệ sĩ người dùng mở lời, và không có thỏa thuận sử dụng. Bài đã lưu lời thì không hỏi lại; muốn đổi thì dùng "Chọn kết quả khác", nơi liệt kê cả hai nguồn. Kết quả NetEase phải trùng tên bài, nghệ sĩ và lệch không quá 10 giây, vì tìm kiếm của nó trả nhiều bản cover.

**Status**: accepted
