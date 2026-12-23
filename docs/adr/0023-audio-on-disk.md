# Âm thanh trên đĩa: Download, Song cache và địa chỉ `kumo-audio`

**Status**: accepted (#103, #104, #105, #106). Thay quy tắc "byte audio không lưu đĩa" của ADR-0005 và ADR-0006. Chưa chạy trên Windows.

## Quyết định

- Byte audio được ghi ra đĩa ở đúng hai chỗ: **Download** (người dùng yêu cầu) và **Song cache** (mặc định tắt, có giới hạn). Ngoài hai chỗ này byte vẫn chỉ nằm trong RAM.
- **Không lưu luồng Premium.** Download lấy địa chỉ từ resolver ẩn danh (`AppState::streams`), không đi qua phần đăng nhập. Khi bài đang phát là bản 256 kbps thì Song cache bỏ qua bài đó.
- **Ghi an toàn**: tải từng khúc 1 MB vào `<tên>.part`, đủ byte và `fsync` rồi mới đổi tên. Bảng `downloads` ghi nguồn, kiểu và tổng độ dài, nên mở lại Kumo thì tải tiếp từ byte đang dở; khác kiểu hoặc khác độ dài thì tải lại từ đầu.
- **Ai giữ bài**: bảng `download_keeps` ghi từng (người giữ, Track). Người giữ là chính người dùng (`track`), Library playlist (`playlist:<id>`), Album (`album:<id>`) hoặc Catalog playlist (`catalog:<id>`). Không ai giữ thì xoá file.
- **Một địa chỉ cho mọi âm thanh trên máy**: `kumo-audio://localhost/<id>`. Địa chỉ chỉ chứa id của Track, không chứa đường dẫn, nên không xin được file nào ngoài những file Kumo biết. WebView2 đọc qua custom protocol có Range; engine native, Phone remote và Cast đọc thẳng trong Rust qua cùng hàm `playback::local`.
- **Song cache đọc và ghi cùng lúc**: khi bật, bài được phát qua địa chỉ này; Kumo lấy từng khúc 512 KB, vừa đưa cho engine vừa ghi file. Không tải bài hai lần.

## Đã cân nhắc

- Tải bài thêm một lần nữa ở nền sau khi phát: đơn giản hơn nhưng tốn gấp đôi dữ liệu.
- Mở cho WebView đọc thư mục qua asset protocol của Tauri: đường dẫn lọt ra frontend, và engine native vẫn cần đường riêng.

## Hệ quả

- Đổi thư mục tải chỉ áp dụng cho bài tải sau đó.
- Song cache mặc định tắt vì đường phát qua custom protocol chưa đo trên WebView2 thật.
- Bản sao lưu không chứa Download hay danh sách đang giữ offline.
- Loa chỉ nhận AAC vẫn phải xin YouTube bản khác, vì bản tải thường là Opus.
