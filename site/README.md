# Trang web của Kumo

Trang giới thiệu (`/`) và bảng góp ý (`/gop-y`). Lý do của các lựa chọn: [ADR-0034](../docs/adr/0034-website-and-feedback.md).

```powershell
npm run site        # http://localhost:1430, góp ý mẫu trong một Postgres chạy ngay trong tiến trình
npm run site:build  # ra site/dist
npx vitest run site
```

## Đưa lên mạng

1. Tạo dự án Supabase và chạy file trong `supabase/migrations/`.
2. Tạo dự án Vercel từ repo này. `vercel.json` ở gốc repo đã có lệnh build.
3. Đặt hai biến môi trường trên Vercel: `VITE_SUPABASE_URL` (`https://….supabase.co`) và `VITE_SUPABASE_KEY` (publishable key). Cả hai đều công khai. Thiếu chúng thì `/gop-y` chỉ dẫn sang GitHub.

## Quản lý góp ý

Mở Table Editor của Supabase, chọn schema `feedback`:

- `ideas.status`: `open` (Đang xem), `planned` (Sẽ làm), `doing` (Đang làm), `done` (Đã có), `declined` (Chưa làm).
- `ideas.reply`: câu trả lời hiện dưới tên Kumo.
- `ideas.hidden`, `comments.hidden`: đặt `true` để ẩn spam mà không xoá.

## Ảnh

Ảnh trong `public/img` chụp từ app thật với dữ liệu mẫu. `home-<theme>.webp` có đủ 12 theme; thêm theme mới vào app thì thêm ảnh và một ô chọn trong `index.html`.
