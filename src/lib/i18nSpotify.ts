/** Strings for the Spotify account. */
import i18n from "./i18n";

const vi = {
  homeSource: {
    title: "Gợi ý trên Trang chủ",
    syncing: "đang đồng bộ Spotify",
    offline: "mất kết nối Spotify",
    ended: "phiên Spotify đã hết",
    manage: "Quản lý tài khoản",
    useYoutube: "Dùng YouTube Music",
    closed: "Playlist này không còn hoặc Spotify không cho xem.",
    save: "Lưu vào thư viện",
  },
  spotify: {
    fromAccount: "Từ tài khoản Spotify",
    about:
      "Đọc bài đã thích, playlist, album và nghệ sĩ của bạn rồi hiện ngay trong Library và trên Trang chủ: khi đăng nhập, mỗi lần mở Kumo và cứ 6 giờ một lần. Bài bạn xoá khỏi Kumo sẽ không bị thêm lại. Kumo chỉ tìm bài trên YouTube Music khi bạn bấm nghe, không ghi gì lên tài khoản và không phát nhạc từ Spotify. Đây là API không chính thức: có thể trái điều khoản của Spotify, khiến tài khoản bị hạn chế, và có thể ngừng chạy khi Spotify đổi.",
    needsWindows: "Đăng nhập cần Windows.",
    signIn: "Đăng nhập Spotify",
    waiting: "Đăng nhập trong cửa sổ vừa mở…",
    signedIn: "Đã kết nối: {{name}}",
    signOut: "Đăng xuất Spotify",
    sync: "Đồng bộ ngay",
    reading: "Đang đọc thư viện Spotify…",
    notFound: "YouTube Music không có “{{title}}”.",
    finding: "Đang tìm bài trên YouTube Music…",
    synced: "Đã đồng bộ lúc {{at}}.",
    orCookie: "Hoặc đăng nhập bằng cookie",
    cookieHint:
      "Mở open.spotify.com đã đăng nhập trong trình duyệt, F12 → Application → Cookies, chép giá trị sp_dc. Cookie này mở được cả tài khoản, đừng gửi cho ai. Windows mã hoá nó trên máy này.",
    cookie: "Cookie sp_dc",
    connect: "Kết nối",
    badCookie: "Đây không phải cookie sp_dc.",
    refused: "Spotify không nhận phiên đăng nhập này. Hãy đăng nhập lại.",
    changed: "Spotify đã đổi cách trả lời nên Kumo chưa đọc được. Bạn vẫn có thể dùng file zip.",
    size: "Thư viện Spotify này trống hoặc quá lớn (trên 20.000 mục).",
    skipped: "Spotify không cho đọc: {{names}}",
  },
};

const en: typeof vi = {
  homeSource: {
    title: "Suggestions on Home",
    syncing: "syncing Spotify",
    offline: "Spotify is offline",
    ended: "Spotify session ended",
    manage: "Manage accounts",
    useYoutube: "Use YouTube Music",
    closed: "This playlist is gone, or Spotify does not let it be seen.",
    save: "Save to Library",
  },
  spotify: {
    fromAccount: "From a Spotify account",
    about:
      "Reads your liked songs, playlists, albums and Artists and shows them in the Library and on Home by itself: right after you sign in, whenever Kumo starts and every 6 hours. What you remove from Kumo is not added again. Kumo looks for a song on YouTube Music only when you play it, writes nothing to the account and plays nothing from Spotify. The API is unofficial: it may break Spotify's terms, get the account restricted, and stop working when Spotify changes it.",
    needsWindows: "Signing in needs Windows.",
    signIn: "Sign in to Spotify",
    waiting: "Sign in in the window that just opened…",
    signedIn: "Connected as {{name}}",
    signOut: "Sign out of Spotify",
    sync: "Sync now",
    reading: "Reading the Spotify library…",
    notFound: "YouTube Music does not have “{{title}}”.",
    finding: "Finding the songs on YouTube Music…",
    synced: "Synced at {{at}}.",
    orCookie: "Or sign in with a cookie",
    cookieHint:
      "Open open.spotify.com signed in in your browser, F12 → Application → Cookies, and copy the value of sp_dc. This cookie opens the whole account, so give it to nobody. Windows encrypts it on this computer.",
    cookie: "sp_dc cookie",
    connect: "Connect",
    badCookie: "This is not an sp_dc cookie.",
    refused: "Spotify did not take this session. Sign in again.",
    changed: "Spotify answers differently now, so Kumo cannot read it yet. The zip file still works.",
    size: "This Spotify library is empty or too large (over 20,000 entries).",
    skipped: "Spotify would not give: {{names}}",
  },
};

i18n.addResourceBundle("vi", "translation", vi, true, true);
i18n.addResourceBundle("en", "translation", en, true, true);
