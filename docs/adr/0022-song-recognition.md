# Nhận diện bài hát: dấu vân tay kiểu Shazam, gửi tới máy chủ Shazam

Người dùng bấm nút, Kumo nghe micro hoặc tiếng của máy rồi hỏi Shazam đó là bài gì.

## Nguồn

- **AcoustID / Chromaprint**: miễn phí và chính thức, nhưng dành cho nguyên file nhạc, không cho đoạn thu qua micro.
- **ACRCloud, AudD**: chính thức, cần khóa API có trả tiền. Một app mã mở không giữ kín được khóa.
- **Shazam không chính thức**: không cần khóa. Đây là cách SongRec và ShadeTube dùng. **Chọn cách này.**

## Rủi ro

- Không có thỏa thuận với Shazam (Apple): giao thức có thể đổi hoặc bị chặn bất cứ lúc nào. Khi đó chỉ nút nhận diện báo lỗi, phần còn lại của Kumo không ảnh hưởng.
- `Recognizer` là một trait, nên đổi sang dịch vụ có khóa của người dùng chỉ phải thay một chỗ.
- SongRec là GPL. `fingerprint.rs` tự viết theo mô tả định dạng, không chép mã; hằng số của định dạng thì buộc phải giống để máy chủ đọc được.

## Riêng tư

- Chỉ ghi khi người dùng bấm nút trong hộp thoại. Có chấm đỏ và chữ "Đang ghi âm…". Đóng hộp thoại hoặc bấm Dừng là ngừng ghi.
- Bản ghi nằm trong bộ nhớ, tối đa 12 giây, không ghi ra đĩa và không gửi đi.
- Chỉ gửi dấu vân tay (các đỉnh phổ, không dựng lại được âm thanh). Vị trí gửi là 0, múi giờ là UTC, mỗi lần hỏi một mã ngẫu nhiên. Shazam vẫn thấy địa chỉ IP.
- Im lặng thì không gửi gì.

## Cách nghe

Hỏi sau 4, 8 rồi 12 giây, dừng ngay khi có kết quả. Tiếng của máy dùng WASAPI loopback qua cpal, nên chỉ có trên Windows.

## Đã thử

Ngày 2026-12-23, máy chủ Shazam thật nhận đúng 4/4 đoạn nghe thử 8 giây (Hello, Nơi Này Có Anh, Bohemian Rhapsody, Idol). Một đoạn thu ở 48 kHz, trộn thêm tiếng ồn, cũng nhận đúng. Đây là file nhạc, không phải thu qua micro.

**Status**: accepted (chờ thử micro và tiếng của máy trên Windows)
