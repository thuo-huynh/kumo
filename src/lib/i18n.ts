import i18n from "i18next";
import { initReactI18next } from "react-i18next";

const resources = {
  vi: {
    translation: {
      nav: { home: "Trang chủ", search: "Tìm kiếm", library: "Thư viện", settings: "Cài đặt" },
      app: { tagline: "Nhạc của bạn, trên mây." },
      home: {
        title: "Trang chủ",
        placeholder: "Catalog YouTube Music sẽ xuất hiện ở đây sau khi nối xong tầng InnerTube.",
      },
      search: { title: "Tìm kiếm", placeholder: "Tìm bài hát, album, nghệ sĩ, playlist…" },
      library: { title: "Thư viện", placeholder: "Liked Songs, playlist, album đã lưu và nghệ sĩ theo dõi." },
      player: { empty: "Chưa phát gì", play: "Phát", pause: "Tạm dừng" },
    },
  },
  en: {
    translation: {
      nav: { home: "Home", search: "Search", library: "Library", settings: "Settings" },
      app: { tagline: "Your music, on the cloud." },
      home: {
        title: "Home",
        placeholder: "The YouTube Music catalog will appear here once the InnerTube layer is wired up.",
      },
      search: { title: "Search", placeholder: "Search songs, albums, artists, playlists…" },
      library: { title: "Library", placeholder: "Liked Songs, playlists, saved albums and followed artists." },
      player: { empty: "Nothing playing", play: "Play", pause: "Pause" },
    },
  },
} as const;

void i18n.use(initReactI18next).init({
  resources,
  lng: "vi",
  fallbackLng: "en",
  interpolation: { escapeValue: false },
});

export default i18n;
