# Lyrics theo từng từ: LRCLIB trước, rồi YouTube Music, NetEase tùy chọn, lưu dạng LRC mở rộng

LRCLIB nay trả kèm `lyricsfile` (YAML) và cờ `hasWordSync`. Kumo dùng luôn nguồn đã có này. YouTube Music là nguồn dự phòng theo dòng (#180). NetEase mặc định tắt.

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
| YouTube Music | không, chỉ theo dòng; music video thường chỉ có lời không thời gian | không | Hỏi khi LRCLIB không có lời đồng bộ |
| KuGou | có (`krc`), nhưng bị xáo mã; chỉ tìm ra 1/12 bài khi hỏi theo tên | không | Không dùng |
| Apple Music | có thể có cả duet | chưa kiểm | Không dùng: trả 401, cần tài khoản hoặc token của Apple |

Con số đếm mọi kết quả tìm được cho mỗi bài, chưa lọc theo đúng bản thu.

## YouTube Music

Thêm ngày 2026-12-24 (#180), trong `youtube_lyrics.rs`.

- Hỏi `next` bằng client của trang web để lấy mã trang lời, rồi hỏi `browse` bằng client `ANDROID_MUSIC`. Chỉ ứng dụng Android được trả thời gian từng dòng. `next` của ứng dụng nặng 3 MB, của trang web 24 KB, nên bước đầu dùng trang web.
- Không đăng nhập. YouTube không biết thêm điều gì, vì chính nó đang phát bài đó. Chỉ hỏi với id YouTube (ADR-0019).
- Đây là cửa không chính thức. Đổi cấu trúc thì nguồn này báo lỗi `parse`, các nguồn khác vẫn chạy.
- Dòng chỉ có "♪" thành dòng trống, tức là đoạn nhạc.
- YouTube Music yêu cầu nêu tên bên cấp lời (Musixmatch, LyricFind), nên tên đó được lưu cạnh lời và hiện dưới lời. Lời có tên bên cấp không gửi lên LRCLIB được.

## Lời của bản thu khác

Music video thường dài hơn bản bài hát, nên bản lời đúng bài bị loại vì lệch quá 10 giây. Từ #178, khi không có bản khớp thời lượng:

- Tên video được làm sạch rồi tìm lại: bỏ tên Artist, "Official MV" và tương tự, "Album …", "Track No.…" quanh `|` và ` - ` (`titles.rs`). Còn lại hơn một phần thì không đoán.
- Nhận bản có thời lượng khác nếu tên bài sau khi làm sạch trùng hẳn, Artist trùng, và tên bản lời không nói là live, remix, cover… mà tên video không nói.
- Chỉ hiện lời, không hiện thời gian. Thời lượng và mốc thời gian gốc được cất ở cột `other_json` để canh lại sau (ADR-0031).
- Bản khớp thời lượng luôn thắng. Bản lời mang tên một bài khác bị bỏ, kể cả khi khớp thời lượng: tìm "TAM THÁI TỬ" cũng ra "ANH YÊU EM | Album TAM THÁI TỬ".

## Thứ tự

Cài đặt chọn một trong năm: LRCLIB rồi YouTube Music (mặc định), YouTube Music rồi LRCLIB, chỉ LRCLIB, LRCLIB rồi YouTube Music rồi NetEase, NetEase rồi LRCLIB rồi YouTube Music. Giá trị `lrclib` đã lưu từ trước nay có thêm YouTube Music. Đã có lời theo dòng thì không hỏi YouTube Music nữa, vì nó không có từng từ. Nguồn đầu tiên có từng từ thắng; không nguồn nào có thì lấy lời theo dòng của nguồn đứng trước. Một nguồn lỗi không làm hỏng nguồn kia.

NetEase tắt sẵn vì nó thấy tên bài và nghệ sĩ người dùng mở lời, và không có thỏa thuận sử dụng. Bài đã lưu lời thì không hỏi lại; muốn đổi thì dùng "Chọn kết quả khác", nơi liệt kê mọi nguồn. Kết quả NetEase phải trùng tên bài, nghệ sĩ và lệch không quá 10 giây, vì tìm kiếm của nó trả nhiều bản cover.

**Status**: accepted
