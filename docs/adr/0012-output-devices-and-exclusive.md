# Thiết bị đầu ra và WASAPI exclusive của engine native

Chọn thiết bị và exclusive chỉ có ở engine native. WebView2 chỉ đổi được thiết bị bằng `setSinkId`, cần xin quyền microphone để thấy tên thiết bị, và không có exclusive.

- **Thiết bị**: Settings giữ `outputDevice` là id endpoint của Windows (id của cpal và của `IMMDevice` giống nhau); trống là theo mặc định. Thiết bị đã nhớ không còn thì mở mặc định, nhưng không quên lựa chọn: cắm lại thì quay về nó.
- **Rút thiết bị đang dùng thì pause**. `win/audio.rs` gửi `Pause` thẳng cho engine (không chờ WebView) rồi báo Player bằng `unplugged`. Player bỏ qua báo này khi âm thanh đang ở điện thoại đã ghép. Lệnh pause của người dùng (media key, tray) vẫn tác động điện thoại.
- **Exclusive** (tắt mặc định): một `Sink` thứ hai bằng crate `wasapi` 0.28, trong `win/exclusive.rs`, chạy trên thread riêng. Engine đọc sample rate của stream rồi mở thiết bị đúng rate đó, thử float 32, 24 trong 32, 24, 16 bit. Bị từ chối thì dùng shared mode và báo một lần. Pause quá 0,5 giây thì trả thiết bị lại cho ứng dụng khác.

**Status**: accepted (chờ kiểm trên Windows)

**Rủi ro**

- Thiết bị theo mặc định bị rút mà còn thiết bị khác: cpal báo giống hệt khi người dùng tự đổi mặc định, nên việc pause dựa vào watcher của Windows. Có thể lọt vài chục ms ra loa.
- Exclusive: volume vẫn nhân trong phần mềm, nên chỉ bit-perfect khi volume 100%, không EQ, không crossfeed.
- Đổi rate giữa hai bài mở lại thiết bị: bài kế chờ bài đang phát ra hết rồi mới mở lại, nên giữa hai rate khác nhau không có gapless, crossfade hay AutoMix.
