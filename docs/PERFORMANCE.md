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
| CPU khi đang phát, cửa sổ đang hiện | 15–23% (hai lần đo) |
| CPU khi đang phát, thu nhỏ (sau khi sửa) | 11% |
| CPU khi đang phát, ẩn bằng `ShowWindow(SW_HIDE)` từ ngoài app | 15–20% (đo trước khi sửa; app không tự ẩn cửa sổ) |

Cách đo: cộng `kumo.exe` và mọi tiến trình WebView2 con. CPU tính theo % một nhân, là chênh lệch processor time trong 60 giây (idle) hoặc 30 giây (đang phát). RAM là private working set. Khi đo lúc phát, âm thanh bị tắt bằng cờ của trình duyệt và cổng debug đang mở.

## Smoke checklist (chạy tay trong cửa sổ Tauri)

- [x] Home hiện shelf thật; mở được Album, Artist, Catalog playlist.
- [x] Phát được audio thật; seek, Next / Previous, Shuffle, Repeat off / all / one. Sau khi sửa: 8/8 lần mở app đều phát và seek được (2 lần gặp phiên bị 403 và tự đổi phiên). Next / Shuffle / Repeat kiểm ở bản trước khi sửa, trong phiên phát được.
- [x] Like, tạo Library playlist, lưu Album, theo dõi Artist; tắt mở lại app vẫn còn.
- [x] Đổi ngôn ngữ, Theme, Accent; tắt mở lại app vẫn giữ.
- [x] Ẩn cửa sổ khi đang phát rồi hiện lại: tiến độ đúng.
- [x] Title bar: thu nhỏ, phóng to, khôi phục, đóng.
- [ ] Chưa kiểm: kéo cửa sổ, double-click title bar, nghe bằng tai, bàn phím và focus ring.

## Hai lỗi đã sửa

1. **Phát nhạc lúc được lúc không.** 6/20 phiên InnerTube đo thử nhận 403 cho mọi URL stream. App giữ một phiên suốt lần chạy nên gặp phiên đó là mọi bài đều lỗi. Nay mỗi URL được thử bằng `Range: bytes=0-`; bị 403 thì bỏ phiên và tạo phiên mới (tối đa 5). Lỗi phát được ghi log `playback failed` (stderr).
2. **Thu nhỏ cửa sổ không dừng cập nhật.** WebView2 vẫn coi trang là `visible`. Nay app ẩn webview khi cửa sổ thu nhỏ, nên `document.hidden` là `true`.

Còn chưa rõ: một lần trước khi sửa, seek tới 70% thì nhạc đứng; sau khi sửa không gặp lại.

## Cần kiểm trên Windows (M2, phần còn lại)

- [ ] Nút previous / play-pause / next trên ảnh thu nhỏ ở taskbar; icon đổi theo trạng thái; còn nguyên sau khi ẩn xuống tray rồi mở lại.
- [ ] Thông báo đổi bài có bìa (bản cài và bản portable).
- [ ] Icon cửa sổ và tray đổi theo Accent.
- [ ] Rút tai nghe / tắt Bluetooth khi đang phát thì pause. Chọn loa khác bằng tay thì không pause. Máy dùng chung một endpoint cho loa và jack thì Windows không báo được.
- [ ] Có cuộc gọi: Windows tự giảm âm Kumo (Sound > Communications, mặc định giảm 80%).
- [ ] Proxy HTTP và SOCKS5, có và không password: Home, ảnh bìa, phát nhạc, lyrics.
- [ ] `tools\portable.ps1`; bản portable ghi vào `.\data`.
- [ ] Gỡ bản cài không xoá `kumo.db` (thư mục cài per-user trùng `%LOCALAPPDATA%\Kumo`).
- [ ] `cargo test --test live -- --ignored upcoming` (MusicBrainz).
- [ ] Nguồn dự phòng: có `yt-dlp.exe` cạnh `kumo.exe` hoặc trên PATH thì bài vẫn phát khi cách đọc chính lỗi.
- [ ] Menu bài > Thông tin bài hát; Library > Nghệ sĩ > Sắp phát hành.
