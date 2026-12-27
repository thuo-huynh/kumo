# Podcast và audiobook: một mô hình Show có nhiều phần

**Status**: accepted (#117, #118, #119, #120, #121, #239, #241)

## Bối cảnh

Podcast (danh bạ Apple, feed RSS) và audiobook (LibriVox) khác nguồn, nhưng đều là một tiêu đề gồm nhiều phần dài, nghe dở rồi nghe tiếp.

## Quyết định

- Một mô hình: bảng `shows` và `episodes` cho cả hai, phân biệt bằng `kind`. Id là băm của địa chỉ feed và `guid` (hoặc địa chỉ sách và số chương), nên đọc lại feed không tạo tập trùng và khôi phục bản sao lưu vẫn khớp.
- Mỗi phần phát như một Track với id `pod:` hoặc `book:`, nên Queue, tải offline, phím media và mini player dùng lại nguyên vẹn. "Album" của Track là Show.
- Vị trí nghe dở nằm trong bảng riêng `heard_until`, ghi mỗi 10 giây, khi dừng và khi đổi Track. Nghe hết thì thành "đã nghe". Phần nghe dở không giao trước cho engine và không crossfade.
- Lời nói không vào lịch sử nghe, stats, gợi ý hay scrobble.
- Địa chỉ audio là của người làm podcast. Rust tải, theo chuyển hướng, và trả cho WebView qua `kumo-audio://` như file đã tải (ADR 0023), nên không cần mở CSP cho mọi host.
- Show notes là HTML của người lạ: Rust đổi thành chữ và link http(s). Giao diện không bao giờ chèn HTML; link mở bằng trình duyệt của máy.
- Feed đang theo dõi được đọc lại mỗi giờ khi app chạy.
- Trim silence và Voice boost chỉ chạy trên engine native, vì WebView2 không cho sửa mẫu âm thanh trước khi phát.
- Tìm sách bằng tìm kiếm của chính trang LibriVox, vì API của họ bỏ qua tham số ngôn ngữ. Chi tiết một cuốn vẫn lấy từ API.
- Sách nghe nhiều và sách mới thêm lấy từ tìm kiếm của archive.org trong bộ sưu tập `librivoxaudio` (#241), nên Kumo gọi thêm tới archive.org. `call_number` ở đó là số sách của LibriVox; mục không có số bị bỏ, vì không mở được. Yêu cầu chỉ kèm thứ tự, ngôn ngữ và số trang.
- Podcast phổ biến là bảng xếp hạng của Apple theo quốc gia (#239). Địa chỉ feed của cả bảng được hỏi trong một yêu cầu; podcast không có feed công khai bị bỏ.

## Chưa làm

Chapter nhúng trong thẻ ID3 của file MP3 không được đọc; chỉ đọc chapter trong feed (Podcasting 2.0) và mốc thời gian trong show notes.

## Đã cân nhắc

Hai bộ bảng riêng: rõ tên hơn nhưng gấp đôi mã cho tải, nghe tiếp và sao lưu.
