# AutoMix: khớp nhịp từ kết quả phân tích, không chắc thì crossfade

**Status**: accepted (chờ nghe thử trên Windows)

## Quyết định

- AutoMix là một trường của `Transition`; Player vẫn chọn bài và tắt nó đúng những chỗ tắt crossfade (Repeat one, hai Track liền nhau trên một Album).
- Core lập kế hoạch từ `Analysis` của hai bài (`engine/automix.rs`). Chỉ mix khi cả hai có BPM với độ tin cậy từ 0,5 và tempo lệch không quá 8%. Không tính half / double time.
- Độ dài 8 bar của bài đang ra (4 hoặc 2 khi bài ngắn, không quá nửa mỗi bài). Bắt đầu ở đầu phrase 8 bar nếu nó cách chỗ muộn nhất còn mix được không quá 4 bar, không thì ở đầu bar muộn nhất. Phrase được đếm từ downbeat đầu tiên (chưa dò cấu trúc bài).
- Bài vào bắt đầu từ downbeat đầu tiên của nó, chạy bằng tempo bài ra (WSOLA, giữ cao độ), rồi trở về tempo gốc trong 8 giây sau khi mix xong.
- Hai bài giữ đủ âm lượng ở giữa đoạn mix; bass (dưới 200 Hz) chỉ của một bài và đổi chủ ở giữa.
- Không có kế hoạch (chưa phân tích xong, nhịp không chắc, đã qua điểm bắt đầu vì Seek): crossfade equal-power với số giây người dùng đặt, hoặc 6 giây nếu đang tắt.

## Giới hạn

- Kế hoạch cần phân tích của cả hai bài trước điểm bắt đầu; bài nghe lần đầu trên mạng chậm có thể rơi về crossfade.
- Downbeat và phrase là ước lượng (giả định 4/4).
