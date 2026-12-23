/** Strings for music files on this computer. */
import i18n from "./i18n";

const vi = {
  local: {
    title: "Nhạc trên máy", add: "Thêm thư mục", rescan: "Quét lại", scanning: "Đang quét…", folders: "Thư mục",
    about: "Kumo đọc MP3, FLAC, M4A và WAV trong các thư mục bạn thêm, và tự cập nhật khi file đổi.",
    empty: "Chưa có file nhạc nào ở đây.", removeFolder: "Thôi dùng {{path}}", missing: "Hiện không thấy thư mục này",
    broken_one: "{{count}} file không đọc được", broken_other: "{{count}} file không đọc được",
    unknown: "Không rõ Artist", own: "Trong Library và trên máy", edit: "Sửa tag",
    name: "Tên bài", artists: "Artist, cách nhau bằng dấu chấm phẩy", album: "Album", albumArtist: "Artist của Album", year: "Năm", genre: "Thể loại",
    trackNo: "Bài số", discNo: "Đĩa số", cover: "Chọn ảnh bìa", removeCover: "Bỏ ảnh bìa", keepCover: "Giữ ảnh cũ",
    save: "Lưu vào file", cancel: "Huỷ", saved: "Đã lưu tag vào file.", saveFailed: "Không lưu được. File vẫn như cũ.",
  },
  tab: { files: "Tất cả", folders: "Thư mục" },
};

const en: typeof vi = {
  local: {
    title: "On this computer", add: "Add a folder", rescan: "Scan again", scanning: "Scanning…", folders: "Folders",
    about: "Kumo reads MP3, FLAC, M4A and WAV in the folders you add, and keeps up when files change.",
    empty: "No music files here yet.", removeFolder: "Stop using {{path}}", missing: "This folder is not there now",
    broken_one: "{{count}} file could not be read", broken_other: "{{count}} files could not be read",
    unknown: "Unknown Artist", own: "In your Library and on this computer", edit: "Edit tags",
    name: "Title", artists: "Artists, separated by semicolons", album: "Album", albumArtist: "Album Artist", year: "Year", genre: "Genre",
    trackNo: "Track number", discNo: "Disc number", cover: "Choose a cover", removeCover: "Remove the cover", keepCover: "Keep the old cover",
    save: "Save to the file", cancel: "Cancel", saved: "Tags saved to the file.", saveFailed: "Could not save. The file is as it was.",
  },
  tab: { files: "All", folders: "Folders" },
};

i18n.addResourceBundle("vi", "translation", vi, true, true);
i18n.addResourceBundle("en", "translation", en, true, true);
