# Truy cập YouTube Music và chính sách cache

Catalog M1 là YouTube Music anonymous qua InnerTube. Trước khi build UI sẽ làm spike kiểm chứng các crate mới (`innertube-rs`, `ytmusic-rs` / `ytmusicapi`, `tydle`); nếu không đủ thì fallback `yt-dlp` sidecar cho stream + tự port parser InnerTube của ShadeTube (dùng fixtures `tests/ytmusic/fixtures` làm test). `rustypipe` bị loại vì bản mới nhất từ 04/2025. Metadata được fetch theo trang + cache RAM (TanStack Query, TTL 5–10 phút) + cache đĩa nhẹ, hover prefetch metadata, ảnh lazy + cache đĩa. Audio: URL stream chỉ resolve khi bấm play (LRU vài phút) và prefetch URL bài kế tiếp khi bài hiện tại phát ~50%; byte audio chỉ stream bằng HTTP Range, không lưu đĩa, không preload byte bài kế tiếp ở M1.

**Status**: accepted

**Considered Options**
- Dùng YouTube Data API chính thức: không trả về luồng audio.
- Port toàn bộ logic C++ của ShadeTube ngay: nhiều việc nhất, để dành khi crate không đáp ứng.
- Cache byte audio / preload bài kế tiếp: tốn dữ liệu, để dành cho phase offline/cache sau.

**Consequences**
- Chất lượng phụ thuộc crate bên thứ ba hoặc `yt-dlp`; nếu YouTube thay đổi, có thể phải port thêm parser C++.
- Dùng endpoint không chính thức của YouTube: rủi ro ToS, tự chịu trách nhiệm.
