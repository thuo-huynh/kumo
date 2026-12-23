# Định danh nội dung: id có tiền tố trong `video_id`

**Status**: accepted (#102)

## Bối cảnh

M4 thêm nội dung không phải video YouTube (file trên máy, tập podcast, chương sách, đài radio internet). Library, lịch sử, Queue, lyrics và phân tích đều khoá theo `video_id`.

## Quyết định

- Giữ cột và trường `video_id`. Nội dung khác mang tiền tố: `local:`, `pod:`, `book:`, `radio:`, và `heard:` (bài trong lịch sử nghe nhập từ dịch vụ khác; video của nó được tìm trong Catalog khi phát lần đầu rồi nhớ lại). `spotify:` là bài, album hay nghệ sĩ lấy từ thư viện Spotify mà chưa biết bản trong Catalog; khác `heard:`, khi tìm được thì id YouTube thay vào đúng chỗ đó (ADR-0028). Id YouTube không bao giờ chứa dấu hai chấm.
- Một chỗ phân loại: `src-tauri/src/origin.rs` và bản sao ở `src/lib/origin.ts`.
- Chỉ id YouTube được gửi tới YouTube hay dịch vụ nói bằng id YouTube: radio, autoplay, Smart shuffle, SponsorBlock, credits, "Wrong audio?", phân tích tải qua mạng, Jam, Blend.
- `stream_resolve` là chỗ duy nhất biến id thành luồng. Nguồn mới cắm vào đó.
- Lyrics vẫn dùng được: LRCLIB tìm theo tên bài và Artist, id chỉ để nhớ kết quả.
- Cast và Phone remote chỉ xin lại được luồng do Kumo lấy từ YouTube; nguồn mới phải tự lo đường phát ra ngoài.
- Chỉ id nhạc (YouTube, `local:`, `heard:`, `spotify:`) vào lịch sử nghe, stats, gợi ý và scrobble: `is_music`.

## Đã cân nhắc

Thêm trường `source` và đổi khoá thành cặp (`source`, `id`): kiểu rõ hơn, nhưng phải migration mọi bảng, sửa toàn bộ giao diện và chuyển đổi bản sao lưu cũ.

## Hệ quả

Tên `video_id` không còn đúng nghĩa. Chỗ mới nào gọi YouTube bằng id phải hỏi `is_youtube` trước.
