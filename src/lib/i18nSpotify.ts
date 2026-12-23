/** Strings for the Spotify account. */
import i18n from "./i18n";

const vi = {
  spotify: {
    fromAccount: "Từ tài khoản Spotify",
    about:
      "Đọc bài đã thích, playlist, album và nghệ sĩ của bạn để thêm vào Library. Kumo không ghi gì lên tài khoản và không phát nhạc từ Spotify. Đây là API không chính thức: có thể trái điều khoản của Spotify, khiến tài khoản bị hạn chế, và có thể ngừng chạy khi Spotify đổi.",
    needsWindows: "Đăng nhập cần Windows.",
    signIn: "Đăng nhập Spotify",
    waiting: "Đăng nhập trong cửa sổ vừa mở…",
    signedIn: "Đã kết nối: {{name}}",
    signOut: "Đăng xuất Spotify",
    sync: "Đồng bộ thư viện",
    syncing: "Đang đọc thư viện Spotify, có thể mất vài phút…",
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
  spotify: {
    fromAccount: "From a Spotify account",
    about:
      "Reads your liked songs, playlists, albums and Artists to add them to the Library. Kumo writes nothing to the account and plays nothing from Spotify. The API is unofficial: it may break Spotify's terms, get the account restricted, and stop working when Spotify changes it.",
    needsWindows: "Signing in needs Windows.",
    signIn: "Sign in to Spotify",
    waiting: "Sign in in the window that just opened…",
    signedIn: "Connected as {{name}}",
    signOut: "Sign out of Spotify",
    sync: "Sync library",
    syncing: "Reading the Spotify library, which can take a few minutes…",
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
