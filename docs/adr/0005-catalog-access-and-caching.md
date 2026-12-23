# Truy cập YouTube Music và chính sách cache

Catalog M1 là YouTube Music anonymous qua InnerTube. Trước khi build UI sẽ làm spike kiểm chứng các crate mới (`innertube-rs`, `ytmusic-rs` / `ytmusicapi`, `tydle`); nếu không đủ thì fallback `yt-dlp` sidecar cho stream + tự port parser InnerTube của ShadeTube (dùng fixtures `tests/ytmusic/fixtures` làm test). `rustypipe` bị loại vì bản mới nhất từ 04/2025.

**Kết quả spike (21/12/2026, chạy live từ máy dev)**:
- Catalog: **`ytmusic-rs` 0.1.1** (import tên `ytmusicapi`) — `search` (Songs, 20 kết quả) và `get_home` (2 shelves) chạy được, không cần đăng nhập. `ytmusicapi` 0.5.0 bị loại vì chỉ có playlist/library + metadata bài, thiếu home/search/artist/album.
- Stream: **`innertube-rs` 0.14.1** — `get_video_info` và `get_stream_url` (audio-only, chất lượng cao nhất) trả URL `googlevideo.com`; tải thử Range `bytes=0-2047` được `206 Partial Content`, `content-type: audio/webm`. Crate nhúng QuickJS (`rquickjs`) để giải mã chữ ký, không cần subprocess.
- `tydle` không chọn làm chính vì phần giải mã chữ ký cần Deno runtime bên ngoài.
- Fallback `yt-dlp` sidecar vẫn giữ làm dự phòng khi YouTube đổi API. Metadata được fetch theo trang + cache RAM (TanStack Query, TTL 5–10 phút) + cache đĩa nhẹ, hover prefetch metadata, ảnh lazy + cache đĩa. Audio: URL stream chỉ resolve khi bấm play (LRU vài phút) và prefetch URL bài kế tiếp khi bài hiện tại phát ~50%; byte audio chỉ stream bằng HTTP Range, không lưu đĩa, không preload byte bài kế tiếp ở M1.

**Status**: accepted. Quy tắc "không preload byte" được ADR-0006 thay đổi cho engine native.  Quy tắc "không lưu đĩa" được ADR-0023 thay.

**Considered Options**
- Dùng YouTube Data API chính thức: không trả về luồng audio.
- Port toàn bộ logic C++ của ShadeTube ngay: nhiều việc nhất, để dành khi crate không đáp ứng.
- Cache byte audio / preload bài kế tiếp: tốn dữ liệu, để dành cho phase offline/cache sau.

**Consequences**
- Chất lượng phụ thuộc crate bên thứ ba hoặc `yt-dlp`; nếu YouTube thay đổi, có thể phải port thêm parser C++.
- Dùng endpoint không chính thức của YouTube: rủi ro ToS, tự chịu trách nhiệm.
