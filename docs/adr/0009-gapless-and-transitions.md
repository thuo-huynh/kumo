# Chuyển bài trong engine native: Player chọn bài, engine giữ sẵn một stream thứ hai

**Status**: accepted (chờ kiểm trên Windows)

## Quyết định

- `AudioEngine` chỉ thêm `prepare(url | null)` và event `advanced` (kèm URL đã chuyển tới). Engine không có `prepare` (WebView2, điện thoại) vẫn phát như cũ: `ended` rồi `load`.
- **Player vẫn là chủ duy nhất của Queue.** Quá nửa bài, Player tính bài sẽ phát nếu bài hiện tại tự hết (Repeat, Shuffle, chặn bài) và `prepare` nó; Queue đổi thì `prepare` lại. Nếu engine đã chuyển sang bài cũ trước khi nghe tin, Player `load` bài đúng.
- **Core** (`engine/core.rs`) giữ stream đang phát và stream kế (`engine/stream.rs`), mỗi stream có Media, deck giải mã và hàng khung riêng. Bài kế được tải và giải mã trước vào RAM.
- **Giải mã trước 10 giây**, và khoảng lặng chỉ được phát khi đã biết nó không phải đuôi bài: nhờ vậy đuôi im lặng (dưới -60 dB, tối đa 10 giây) được bỏ mà không phải chờ.
- **Đuôi và đầu file** (thay mục "Gapless chưa đủ" của ADR-0006): AAC bỏ số mẫu priming theo edit list (`elst`), không có thì 1024; WebM-Opus đọc `DiscardPadding` ở cuối file và cắt đúng số mẫu. Padding cuối của AAC là khoảng lặng nên do mục trên bỏ.
- Lịch sử nghe: chuyển bài kiểu này không có `ended` / `load`, Player tự ghi bài trước là đã nghe hết.

## Cần kiểm trên Windows

- [ ] Nghe một Album liền mạch bằng stream thật (itag 251 và 140): không hở, không lụp bụp ở chỗ nối.
- [ ] itag 140 thật có `elst` hay không, và đầu bài có mất tiếng không.

## Crossfade (#68)

Đường cong equal-power (cos / sin). Bài đang ra được giữ lại đúng đoạn sẽ fade cho đến khi biết điểm kết. Độ dài bị giới hạn ở nửa bài đang vào và 12 giây. Player tắt fade (gapless) khi Repeat one và khi hai Track đứng liền nhau trên cùng một Album trong Queue. `advanced` phát lúc bắt đầu fade, nên Seek / Next trong lúc fade tác động lên bài mới và bài cũ bị bỏ ngay.
