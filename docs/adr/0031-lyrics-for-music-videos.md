# Lyrics cho music video: so tiếng với bản bài hát rồi dời từng đoạn

**Status**: accepted (đã đo trên music video thật, còn chờ nghe và nhìn trên Windows)

## Bối cảnh

Lời có thời gian trên mạng được canh theo bản bài hát. Music video có dạo đầu riêng và hay chèn cảnh diễn giữa bài, nên dời cả bài một khoảng cố định là không đủ. Cả hai lại dùng cùng một bản thu, nên có thể so tiếng để biết đoạn nào nằm ở đâu, không cần mô hình AI.

## Cách so (`fit.rs`)

- Trộn về mono khoảng 12 kHz. Cứ 16 ms lấy một dấu 32 bit từ cửa sổ 0,34 giây: mỗi bit cho biết chênh lệch năng lượng giữa hai dải cao độ kề nhau (33 dải, 300–2000 Hz) tăng hay giảm. Đây là cách của Haitsma và Kalker (2002). Dấu không đổi theo âm lượng và ít đổi theo codec.
- Mỗi đoạn 6 giây của bài hát (cách nhau 2 giây) được so với mọi vị trí trong video. Cùng bản thu thì khoảng 10 % số bit khác nhau, còn ngẫu nhiên thì 50 %.
- Chọn đường đi qua các đoạn sao cho ít khác nhất, mỗi lần đổi độ dời phải trả giá. Nhờ vậy điệp khúc lặp giống hệt nhau không kéo lời nhảy lung tung.
- Chỗ nối giữa hai độ dời được tìm lại tới từng dấu. Video cắt mất một đoạn thì các dòng trong đoạn đó bị bỏ. Thời gian từng từ dời theo cùng cách.

## Khi nào coi là chắc

Với mỗi dòng có chữ, so 4 giây kể từ đầu dòng tại vị trí mới. Dòng được coi là khớp khi dưới 36 % số bit khác nhau. Chỉ dùng kết quả khi ít nhất 85 % số dòng khớp, có từ 4 dòng, và video giữ ít nhất một nửa số dòng. Bản live, đổi tông, đổi tốc độ đều không qua được, và khi đó lời vẫn hiện nhưng không có thời gian.

## Sai số

Đo ngày 2026-12-24 bằng 6 đoạn nhạc thật (bản nghe thử 28 giây), ghép thành một "bài" 168 giây mã AAC 44,1 kHz, và một "video" mã Opus 48 kHz có 17 giây dạo đầu và 20 giây chèn giữa:

| Video | Số bit khác nhau (trung vị theo dòng) | Kết quả | Sai số lớn nhất |
| --- | --- | --- | --- |
| Opus 128 kb/s | 9 % | 55/55 dòng | 8 ms |
| Opus 50 kb/s, nhỏ tiếng, cắt trầm | 11 % | 55/55 | 8 ms |
| Nén động và chỉnh EQ | 11 % | 55/55 | 8 ms |
| Có tiếng khác đè lên ở mức 0,25 | 13 % | 55/55 | 8 ms |
| Có tiếng khác đè lên ở mức 0,5 | 18 % | 55/55 | 8 ms |
| Có tiếng khác to ngang nhạc | 25 % | không chắc | – |
| Lên nửa cung | 50 % | không chắc | – |
| Nhanh hơn 3 % | 50 % | không chắc | – |

So một bài gần 3 phút mất 0,47 giây, tính dấu mất 0,12 giây. Sai số ở đây là của việc so tiếng; bản lời gốc canh lệch bao nhiêu thì vẫn lệch bấy nhiêu.

Trên music video thật, đo ngày 2026-12-24 bằng máy Windows của người dùng: 50 video, 11 video tìm được bản bài hát để so. 9 video được canh, dòng lời khớp 441/442. So lại bằng tương quan chéo dạng sóng ở 76 chỗ: lệch trung vị 8 ms, lớn nhất 17 ms. 6 video có dạo đầu hoặc cảnh chèn từ 9 đến 122 giây. Hai video không chắc: "Thriller" (dựng lại nhạc cho phim ngắn) và `FNbT75NoaAI` (dưới đây). 23 video đã có lời có thời gian đúng thời lượng nên không phải so, 9 video không có lời trên LRCLIB, 7 video không có bản bài hát đúng thời lượng trong Catalog.

## Tên bài sai trong Catalog

YouTube Music đặt tên `FNbT75NoaAI` là "TAM THÁI TỬ", nhưng video là "HOA TRONG ĐÁ" cùng Album. So tiếng từ chối đúng, nhưng lời không thời gian vẫn là của bài khác. Vì vậy trước khi mượn lời của bản thu khác, Kumo hỏi tên video do chính người đăng đặt (`oembed` của YouTube). Tên đó chỉ rõ một bài khác thì Kumo tìm lại theo tên đó, và không có lời thì để trống chứ không mượn. Tên không rõ là bài nào thì tin Catalog.

## Lấy tiếng từ đâu

- **Bản bài hát**: tìm trong Catalog, đúng tên, đúng Artist, lệch không quá 2 giây so với thời lượng ghi ở bản lời. Đây là luồng tiếng duy nhất phải tải thêm.
- **Music video đang phát**: không bao giờ tải lại. Đọc từ file trên máy, từ bộ nhớ giữ bài đã nghe (ADR-0023), hoặc đọc ké Media mà engine Native đang phát, như khi phân tích (ADR-0010).
- WebView2 tự tải tiếng và Kumo không đọc được. Khi đó Kumo không canh, và nói rõ cần engine Native hoặc bật giữ lại bài đã nghe. Tải thêm luồng thứ hai chỉ để so thì trái giới hạn một luồng mỗi bài.

## Khi nào chạy

Chỉ khi lời đang mở và bài đang phát, trên thread ưu tiên thấp. Đổi bài hoặc đóng lời thì dừng. Tắt được trong Settings. Kết quả được cất như lời đã đồng bộ. So không chắc cũng được nhớ, nên mở lại không tải và không tính lại. Lời người dùng tự chọn, tự nạp hay tự canh xóa luôn mốc của bản kia, nên không bao giờ bị ghi đè.

Phát từ giữa bài bằng engine Native thì phần đầu có thể chưa có trong RAM. Lúc đó việc canh chờ tới khi phần đó được tải, có thể là lần nghe sau.

## Cần kiểm trên Windows

- [x] Music video thật, có `FNbT75NoaAI`: `KUMO_VIDEOS=id,id,… cargo test --release --test live lyrics_are_fitted -- --ignored --nocapture`. Mục tiêu sai số trung vị dưới 0,3 giây.
- [ ] Nghe và nhìn lời chạy trên vài video, có video chèn cảnh.
- [ ] Đang phát không giật khi đang so.
