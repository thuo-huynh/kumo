# ADR 0024: File nhạc trên máy được đọc tại chỗ, chỉ sửa khi người dùng bấm Lưu

- **Trạng thái**: Chấp nhận
- **Ngày**: 2026-12-23

## Bối cảnh

Người dùng có nhạc riêng ở nhiều thư mục và muốn nghe chung với nhạc từ Catalog. File là của họ: Kumo
không được chép đi, đổi tên hay làm hỏng.

## Quyết định

- Kumo chỉ nhớ các **Local folder** và một bảng tag đọc từ file. Track mang mã `local:` (ADR 0019); mã gắn
  với đường dẫn, nên quét lại hay sửa tag không làm mất chỗ trong playlist.
- Thư mục được theo dõi khi Kumo chạy và quét lại lúc mở. Thư mục đang vắng (ổ USB rút ra) giữ nguyên danh
  sách, vì vắng không có nghĩa là đã xoá.
- Đọc MP3, FLAC, M4A (AAC, ALAC), WAV. Không đọc WMA: không engine nào của Kumo giải mã được.
- WebView2 không phát ALAC. Những file đó, và file riêng nào WebView báo lỗi, chạy bằng Native engine cho
  đúng bài đó dù Settings chọn gì.
- Sửa tag ghi vào một bản sao nằm cạnh file, đọc lại để kiểm âm thanh còn nguyên, rồi mới thay file gốc.
  Hỏng ở bước nào thì file gốc vẫn như cũ.
- Đường dẫn chỉ được mở khi nằm trong một Local folder đã thêm. Local file không vào radio, ListenBrainz
  vẫn nhận vì chỉ cần tên bài và Artist.

## Hệ quả

- Backup mang danh sách thư mục và tag, không mang file. Khôi phục ở máy khác sẽ thấy "không thấy thư mục".
- Đổi tên hay chuyển file tạo ra một Track mới.
