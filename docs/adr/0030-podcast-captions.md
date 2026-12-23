# Lời thoại podcast lấy từ phụ đề YouTube khi feed không có

**Status**: accepted

## Bối cảnh

Rất ít feed có `podcast:transcript`. Ví dụ The Bite size Japanese Podcast có 777 tập và không tập nào có. Nhiều podcast lại đăng cùng bản ghi đó lên YouTube, kèm phụ đề. Đo ngày 2026-12-23 trên tập 753 của podcast này: phụ đề do kênh đăng khớp với tiếng của feed, lệch khoảng 0,05 giây từ đầu tới cuối.

## Quyết định

- Transcript của feed luôn được dùng trước. Chỉ khi feed không có, Kumo mới tìm tập đó trên YouTube bằng tên Show và tên tập.
- Chỉ tìm khi người dùng mở tab Lời thoại, hoặc khi tải tập về máy. Audiobook không tìm.
- Một video được coi là cùng tập khi dài bằng nhau (lệch tối đa 2 giây), tên giống ít nhất 80% theo cặp chữ cái liền nhau (dùng được cho tiếng Nhật, tiếng Trung), và không mang số tập khác. Bản dài ngắn khác nhau làm lệch mọi dòng, nên thà không có còn hơn sai.
- Chọn phụ đề đúng ngôn ngữ đang nói, bản do người viết trước, bản máy nghe sau. Không dùng bản dịch.
- Không đăng nhập, không cookie. YouTube từ chối thì báo cho người dùng và cho thử lại.
- Phụ đề tìm được giữ trong `episode_texts` cùng id video (`captions_of`), và giao diện ghi rõ nguồn. Kết quả "không có" thì không giữ, vì phụ đề hay được thêm sau vài ngày.

## Hệ quả

- YouTube nhận được tên Show và tên tập khi mở tab Lời thoại.
- Podcast chèn quảng cáo riêng cho từng người nghe có độ dài khác bản YouTube, nên thường sẽ không tìm thấy.

## Đã cân nhắc

Nhận dạng giọng nói ngay trên máy: dùng được cho mọi podcast, nhưng phải tải mô hình lớn và tốn CPU trong lúc nghe.
