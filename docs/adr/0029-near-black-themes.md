# Giao diện gần đen, nhiều theme, thay Night-sky

Người dùng thấy giao diện Night-sky xấu và đã duyệt bản thiết kế mới (23/12/2026): nền gần đen pha hai màu ánh của theme, tiêu đề lớn, đường kẻ mảnh, bìa vuông. Theme mặc định là Volt (Accent `#DDFF47`), màu Night-sky cũ còn lại thành theme "Mây đêm". Quyết định này thay phần màu và bố cục của ADR-0002; font, bộ icon và hình logo giữ nguyên. App đổi dần theo các ticket M5.

**Status**: accepted

**Considered Options**
- Giữ Night-sky và chỉ sửa bố cục: người dùng muốn đổi cả gam màu.
- Cả cửa sổ lấy màu theo bìa, thanh phát là dải màu nổi: đã vẽ thử (54 khung) và bị loại.
- Thanh phát bo tròn nổi trên nền: đã vẽ thử và bị loại; thay bằng lựa chọn kiểu thanh thời gian và âm lượng.

**Consequences**
- Volt và nền ấm là màu gốc của ShadeTube, nên Kumo chấp nhận bớt khác biệt về màu mà ADR-0002 từng muốn tránh.
- Theme chỉ gồm màu. Bo góc, độ đậm ánh, nguồn Accent và phông chữ là cài đặt chung cho mọi theme.
- Ánh nền trôi khi đang phát (24/12/2026, theo ý người dùng, thay "ánh nền là gradient tĩnh"): bảy mảng màu đi quanh khung cửa sổ, mặc định 90 giây một vòng (chỉnh được từ 30 đến 180 giây trong Cài đặt, như bản thiết kế), giảm tốc rồi đứng hẳn trong 1,6 giây khi tạm dừng. Mặc định là kiểu Mây mềm, chỉ đổi `transform` nên trình duyệt tự chạy trên GPU; JavaScript chỉ chạy lúc tăng và giảm tốc. Chọn Đứng yên thì trở lại hai gradient tĩnh. Dừng ngay khi cửa sổ ẩn hoặc bị Now Playing, Visualizer hay Mini player che.
- Kiểu Giọt lava là ngoại lệ của ADR-0004: một canvas rộng 240 px được vẽ lại mỗi khung rồi phóng lên cỡ cửa sổ, vì các giọt dính vào nhau không làm được bằng `transform`. Canvas đó vẽ bằng WebGL, vì tính từng điểm bằng JavaScript tốn thêm khoảng 25% một nhân CPU (đo trong `docs/PERFORMANCE.md`). Máy không có WebGL chạy bằng card đồ họa, hoặc mất nó giữa chừng, thì tính bằng JavaScript như cũ, cho ra cùng một hình. Khi đã đứng lại thì không xin khung nào. Mỗi điểm không vượt độ đậm Glow đang chọn.
- Vì một mảng ánh có thể nằm ngay sau chữ, màu chữ và Accent được tính trên cả hai màu ánh và các màu pha giữa chúng, ở độ đậm đang chọn cộng 8% cho chỗ các mảng chồng nhau. Màu ánh giữ nguyên; chữ phụ và Accent nhạt hoặc đậm hơn khi thiếu tương phản.
- Từ 23/12/2026, theo ý người dùng, thêm hai thứ chuyển động khi đang phát: một vệt sáng chạy quanh viền cửa sổ (một vòng 24 giây) và sóng của thanh thời gian. Cả hai chỉ đổi `transform`, dừng khi tạm dừng hoặc cửa sổ ẩn, đứng yên khi Windows bật giảm chuyển động, và tắt được trong Cài đặt.
- Mọi thứ chuyển động suốt lúc phát (ánh nền, viền sáng, sóng) dùng chung một nhịp khoảng 60 lần một giây, `lib/frames.ts`. Chỉ cần một thứ đổi là cả cửa sổ phải ghép lại, nên để từng thứ chạy theo màn 164 Hz tốn khoảng 25% một nhân CPU (`docs/PERFORMANCE.md`). Kumo đo khoảng cách giữa các khung hình rồi chọn nhịp là một số nguyên khung, và đo lại 4 giây một lần vì Windows tự đổi tần số khi người dùng rời máy; trình duyệt tự chạy chuyển động bằng `steps()` rơi đúng nhịp đó. Màn 60 đến 75 Hz thì chạy liền như thường.
- Đã thử và bỏ: để JavaScript đặt `transform` theo nhịp. Phần ghép hình giảm một nửa, nhưng phần giao diện tốn thêm gần bằng vậy. Bản đầu tiên dùng `steps()` chỉ 25–30 bước một giây, mỗi thứ một nhịp riêng, và nhìn bị giật.
- Accent lấy theo bìa được tăng độ đậm; bìa đen trắng thì dùng Accent của theme. Nét mảnh (thanh, núm, viền) dùng `accent-line`, sáng hơn Accent của chữ ở theme sáng vì chỉ cần tương phản 3:1.
- Mỗi theme phải giữ tương phản 4,5:1 cho chữ thường, kể cả chỗ ánh đậm nhất.
