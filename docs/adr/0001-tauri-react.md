# Dùng Tauri 2 + React cho Kumo

Kumo là app desktop Windows trước, cần thư viện file local, audio, tray, media keys… mà web thuần không làm được, đồng thời muốn tốc độ phát triển nhanh và hệ sinh thái UI phong phú. Chọn Tauri 2 (backend Rust) + React 19 + TypeScript + Vite (static, không Next.js) vì exe nhỏ, dùng WebView2 có sẵn của Windows, và UI React tách riêng có thể dùng lại cho phone remote sau này.

**Status**: accepted

**Considered Options**
- Electron: bundle Chromium riêng, nặng hơn nhiều (~150 MB, RAM cao hơn).
- Next.js web app: không làm được local files, offline, media keys, tray; SSR không có ích cho desktop app.
- UI native Rust (egui/slint/iced/GPUI): nhẹ nhất nhưng chậm phát triển và mất hệ sinh thái React.

**Consequences**
- Kumo nặng hơn ShadeTube lúc chạy (RAM/CPU/khởi động) do WebView2 — xem ADR-0004.
- Máy Windows 10 chưa có WebView2 phải cài runtime; Windows 11 có sẵn.
- Nhắm Windows trước; macOS/Linux để sau.
