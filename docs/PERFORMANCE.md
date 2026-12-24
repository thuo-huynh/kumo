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

## CPU khi đang phát (#23)

Đo lại ngày 22/12/2026, nhánh `claude/project-thread-sc0y1f`, cùng máy và cùng cách đo, mỗi lần 30 giây.

| Trạng thái | Trước khi sửa | Sau khi sửa |
| --- | --- | --- |
| Đang phát, cửa sổ đang hiện | 24,0% / 17,6% | 9,4% / 9,5% / 11,3% |
| Đang phát, thu nhỏ | 8,3% | 8,0% (giữa chừng) / 9,3% / 9,8% |
| RAM private khi đang phát | 168–172 MB | 169–170 MB |

- **Tốn nhất:** tiến trình renderer (10,7–14,5% trong 17,6–24%). `timeupdate` đến 4 lần một giây và mỗi lần thanh tiến độ vẽ lại một frame (layerize, raster, ghép hình). Khi chặn vẽ lại, cả cây process còn 6,4%.
- **Đã sửa:** `Progress` chỉ vẽ lại khi sang giây mới. Lyrics, SponsorBlock, taskbar và Media Session vẫn nhận đủ 4 lần một giây.
- **Phần còn lại, chưa hạ được:** khoảng 6–10% là Chromium giải mã và xuất âm thanh (thread `Media`, `AudioOutputDevice`, tiến trình audio), vẫn chạy khi không vẽ gì. Muốn thấp hơn nữa phải bỏ đường âm thanh của WebView2. Mục tiêu dưới 10% đạt sát nút khi cửa sổ hiện: dao động 9–11%.
- **Tính năng mới của M2:** idle sau 45 giây, đo 60 giây: 1,0%, 115 MB (bản PR #21: 0,6%, 114 MB). Số đang phát ở bảng trên đo trên bản đã gộp đủ tính năng mới.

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

- [ ] Nút previous / play-pause / next trên ảnh thu nhỏ ở taskbar; icon đổi theo trạng thái; còn nguyên sau khi ẩn xuống tray rồi mở lại. Đã thử bằng cách gửi `THBN_CLICKED` cho cửa sổ (trước và sau khi ẩn xuống tray): cả ba lệnh đều chạy. Chưa nhìn thấy nút và icon trên taskbar.
- [x] Thông báo đổi bài có bìa (bản cài và bản portable). Toast trong lịch sử thông báo có ảnh bìa ở cả hai bản (trước đó thiếu bìa vì xin cỡ 256px mà cache từ chối; đã sửa).
- [x] Icon cửa sổ và tray đổi theo Accent. Icon cửa sổ đổi màu theo bìa; icon tray dùng chung đoạn mã, chưa nhìn tận mắt.
- [ ] Rút tai nghe / tắt Bluetooth khi đang phát thì pause. Chọn loa khác bằng tay thì không pause. Máy dùng chung một endpoint cho loa và jack thì Windows không báo được.
- [ ] Có cuộc gọi: Windows tự giảm âm Kumo (Sound > Communications, mặc định giảm 80%).
- [x] Proxy HTTP và SOCKS5, có và không password: Home, ảnh bìa, phát nhạc, lyrics. Thử với proxy nội bộ: cả bốn cấu hình đều chạy, mọi kết nối đi qua proxy; sai password thì báo lỗi mạng và không kết nối thẳng.
- [x] `tools\portable.ps1` (nay là `tools\build.ps1`); bản portable ghi vào `.\data`.
- [x] Gỡ bản cài không xoá `kumo.db` (thư mục cài per-user trùng `%LOCALAPPDATA%\Kumo`). Cài `/S`, chạy, gỡ `/S`: `kumo.db` còn nguyên.
- [x] `cargo test --test live -- --ignored upcoming` (MusicBrainz). Đạt ở lần chạy cuối; trước đó MusicBrainz trả 503 (máy chủ bận) nhiều lần.
- [ ] Nguồn dự phòng: có `yt-dlp.exe` cạnh `kumo.exe` hoặc trên PATH thì bài vẫn phát khi cách đọc chính lỗi. Chưa thử: máy không có `yt-dlp`.
- [ ] Menu bài > Thông tin bài hát; Library > Nghệ sĩ > Sắp phát hành. Hộp thông tin bài hát hiện đúng. Màn Sắp phát hành hiện nút và báo lỗi mạng khi MusicBrainz bận; chưa thấy danh sách kết quả.

## Engine native (M3, #61–#64)

**Native là mặc định từ 24/12/2026**, theo ý người dùng sau khi nghe bằng engine này trên Windows. Bảng và checklist dưới đây vẫn chưa điền, nên WebView2 còn lại trong Cài đặt làm đường lui. Máy đã lưu cài đặt từ trước giữ engine đã lưu.

Đo như phần đầu file (cả cây process, CPU theo % một nhân trong 30 giây, RAM private working set), cùng một bài, chọn engine trong Settings. Tắt tiếng bằng Volume Mixer của Windows: cờ tắt tiếng của trình duyệt không tác động engine native.

| Chỉ số | WebView2 | Native |
| --- | --- | --- |
| CPU đang phát, cửa sổ hiện | | |
| CPU đang phát, thu nhỏ | | |
| CPU khi pause (sau 5 giây) | | |
| RAM private đang phát | | |
| RAM private đang phát bài dài 1 giờ | | |

Số duy nhất đo được trên Linux (máy cloud): giải mã Opus chạy 469× thời gian thực, tức khoảng 0,2% một nhân cho riêng phần decode. Không phải số của cả engine và không phải số Windows.

Đo ngày 2026-12-23 trên Windows 11 cùng với video (ADR 0021), cửa sổ hiện, đang phát: WebView2 9,1% và 11,7% CPU, 242 MB; native 14,4% CPU, 197 MB. Thu nhỏ với video đang bật: 4,7% và 5,8%. Mỗi số chỉ đo một hai lần, nên bảng trên vẫn để trống.

### Smoke checklist engine native

- [ ] Phát, pause, seek gần và xa, volume, mute, Next / Previous, Repeat one, hết Queue. Bài Opus và bài AAC. Không có tiếng nổ / lách cách.
- [ ] Đổi engine khi đang phát: nhạc tiếp đúng chỗ, không phát đôi.
- [ ] Media keys và flyout media của Windows: tên bài, ảnh bìa, play / pause, next, previous, kéo thanh vị trí. Đổi về WebView2 thì chỉ còn một mục.
- [ ] Mini player, tray, nút taskbar, thanh tiến độ taskbar, thông báo đổi bài.
- [ ] SponsorBlock bỏ qua đoạn; lyrics chạy đúng nhịp.
- [ ] Ẩn xuống tray rồi để tự sang bài.
- [ ] Rút tai nghe khi đang phát thì pause, không kịp phát ra loa. Đổi loa mặc định bằng tay thì nhạc sang loa mới. Sleep / resume máy.
- [ ] Thiết bị 44,1 kHz, 48 kHz và thiết bị nhiều kênh.
- [ ] Ngắt mạng giữa bài: hiện đang tải rồi báo lỗi mạng; có mạng lại thì Retry phát được.
- [ ] Để pause quá 6 giờ (URL hết hạn) rồi seek xa: phát tiếp đúng chỗ.
- [ ] Proxy HTTP và SOCKS5: phát được bằng engine native.
- [ ] Không có file âm thanh nào sinh ra trong thư mục dữ liệu hay `%TEMP%`.

## Thiết bị ra và WASAPI exclusive (#70, #71)

Chưa chạy trên Windows. Chọn engine native.

- [ ] Danh sách thiết bị trong Settings đổi ngay khi cắm / rút USB, jack, Bluetooth.
- [ ] Chọn một thiết bị khác mặc định: nhạc chuyển sang đó, đúng chỗ. Đổi mặc định của Windows: nhạc không chuyển.
- [ ] Rút thiết bị đang dùng (chọn tay, và theo mặc định): pause, không lọt tiếng ra loa. Cắm lại thiết bị đã nhớ rồi Play: phát trên nó.
- [ ] Đang phát trên điện thoại đã ghép, rút tai nghe của máy tính: điện thoại vẫn phát.
- [ ] Bật exclusive: bài AAC (44,1 kHz) và Opus (48 kHz) làm thiết bị đổi đúng rate (xem DAC). Tiếng của ứng dụng khác im khi đang phát, có lại sau khi pause.
- [ ] Thiết bị tắt "Allow applications to take exclusive control", hoặc đang bị ứng dụng khác giữ: phát shared mode và có thông báo.
- [ ] Exclusive với thiết bị 16, 24 và 32 bit: không méo, không lách cách khi seek, pause, chuyển bài.

## Visualizer (#90)

Chưa đo CPU: cần Windows và âm thanh thật. Engine chỉ tính phổ (30 lần một giây, 48 dải) và giao diện chỉ vẽ khi Visualizer đang mở, đang phát, cửa sổ hiện và không bật giảm chuyển động. Từ 24/12/2026 giao diện vẽ theo tần số màn hình thay vì 30 lần một giây, bỏ bớt khung khi cách nhau dưới 8 ms (màn 164 Hz vẽ 82 lần); khi tạm dừng thì vẽ tới lúc hình hạ hết rồi dừng hẳn. Aurora vẽ bằng WebGL: màn sáng ở cỡ rộng tối đa 720 px, cảnh ở cỡ cửa sổ, nên cần đo cả GPU. Đo như phần đầu file, engine native, cả cây process, CPU theo % một nhân trong 30 giây.

| Trạng thái | CPU |
| --- | --- |
| Đang phát, không mở Visualizer | |
| Spectrum | |
| Ring | |
| Wave | |
| Aurora | |
| Visualizer mở, pause (sau 5 giây) | |
| Visualizer mở, thu nhỏ | |

- [ ] Bốn kiểu vẽ theo Accent, khớp với tai nghe (không sớm hay trễ thấy rõ).
- [ ] Mở thì cửa sổ toàn màn hình, đóng (nút hoặc Esc) thì về như cũ.
- [ ] Bật "giảm chuyển động" của Windows: hình đứng yên.

## Giao diện mới M5 (#171)

**Chưa đạt mục tiêu** (CPU khi phát không cao hơn trước M5, RAM tăng không quá 10%).

Đo ngày 24/12/2026 trên Windows, bản release, màn hình khoảng 166 hình một giây, theme Volt, trang Album, cùng một bài, tắt tiếng, League client mở ở nền. Cả cây process, CPU theo % một nhân. Trước M5 là c456057, M5 là f61ca31.

| Trạng thái | Trước M5 (WebView2) | M5 (Native, mặc định) | M5 (WebView2) |
| --- | --- | --- | --- |
| CPU khi đang phát | 7,9 / 7,5 / 6,5% | 58,3 / 53,0% | 55,8% |
| RAM khi đang phát | 174 / 173 / 169 MB | 193 / 197 MB | 200 MB |
| CPU khi không phát | 0,3% | 0,3% | |
| RAM khi không phát | 137 MB | 151 MB | |

Những lượt mà trang tụt còn 1 hình một giây đã bị bỏ. Sau đó đo từng hiệu ứng trong một lần mở app, mỗi lượt 20 giây, engine Native, đang phát:

| Cài đặt | CPU |
| --- | --- |
| Mặc định, trang Album | 34,7 / 30,4% |
| Mặc định, Trang chủ | 29,2% |
| Tắt viền sáng | 31,1% |
| Tắt viền sáng, thanh tua thẳng | 28,9% |
| Tắt viền sáng, thanh tua thẳng, ánh nền đứng yên | 5,4% |

- Chưa rõ vì sao cùng cài đặt mặc định mà lần đầu 53–58%, lần sau 30–35%.
- Một hiệu ứng còn chuyển động là đủ để cả cửa sổ bị ghép lại liên tục; tắt từng cái gần như không giảm, tắt hết mới giảm. Ở mặc định, tiến trình GPU chiếm 17–20% và renderer 10–11%.

- [ ] Icon app màu lime ở taskbar, installer và khay; icon khay một màu đổi theo nền taskbar sáng / tối.
- [ ] Kéo cửa sổ bằng thanh tiêu đề và bằng bìa của Mini player; đủ ba cỡ.
- [ ] Đổi Windows sang nền sáng / tối khi chọn "Theo Windows": Kumo đổi theo.
- [ ] Bốn mức âm lượng với engine Native: đổi khi đang phát, Very loud không rè.
- [x] Cỡ giao diện 80% và 150%: không mất nút, không cắt chữ. Chỉ thử trong Chromium với dữ liệu mẫu, chưa thử trên Windows.
- [x] Đi hết app chỉ bằng bàn phím: tới được mọi nút, đóng hộp thoại thì về đúng chỗ cũ. Chỉ thử trong Chromium với dữ liệu mẫu.
- [x] Thanh bên thu gọn thẳng hàng; thanh tiêu đề cùng màu với Visualizer (kiểu Spectrum, Volt và Giấy).
- [x] Phím tắt toàn hệ thống khi chương trình khác giữ Ctrl+Alt+Space: công tắc vẫn bật, nêu đúng tổ hợp; Ctrl+Alt+→ và ← đổi bài khi Kumo thu nhỏ; mở lại vẫn vậy.
- [x] Blend qua file: lưu vào Downloads, mở lại ra kết quả.

## Ánh màu nền chuyển động (#189)

Đo ngày 24/12/2026 trên Windows, bản release của commit a291ffe (dòng WebGL: 210c0f2), theme và ánh nền mặc định, Trang chủ, cửa sổ 1440×900, vẽ khoảng 130 hình một giây. Cộng mọi tiến trình của Kumo, mỗi ô đo một lần khoảng 30 giây, CPU theo % một nhân.

| Kiểu | Đang phát | 5 giây sau khi pause | Đang phát, thu nhỏ |
| --- | --- | --- | --- |
| Mây mềm | CPU 34,9%, GPU 13,5% | CPU 0,3%, GPU gần 0 | CPU 2,1%, GPU gần 0 |
| Giọt lava, tính bằng JavaScript | CPU 55,2%, GPU 11,1% | CPU 0,1%, GPU gần 0 | CPU 2,8%, GPU gần 0 |
| Giọt lava, WebGL | CPU 48,9%, GPU 6,8% | CPU 0,4%, GPU gần 0 | CPU 2,6%, GPU gần 0 |
| Đứng yên | CPU 30,4%, GPU 3,6% | CPU 0,1%, GPU gần 0 | CPU 2,5%, GPU gần 0 |

Trong lần đo của bản WebGL, khi đang phát: Mây mềm 34,2%, Đứng yên 27,3%. Hai lần đo chênh nhau vài phần trăm là dao động.

- Giọt lava nặng hơn hẳn nên được chuyển sang WebGL. CPU giảm từ 55% xuống 49%, vẫn hơn Mây mềm khoảng 15%: phần còn lại là việc vẽ lại canvas mỗi khung.
- Phần lớn CPU đến từ thanh tua gợn sóng và viền sáng, không phải ánh nền. Cái nào còn chạy thì cả cửa sổ vẫn được ghép lại khoảng 130 lần một giây. Bản 0.1.0 cũng vậy.

| Đứng yên, đang phát | CPU | GPU |
| --- | --- | --- |
| Thanh sóng và viền sáng | 27,3% | 3,5% |
| Tắt viền sáng | 25,4% | 2,0% |
| Tắt viền sáng, thanh tua thẳng | 3,8% | 0,1% |

- So từng khung hình khi đổi cỡ cửa sổ và khi mở, đóng Now Playing 3 lần: không khung nào chớp hay trống. Mây mềm khựng một lần 113 ms khi đổi cỡ và một lần 99 ms khi mở, đóng Now Playing; Giọt lava lâu nhất 24 ms.
- [ ] Đổi Windows giữa nền sáng và tối khi chọn Theo Windows: màu đổi theo.
- [x] Mở, đóng Visualizer và Mini player 3 lần với Giọt lava: không nháy, không trống nền.

## Một nhịp chung cho mọi chuyển động (#191)

Đo ngày 24/12/2026, cùng máy và cách đo như trên, máy để yên, mỗi số một lượt khoảng 30 giây. Trước là 210c0f2, sau là e206c5a.

| Đang phát | CPU trước | CPU sau | GPU trước | GPU sau |
| --- | --- | --- | --- | --- |
| Mây mềm | 31,5 / 32,4 / 37,0% | 31,0 / 25,1% | 14–15% | 10% |
| Đứng yên | 30,0 / 30,2% | 22,8 / 25,1% | 4% | 2% |
| Giọt lava | 40,2 / 47,3% | 33,0 / 34,3% | 11% | chưa ghi |

- Pause và thu nhỏ không đổi: dưới 1% và 5–6%.
- Khi có người dùng máy, trang vẽ khoảng 165 khung một giây thay vì 130, và bản trước tốn 74–117% (một lượt, có thể lẫn việc khác). Bản sau chưa đo CPU lúc này; số lần vẽ giảm từ 165 còn 56 một giây.
- Bản sau: trung bình 18 ms một lần vẽ, 95% dưới 20 ms, 99% dưới 24 ms, lâu nhất 57 ms. Sau 4 phút vẫn 56 lần một giây. Hai cạnh của viền sáng ở góc có lúc lệch nhau tới 3,4 px.
- [ ] Rời máy vài phút rồi dùng lại: nhịp theo kịp tần số mới, không giật.
