# Engine native: symphonia + libopus, byte audio trong RAM, ra loa bằng cpal (WASAPI)

Spike của #61 không chạy được trên Windows (môi trường cloud Linux, không có thiết bị âm thanh, `googlevideo.com` bị chặn), nên quyết định dựa trên tài liệu crate và fixtures tạo bằng ffmpeg. Phần phải đo trên Windows nằm ở cuối.

**Status**: accepted. Từ 24/12/2026 là engine mặc định (thay thứ tự của ADR-0003); WebView2 còn lại làm đường lui.

## Quyết định

- **Demux**: `symphonia` 0.6.1, chỉ bật `mkv` (WebM), `isomp4` (M4A) và `aac`.
- **Opus**: libopus, qua `symphonia-adapter-libopus` 0.3 (`opusic-sys` đóng gói sẵn mã libopus, build bằng **cmake**). AAC-LC dùng decoder của symphonia.
- **Byte audio** (ADR-0023 thêm hai chỗ ghi đĩa): chỉ nằm trong RAM, tải theo từng khúc HTTP Range, đọc trước một đoạn giới hạn, không ghi đĩa. Được phép đệm trước bài kế (cho gapless / crossfade). Điều này thay quy tắc "không preload byte bài kế tiếp" của ADR-0005. Việc đệm bài kế làm cùng ticket gapless, chưa có ở đây.
- **Đường ra**: `cpal` 0.18 (WASAPI shared trên Windows) sau một interface đầu ra.
- **WASAPI exclusive**: cpal không mở chế độ exclusive. Dự kiến thêm một đầu ra thứ hai bằng crate `wasapi` 0.28 (có exclusive) sau cùng interface. Chưa viết, chưa kiểm chứng.

## Cấu trúc engine (`src-tauri/src/engine`)

- **Core** (`core.rs`): đồng bộ, không có thread hay thiết bị. Nhận lệnh, trả khung âm thanh stereo và event. Đây là seam để test.
- **Deck** (`deck.rs`): một lần giải mã + đổi sample rate trên thread riêng, nên chờ mạng không chặn lệnh hay âm thanh. Seek là bỏ deck cũ, mở deck mới.
- **Media** (`media.rs`): byte của một stream trong RAM; thread tải riêng; xin URL mới khi bị 403 / 410, mở lại đúng vị trí nếu bản mã hoá khác độ dài.
- **Runtime + Sink**: thread engine đẩy khung vào ring lock-free (200 ms); callback âm thanh chỉ đọc ring và atomic.
- **Media keys**: engine native không có phần tử `<audio>` nên Media Session của WebView không hoạt động; Kumo dùng System Media Transport Controls (`win/smtc.rs`). Engine WebView2 cũng dùng đường này: Media Session của WebView bị tắt (`HardwareMediaKeyHandling`), vì nếu không Windows ghi nguồn phát là `msedgewebview2.exe`.

Chỗ để thêm tiếp:

| Tính năng | Chỗ gắn |
| --- | --- |
| EQ, crossfeed | `Processor` trong `Core` |
| Visualizer | `Processor` chỉ đọc; khung đi trước tai khoảng 200 ms |
| Normalization, gapless, crossfade | `Core` giữ thêm deck thứ hai, gain theo deck |
| Tốc độ | trong `Deck`, trước đổi sample rate |
| Chọn thiết bị, WASAPI exclusive | `Sink` |
| Phân tích BPM / key | dùng `Decode` trên `Media`, không cần đầu ra |

## So sánh decoder Opus

WebM-Opus 48 kHz stereo 30 giây (sine trộn nhiễu hồng, `ffmpeg -c:a libopus -b:a 160k -dash 1`), bản release, máy cloud Linux 4 nhân dùng chung. Chuẩn so là bản giải mã của ffmpeg/libopus.

| Decoder | Tốc độ (lần thời gian thực) | SNR so với chuẩn | Ghi chú |
| --- | --- | --- | --- |
| `symphonia-adapter-libopus` 0.3.0 | 469× | 137,6 dB | Tự bỏ pre-skip |
| `ropus` 0.14.0 (thuần Rust, fixed-point) | 336× | 71,3 dB | Không bỏ pre-skip; phải tự viết adapter |
| `opus-decoder` 0.1.1 (thuần Rust) | 3× | 74,7 dB | Quá chậm, loại |

Chọn libopus: là decoder tham chiếu, nhanh nhất, đã xử lý pre-skip. Cái giá là máy build Windows cần cmake (Visual Studio Build Tools, mục "C++ CMake tools"). Nếu vướng, `ropus` là phương án dự phòng: decoder chỉ được tạo ở một chỗ trong `engine/decode.rs`.

## Hạn chế của symphonia thấy trên fixtures

- **Seek WebM** có thể dừng *sau* vị trí yêu cầu (xin 20 s, tới 24,975 s). Engine seek lùi lại rồi bỏ phần thừa.
- **Seek fMP4** (dạng DASH của YouTube) đọc lần lượt từng `moof`. Engine đọc `sidx` và nhảy thẳng tới fragment cần bằng Range.
- **Gapless chưa đủ**: không đọc edit list của MP4 (AAC còn 1024 mẫu priming) và không áp `DiscardPadding` của WebM (Opus thừa tới vài trăm mẫu cuối bài). Ticket gapless phải xử lý.

## Phương án đã cân nhắc

- `ffmpeg` / GStreamer: nặng, khó đóng gói.
- Giữ `<audio>` và thêm Web Audio: không làm được WASAPI exclusive (ADR-0003).

## Cần kiểm trên Windows

- [ ] Phát và seek một bài Opus (itag 251) và một bài AAC (itag 140) thật bằng engine native.
- [ ] CPU của engine native khi đang phát (cả cây process), so với WebView2. Ghi vào `docs/PERFORMANCE.md`.
- [ ] Build bằng MSVC với cmake.
