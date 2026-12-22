# Crossfeed và hiệu chỉnh tai nghe là hai `Processor` riêng

Chỉ có ở engine native. Thứ tự trên đường ra: hiệu chỉnh, (equalizer), crossfeed.

- **Profile**: đọc GraphicEQ và ParametricEQ của AutoEq và cấu hình Equalizer APO (`Preamp`, `Filter` PK/LS/HS/LP/HP/NO, `GraphicEQ`). Dòng không làm theo được (`Include`, `Convolution`, từng kênh riêng…) là lỗi kèm số dòng, không bỏ qua im lặng. Database giữ nguyên văn file.
- **Filter**: biquad RBJ của riêng phần này, không dùng chung với Equalizer 10 dải. GraphicEQ được khớp bằng 31 filter peak một phần ba quãng tám (sai số dưới 1 dB trên fixture).
- **Gắn với thiết bị** theo id thiết bị đang mở; engine mở thiết bị nào thì lấy profile của thiết bị đó. Đổi profile thì chuyển dần trong 20 ms.
- **Crossfeed**: một phần (0,3) âm trầm dưới 700 Hz đi sang tai kia; tín hiệu giống nhau ở hai kênh không đổi.

**Status**: accepted (chưa nghe thử)
