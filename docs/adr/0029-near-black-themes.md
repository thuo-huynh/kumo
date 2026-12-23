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
- Ánh nền là gradient tĩnh và thanh thời gian gợn sóng đứng yên, để giữ ngân sách của ADR-0004.
- Mỗi theme phải giữ tương phản 4,5:1 cho chữ thường, kể cả chỗ ánh đậm nhất.
