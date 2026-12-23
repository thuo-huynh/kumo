/** Strings for M4: what Kumo saves out, brings in and reports elsewhere. */
import i18n from "./i18n";

const vi = {
  export: { button: "Xuất", saved: "Đã lưu {{path}}" },
  import: {
    title: "Nhập playlist", open: "Nhập playlist", hint: "File M3U, XSPF, CSV (Exportify, TuneMyMusic, Soundiiz), JSON của Kumo, hoặc link playlist YouTube.",
    file: "Chọn file", link: "Link playlist YouTube", fetch: "Lấy playlist", badLink: "Đây không phải link playlist YouTube.",
    match: "Ghép bài", pause: "Dừng", progress: "Đã ghép {{done}} / {{total}}",
    unsure: "Không chắc ({{count}})", missing: "Không tìm thấy ({{count}})", sure: "Khớp ({{count}})", none: "Không có bài nào trong nhóm này.",
    choice: "Bài thay cho {{title}}", skip: "Bỏ qua", name: "Tên playlist", save_one: "Lưu {{count}} bài", save_other: "Lưu {{count}} bài",
    discard: "Huỷ lần nhập này", saved: "Đã lưu {{name}}",
  },
};

const en: typeof vi = {
  export: { button: "Export", saved: "Saved {{path}}" },
  import: {
    title: "Import a playlist", open: "Import a playlist", hint: "M3U, XSPF, CSV (Exportify, TuneMyMusic, Soundiiz), Kumo's JSON, or a YouTube playlist link.",
    file: "Choose a file", link: "YouTube playlist link", fetch: "Get playlist", badLink: "That is not a YouTube playlist link.",
    match: "Match Tracks", pause: "Stop", progress: "Matched {{done}} of {{total}}",
    unsure: "Not sure ({{count}})", missing: "Not found ({{count}})", sure: "Matched ({{count}})", none: "No Tracks in this group.",
    choice: "Track for {{title}}", skip: "Leave out", name: "Playlist name", save_one: "Save {{count}} Track", save_other: "Save {{count}} Tracks",
    discard: "Discard this import", saved: "Saved {{name}}",
  },
};

i18n.addResourceBundle("vi", "translation", vi, true, true);
i18n.addResourceBundle("en", "translation", en, true, true);
