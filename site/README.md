# Trang web của Kumo

Trang giới thiệu (`/`) và bảng góp ý (`/gop-y`). Lý do của các lựa chọn: [ADR-0034](../docs/adr/0034-website-and-feedback.md).

```powershell
npm run site        # http://localhost:1430, góp ý mẫu trong một Postgres chạy ngay trong tiến trình
npm run site:build  # ra site/dist
npx vitest run site
```

## Đưa lên mạng

1. Chọn dự án Supabase (hiện dùng chung một dự án có sẵn) và chạy file trong `supabase/migrations/`.
2. Ghi địa chỉ API và publishable key vào `.env.production`. Cả hai đều công khai. Thiếu chúng thì `/gop-y` chỉ dẫn sang GitHub.
3. Tạo dự án Vercel từ repo này (đã có: dự án `kumo`). `vercel.json` ở gốc repo đã có lệnh build và thay cho preset chọn trên Vercel.

Từ đó mỗi lần `main` đổi, trang tự cập nhật. Mỗi nhánh được push có một bản xem trước riêng, nhưng bản đó dùng chung dữ liệu góp ý thật, nên nhớ xoá những gì đăng thử.

## Quản lý góp ý

Mở Table Editor của Supabase, chọn schema `kumo_feedback`:

- `ideas.status`: `open` (Đang xem), `planned` (Sẽ làm), `doing` (Đang làm), `done` (Đã có), `declined` (Chưa làm).
- `ideas.reply`: câu trả lời hiện dưới tên Kumo.
- `ideas.hidden`, `comments.hidden`: đặt `true` để ẩn spam mà không xoá.

## Ảnh

Ảnh trong `public/img` chụp từ app thật với dữ liệu mẫu. `home-<theme>.webp` có đủ 12 theme; thêm theme mới vào app thì thêm ảnh và một ô chọn trong `index.html`.
