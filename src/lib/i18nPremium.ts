/** Strings for YouTube Premium's audio. */
import i18n from "./i18n";

const vi = {
  premium: {
    title: "YouTube Premium",
    maxQuality: "Chất lượng tối đa (256 kbps)",
    about:
      "Cần tài khoản có YouTube Premium. Đăng nhập chỉ dùng để lấy luồng 256 kbps, không đọc playlist, lượt thích và không ghi gì lên tài khoản. Kumo dùng API không chính thức, có thể trái điều khoản YouTube và khiến tài khoản bị hạn chế.",
    signIn: "Đăng nhập YouTube",
    signOut: "Đăng xuất YouTube",
    signedIn: "Đã đăng nhập.",
    waiting: "Đăng nhập trong cửa sổ vừa mở…",
    needsWindows: "Đăng nhập cần Windows.",
    needsSignIn: "Chưa đăng nhập nên vẫn phát chất lượng thường.",
    notMax: "không Max",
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
      "Needs an account with YouTube Premium. The sign-in is used only to get the 256 kbps stream: no playlists or likes are read and nothing is written to the account. Kumo uses an unofficial API, which may break YouTube's terms and get the account restricted.",
    signIn: "Sign in to YouTube",
    signOut: "Sign out of YouTube",
    signedIn: "Signed in.",
    waiting: "Sign in in the window that just opened…",
    needsWindows: "Signing in needs Windows.",
    needsSignIn: "Not signed in, so the usual quality plays.",
    notMax: "not Max",
    refused: "YouTube did not accept the session. Sign in again in Settings.",
    unavailable: "This song or this account has no 256 kbps version.",
    failed: "The 256 kbps version could not be had, so the usual quality is playing.",
  },
};

i18n.addResourceBundle("vi", "translation", vi, true, true);
i18n.addResourceBundle("en", "translation", en, true, true);
