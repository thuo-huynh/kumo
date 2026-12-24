# Blend đi qua phòng Jam hoặc qua file, chỉ gửi tóm tắt gu

**Status**: accepted

- Trong Jam, phòng phải có đúng hai người (ADR-0008). Mỗi người bấm đồng ý; chưa đủ hai thì không tạo gì. Ai vào hoặc ra phòng thì sự đồng ý trước đó bị bỏ.
- Khách chỉ gửi **tóm tắt gu**: tối đa 30 Artist và 50 Track hàng đầu với trọng số tương đối (cao nhất là 1). Không có thời điểm, số lần nghe hay lịch sử thô; thứ bị chặn, Snooze, explicit (nếu ẩn) và phần trước lần đặt lại gu không nằm trong đó.
- Host tính playlist và điểm rồi gửi lại, nên hai bên thấy cùng kết quả. Điểm = 70% cosine theo Artist + 30% cosine theo Track.
- Tóm tắt được mã hoá bằng khoá phòng: ai có mã mời và nghe broker đều đọc được. Giới hạn hai người là để tránh gửi nhầm, không phải bảo mật trước người đã có mã.

- **Qua file** (từ 0.2.1): mỗi người lưu một file JSON (`format: "kumo-taste"`, `version: 1`) chỉ gồm tên tự đặt và đúng tóm tắt gu ở trên, rồi tự gửi cho nhau. Nhập file của người kia thì Kumo tính Blend ngay trên máy; không có mạng và không đụng tới Library cho tới khi bấm lưu. Lưu file là sự đồng ý của người gửi. File không mã hoá, nên ai có file đều đọc được tóm tắt.
- File là dữ liệu của người lạ: tối đa 1 MB, sai định dạng hoặc phiên bản thì từ chối, còn lại được làm sạch như tin nhắn trong Jam.
- Blend cho biết mỗi Track đến từ gu của ai và Artist nào cả hai cùng nghe. Phòng có Kumo cũ hơn 0.2.1 thì không có phần này.

Chưa đối chiếu được cách ShadeTube làm: repo này chỉ có một dòng mô tả trong `docs/FEATURES.md`.
