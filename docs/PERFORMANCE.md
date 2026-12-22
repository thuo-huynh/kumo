# Đo hiệu năng và smoke checklist (ADR-0004)

Đo ngày 22/12/2026 trên Windows, bản release của PR #21, CPU i5-13400F.

## Số đo (Windows, bản release)

| Chỉ số | Kết quả |
| --- | --- |
| RAM private khi idle | 114 MB (private bytes 247 MB) |
| RAM private khi đang phát | khoảng 165 MB |
| Thời gian tới khi tương tác được | 0,6–0,9 giây (3 lần, Home đã cache, chưa đo sau khi khởi động lại máy) |
| CPU khi idle | 0,6% |
| CPU khi idle, thu nhỏ / ẩn | 0,9% / 0,1–0,3% |
| CPU khi đang phát | 16% |
| CPU khi đang phát, thu nhỏ / ẩn | 17% / 15% |

Cách đo: cộng `kumo.exe` và mọi tiến trình WebView2 con. CPU tính theo % một nhân, là chênh lệch processor time trong 60 giây (idle) hoặc 30 giây (đang phát). RAM là private working set. Khi đo lúc phát, âm thanh bị tắt bằng cờ của trình duyệt và cổng debug đang mở.

## Smoke checklist (chạy tay trong cửa sổ Tauri)

- [x] Home hiện shelf thật; mở được Album, Artist, Catalog playlist.
- [ ] Phát được audio thật; seek, Next / Previous, Shuffle, Repeat off / all / one. **Không đạt:** có phiên mọi bài đều báo lỗi (xem dưới). Ở phiên phát được thì các điều khiển đúng.
- [x] Like, tạo Library playlist, lưu Album, theo dõi Artist; tắt mở lại app vẫn còn.
- [x] Đổi ngôn ngữ, Theme, Accent; tắt mở lại app vẫn giữ.
- [x] Ẩn cửa sổ khi đang phát rồi hiện lại: tiến độ đúng.
- [x] Title bar: thu nhỏ, phóng to, khôi phục, đóng.
- [ ] Chưa kiểm: kéo cửa sổ, double-click title bar, nghe bằng tai, bàn phím và focus ring.

## Lỗi còn mở

1. Phát nhạc lúc được lúc không: `MediaError` code 4; gọi URL ngoài app thì googlevideo trả 403 cho `Range: bytes=0-` và phần lớn yêu cầu quá 1 MiB (URL client VISIONOS, không có PO token). Một lần khác, seek tới 70% thì nhạc đứng, không báo lỗi.
2. Thu nhỏ hoặc ẩn cửa sổ, `document.visibilityState` vẫn là `visible`, nên app không dừng cập nhật tiến độ.
