/** Made-up ideas for `npm run site`. Never sent to the real board. */
export const SAMPLES = `
insert into kumo_feedback.ideas (title, body, kind, author, status, reply, created_at) values
 ('Hẹn giờ tắt nhạc', 'Mình hay nghe trước khi ngủ. Muốn chọn 15, 30, 60 phút hoặc hết bài thì dừng, và nhạc nhỏ dần chứ đừng tắt phụt.', 'feature', 'Minh An', 'planned', 'Có trong danh sách rồi. Bản đầu sẽ có hẹn theo phút và dừng khi hết bài.', now() - interval '9 days'),
 ('Kéo thả nhiều bài cùng lúc vào playlist', 'Giữ Ctrl chọn vài bài rồi kéo một lần.', 'improve', '', 'doing', null, now() - interval '6 days'),
 ('Thư mục cho playlist', 'Mình có hơn 60 playlist nên thanh bên dài quá.', 'feature', 'Khánh', 'open', null, now() - interval '3 days'),
 ('Mini player nhớ vị trí khi dùng hai màn hình', 'Rút màn hình phụ rồi cắm lại thì cửa sổ nhỏ nhảy về màn hình chính.', 'bug', 'tuấn', 'open', null, now() - interval '1 day'),
 ('Xem trước bài hát mà không đổi hàng đợi', '', 'feature', '', 'done', 'Có từ bản 0.3.0: giữ chuột vào bài để nghe thử 20 giây.', now() - interval '20 days'),
 ('Bản cho Android', 'Nghe trên điện thoại không cần mở máy tính.', 'feature', 'Vy', 'declined', 'Hiện Kumo chỉ làm cho Windows. Bạn vẫn dùng điện thoại làm remote được.', now() - interval '14 days');
insert into kumo_feedback.votes (idea_id, voter)
 select i.id, gen_random_uuid() from kumo_feedback.ideas i, generate_series(1, (array[24, 17, 11, 4, 9, 13])[i.id]);
insert into kumo_feedback.comments (idea_id, body, author, created_at) values
 (1, 'Thêm nút "hết album thì dừng" nữa thì đẹp.', 'Khánh', now() - interval '7 days'),
 (1, 'Ủng hộ phần nhỏ dần.', '', now() - interval '2 days'),
 (3, 'Kéo playlist vào nhau để tạo thư mục, giống trên điện thoại.', 'Vy', now() - interval '1 day');
`;
