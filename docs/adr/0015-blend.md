# Blend đi qua phòng Jam, chỉ gửi tóm tắt gu

**Status**: accepted

- Blend chỉ làm trong một phòng Jam có đúng hai người (ADR-0008). Mỗi người bấm đồng ý; chưa đủ hai thì không tạo gì. Ai vào hoặc ra phòng thì sự đồng ý trước đó bị bỏ.
- Khách chỉ gửi **tóm tắt gu**: tối đa 30 Artist và 50 Track hàng đầu với trọng số tương đối (cao nhất là 1). Không có thời điểm, số lần nghe hay lịch sử thô; thứ bị chặn, Snooze, explicit (nếu ẩn) và phần trước lần đặt lại gu không nằm trong đó.
- Host tính playlist và điểm rồi gửi lại, nên hai bên thấy cùng kết quả. Điểm = 70% cosine theo Artist + 30% cosine theo Track.
- Tóm tắt được mã hoá bằng khoá phòng: ai có mã mời và nghe broker đều đọc được. Giới hạn hai người là để tránh gửi nhầm, không phải bảo mật trước người đã có mã.

**Chưa làm**: trao đổi qua file (spec cho phép Jam hoặc file). Chưa đối chiếu được cách ShadeTube làm: repo này chỉ có một dòng mô tả trong `docs/FEATURES.md`.
