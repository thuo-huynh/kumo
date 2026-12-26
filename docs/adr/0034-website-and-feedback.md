# Trang web và bảng góp ý: trang tĩnh, góp ý không cần tài khoản

**Status**: accepted

Kumo cần một trang giới thiệu cho người chưa cài, và một chỗ góp ý đơn giản như Canny cho người dùng không có tài khoản GitHub.

## Quyết định

- Trang nằm trong `site/` của repo này, build riêng bằng Vite, không đi vào bản cài. Nó dùng chung token và cách tính màu theme với app (`src/lib/theme.ts`), nên đổi theme trên trang cho ra đúng màu trong app. Ngân sách hiệu năng của ADR-0004 là của app, không áp dụng cho trang này.
- Góp ý nằm trong một Postgres của Supabase, dùng chung với một dự án khác vì gói miễn phí chỉ cho hai dự án. Mọi tên đều bắt đầu bằng `kumo_` để hai bên không đụng nhau. Bảng ở schema `kumo_feedback`, API không đọc được; trang chỉ gọi năm hàm trong `public`. Vì vậy key trong trang là key công khai.
- Không có đăng nhập. Mỗi trình duyệt giữ một id ngẫu nhiên và có một phiếu cho mỗi góp ý.
- Chống spam bằng giới hạn theo giờ cho mỗi địa chỉ IP (5 góp ý, 20 bình luận, 60 lượt phiếu). IP chỉ được giữ ở dạng băm có muối; địa chỉ IPv6 tính theo cả dải /64. Dòng cũ hơn một ngày bị xoá ở lần ghi kế tiếp.
- Góp ý hiện ngay, không chờ duyệt. Người giữ repo đổi trạng thái, trả lời hoặc ẩn trong trang quản lý Supabase (cách làm: `site/README.md`).

## Đã cân nhắc

- GitHub Issues hoặc Discussions làm nơi lưu: không phải nuôi cơ sở dữ liệu, nhưng muốn bỏ phiếu phải có tài khoản GitHub.
- Dùng Canny: có sẵn mọi thứ, nhưng dữ liệu nằm ở dịch vụ khác và giao diện không theo Kumo.
- Đăng nhập bằng email để mỗi người một phiếu: chính xác hơn, nhưng thêm một bước và phải giữ email.

## Hệ quả

- Khách của trang thấy được địa chỉ API và key công khai của cơ sở dữ liệu chung, nên phần của dự án kia cũng phải tự chặn quyền như với trang của chính nó. Muốn tách ra thì chạy lại migration ở dự án mới và chép bốn bảng sang.
- Ai xoá dữ liệu trình duyệt thì bỏ phiếu lại được. Số phiếu là gợi ý thứ tự, không phải kết quả bầu chọn.
- Issue trên GitHub vẫn là nơi theo dõi việc; góp ý được chọn làm thì mở issue riêng.
- Gói miễn phí của Supabase tạm dừng dự án khi lâu không ai dùng; lúc đó trang góp ý báo không kết nối được cho đến khi mở lại.
