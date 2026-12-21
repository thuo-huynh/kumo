# Audio engine: WebView2 trước, native Rust sau

M1 dùng HTML5 `<audio>` + Web Audio API trong WebView2 (Chromium 159, giải mã Opus/AAC/MP3) đặt sau interface `AudioEngine`. Chưa viết engine audio native ở M1; khi làm tính năng âm thanh nâng cao (EQ 10 dải, crossfade, gapless, volume normalization, WASAPI exclusive) sẽ thay bằng engine Rust (cpal + symphonia, dự kiến) phía sau cùng interface.

**Status**: accepted

**Considered Options**
- Engine Rust native (cpal + symphonia) ngay từ M1: kiểm soát tốt hơn nhưng chậm ra bản chạy, phải viết nhiều code audio trước khi có UI.
- Chỉ dùng WebView2 mãi: không làm được DSP nâng cao và WASAPI exclusive.

**Consequences**
- Đổi engine sau này không được đổi API mà UI gọi.
- Giới hạn của `<audio>` (không set custom header, CORS cho Web Audio analyser) phải kiểm chứng trong spike; nếu vướng, cân nhắc chuyển engine sớm hơn.
