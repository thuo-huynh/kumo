# Phân tích BPM, key và độ to: đo trên byte đã ở trong RAM

**Status**: accepted (chất lượng trên nhạc thật chưa kiểm)

## Quyết định

- YouTube không cho BPM / key, nên Kumo **đo**. Một lượt giải mã thứ hai trên thread ưu tiên thấp (`engine/job.rs`), đọc cùng Media đang phát mà không lái việc tải. DSP ở `engine/analysis.rs`: BPM và downbeat từ onset (spectral flux + comb), key từ chroma so với profile Krumhansl–Kessler, độ to BS.1770. Đo không chắc thì để trống.
- Engine native phân tích mọi bài nó phát hoặc chuẩn bị, một lần. Bài chưa nghe (cho Smart reorder) chỉ được tải và phân tích khi người dùng bấm, và dừng được. Người dùng WebView2 chỉ có số liệu qua nút đó.
- Kết quả lưu theo video của audio (đổi "nguồn audio" thì đo lại), bảng `analysis`. Không nằm trong sao lưu vì đo lại được.
- `rustfft` là dependency trực tiếp (đã có sẵn qua `rubato`).

## Cần kiểm trên Windows

- [ ] BPM / key trên nhạc thật so với công cụ khác; tỉ lệ bài để trống.
- [ ] Đang phát không giật khi đang phân tích (CPU).
