/** Strings for the YouTube sign-in. */
import i18n from "./i18n";

const vi = {
  premium: {
    title: "YouTube Premium",
    maxQuality: "Chất lượng tối đa (256 kbps)",
    about:
      "Cần tài khoản có YouTube Premium. Kumo không đọc playlist hay lượt thích của tài khoản. Kumo dùng API không chính thức, có thể trái điều khoản YouTube và khiến tài khoản bị hạn chế.",
    signIn: "Đăng nhập YouTube",
    signOut: "Đăng xuất YouTube",
    signedIn: "Đã đăng nhập.",
    waiting: "Đăng nhập trong cửa sổ vừa mở…",
    needsWindows: "Đăng nhập cần Windows.",
    needsSignIn: "Chưa đăng nhập nên vẫn phát chất lượng thường.",
    notMax: "không Max",
    history: "Gửi lượt nghe vào lịch sử YouTube Music",
    historyAbout: "Cần đăng nhập YouTube, không cần Premium. Bài đã nghe quá nửa hoặc 4 phút được ghi vào lịch sử của tài khoản, để gợi ý của YouTube theo gu của bạn. Phiên riêng tư không gửi. Tắt mục này thì Kumo không ghi gì lên tài khoản.",
    historyRefused: "YouTube không nhận phiên đăng nhập nữa nên lượt nghe không được gửi. Hãy đăng xuất rồi đăng nhập lại.",
    refused: "YouTube không nhận phiên đăng nhập. Hãy đăng nhập lại trong Cài đặt.",
    unavailable: "Bài này hoặc tài khoản này không có bản 256 kbps.",
    failed: "Không lấy được bản 256 kbps, đang phát chất lượng thường.",
  },
};

const en: typeof vi = {
  premium: {
    title: "YouTube Premium",
    maxQuality: "Max quality (256 kbps)",
    about:
      "Needs an account with YouTube Premium. Kumo does not read the playlists or likes of the account. Kumo uses an unofficial API, which may break YouTube's terms and get the account restricted.",
    signIn: "Sign in to YouTube",
    signOut: "Sign out of YouTube",
    signedIn: "Signed in.",
    waiting: "Sign in in the window that just opened…",
    needsWindows: "Signing in needs Windows.",
    needsSignIn: "Not signed in, so the usual quality plays.",
    notMax: "not Max",
    history: "Send listens to the YouTube Music history",
    historyAbout: "Needs the YouTube sign-in, not Premium. A song heard past its half or 4 minutes is written to the history of the account, so YouTube suggests what fits you. A private session sends nothing. With this off, Kumo writes nothing to the account.",
    historyRefused: "YouTube no longer accepts the session, so listens are not sent. Sign out, then sign in again.",
    refused: "YouTube did not accept the session. Sign in again in Settings.",
    unavailable: "This song or this account has no 256 kbps version.",
    failed: "The 256 kbps version could not be had, so the usual quality is playing.",
  },
};

i18n.addResourceBundle("vi", "translation", vi, true, true);
i18n.addResourceBundle("en", "translation", en, true, true);
