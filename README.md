# Kumo

Trình phát nhạc desktop cho Windows: nghe catalog YouTube Music không cần tài khoản, thư viện lưu trên máy.
Backend Rust (Tauri 2), giao diện React 19 + TypeScript.

![Trang chủ của Kumo với theme Volt](docs/screenshots/home-volt.jpg)
![Trang album với theme Giấy](docs/screenshots/album-paper.jpg)

> **Trạng thái**: M1 đến M4 đã xong. M5 là giao diện mới cho toàn app (#138): 12 theme, tự tạo theme, 7 tab cài đặt, trang Lịch sử nghe, Duyệt thể loại và sắp xếp Trang chủ. Bài hát, nghệ sĩ và bìa trong ảnh là dữ liệu mẫu.

## Phạm vi M1

- **Catalog** (anonymous, không đăng nhập): Home feed, Search (top result + songs / albums / artists / playlists), Artist (top songs, albums, singles), Album, Catalog playlist.
- **Phát nhạc**: stream audio, play / pause, seek, volume, next / prev, Queue (Play next / Add to queue), Shuffle, Repeat off / all / one.
- **Library local**: Liked Songs, Library playlist (tạo, đổi tên, xoá, thêm / xoá bài), Saved album, Followed artist.
- **Settings**: ngôn ngữ vi / en, Theme dark / light / system, Accent (theo bìa hoặc cố định).
- **Không có ở M1**: đăng nhập YouTube Music, lyrics, import Spotify, radio, EQ, tải offline, local files, podcast / audiobook, video mode, cast, stats, mini player, tray, media keys, phone remote.

Toàn bộ tính năng của ShadeTube và mốc Kumo tương ứng (M1–M4 / Sau / Không làm): [`docs/FEATURES.md`](docs/FEATURES.md).

## Công nghệ

| Tầng | Công nghệ |
|---|---|
| Vỏ app | Tauri 2.13 (stable 2.x), WebView2 evergreen |
| Backend | Rust, tokio, reqwest, serde, rusqlite (bundled), tracing |
| Catalog / audio | InnerTube crates (`innertube-rs`, `ytmusic-rs` / `ytmusicapi`, `tydle`) → fallback `yt-dlp` sidecar + port parser |
| Frontend | React 19, TypeScript, Vite, Tailwind CSS 4, Zustand, TanStack Query, React Router, Radix UI, Motion, i18next |
| Audio M1 | HTML5 `<audio>` + Web Audio API trong WebView2 sau interface `AudioEngine` |
| Lưu trữ | `%LOCALAPPDATA%\Kumo\kumo.db` (SQLite), `settings.json`, `cache\images\` |
| Test | cargo test + fixtures ShadeTube, Vitest + Testing Library, clippy, `tsc --noEmit` |

Chi tiết quyết định: [`docs/adr/`](docs/adr/). Thuật ngữ domain: [`GLOSSARY.md`](GLOSSARY.md).

## Cấu trúc repo (dự kiến)

```
kumo/
├─ src/                  React + TypeScript
├─ src-tauri/            Rust (Tauri backend)
├─ assets/               tokens, icons, fonts (từ ShadeTube — xem THIRD_PARTY_NOTICES)
├─ design/               concept logo, SVG gốc
├─ docs/adr/             quyết định kiến trúc
├─ docs/FEATURES.md      đối chiếu tính năng với ShadeTube + lộ trình
├─ GLOSSARY.md
└─ THIRD_PARTY_NOTICES.md
```

## Bản cài và bản portable

`npm.cmd run tauri build` tạo installer per-user. `tools\portable.ps1` tạo bản portable (zip).

## License

Repo đang ở chế độ private; license cho mã nguồn Kumo chưa được chọn.
Thành phần tái sử dụng từ ShadeTube theo BSD-4-Clause — xem [`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md).
