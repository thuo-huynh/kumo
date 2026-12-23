# Station: đài radio internet phát bằng engine WebView

**Status**: accepted (#122)

## Bối cảnh

Đài radio internet là luồng không có điểm cuối, ở hàng nghìn máy chủ khác nhau, nhiều nơi chỉ có `http`. Engine native đọc audio bằng HTTP Range và cần biết độ dài, nên không phát được. Trong Glossary, "Station" từng là từ nên tránh của Radio.

## Quyết định

- Danh bạ là radio-browser.info: tự do dùng, không cần khoá. Hỏi máy chủ thứ hai khi máy chủ đầu không trả lời. Mỗi lần phát báo cho danh bạ một lượt, như họ đề nghị.
- Gọi là **Station** (Đài). "Radio" vẫn là danh sách Track Kumo tự ghép.
- Id là `radio:<uuid>`. Địa chỉ luồng được hỏi lại mỗi lần phát; danh bạ không trả lời thì dùng địa chỉ đã lưu của đài yêu thích.
- Địa chỉ mang đuôi `#live`, và engine WebView luôn phát nó dù Settings chọn engine nào.
- Đài MP3 và AAC: Rust đọc luồng rồi đưa từng mẩu cho WebView qua `MediaSource` (`on_air.rs`, `src/player/live.ts`), và tự nối lại khi máy chủ ngắt. Lý do: thẻ audio mở thẳng địa chỉ thì gom khoảng 130 KB mới phát (đo trong Chromium), nên trên Windows phải chờ 32–35 giây. Cách này có tiếng sau khoảng 2 giây. Loại khác, hoặc máy chủ báo sai loại, thì vẫn mở thẳng địa chỉ.
- Tạm dừng là ngắt; phát lại là nối lại từ hiện tại. Không tua, không đổi tốc độ, không tải, không thêm vào playlist, không vào lịch sử nghe. Có thể nằm trong Queue.
- Bài đang phát: trong lúc nghe, cứ 20 giây Rust mở một kết nối ngắn với `Icy-MetaData: 1`, đọc tới dòng `StreamTitle` đầu tiên rồi đóng. WebView không cho đọc phần này từ luồng nó đang phát.
- Đài HLS bị ẩn khỏi kết quả, vì chưa kiểm chứng được WebView2 phát chúng.

## Hệ quả

- Station không phát được ra Cast device hay điện thoại: chỗ đó chỉ nhận luồng YouTube và địa chỉ của chính Kumo.
- EQ, chuẩn hoá âm lượng và chọn thiết bị ra của engine native không áp dụng cho Station.
