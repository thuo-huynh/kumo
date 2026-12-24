# Ngân sách hiệu năng và quy tắc tối ưu

Kumo dùng WebView2 nên nặng hơn ShadeTube (native Direct2D) về RAM, CPU khi animation và thời gian khởi động. Để không phình thêm, các quy tắc sau áp dụng ngay từ M1: virtualize mọi danh sách dài (`@tanstack/react-virtual`); ảnh bìa request đúng kích thước hiển thị + lazy + cache đĩa/LRU; Now Playing dùng gradient sinh từ màu bìa thay vì `backdrop-filter` trên mảng lớn; tách store tiến độ phát khỏi Queue/Library; không timer/rAF/animation khi pause hoặc cửa sổ ẩn; chỉ animate `transform`/`opacity`; lazy-load route; release profile LTO/strip/panic=abort; dùng WebView2 evergreen (không bundle fixed runtime).

**Status**: accepted

**Consequences**
- Mỗi mốc phải đo: RAM private cả cây process, thời gian tới interactive, CPU idle / đang phát / có lyrics; ghi số vào docs.
- Kỳ vọng: RAM ~100–200 MB (ShadeTube ~80 MB ở Now Playing), idle ~0–0,3%, khởi động ~0,5–1 s.
- Ngoại lệ của "chỉ animate `transform`/`opacity`": canvas nhỏ của ánh nền kiểu Giọt lava và canvas của Visualizer, chỉ khi đang phát (ADR-0029).
- Không hack cờ nội bộ WebView2; muốn ngang ShadeTube tuyệt đối phải đổi UI native Rust (đã loại ở ADR-0001).
