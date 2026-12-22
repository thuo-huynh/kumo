/** Strings for radio, Autoplay, suggestions and Blend. */
import i18n from "./i18n";

const vi = {
  radio: {
    title: "Radio", start: "Mở Radio", button: "Radio", nothing: "Chưa tìm được bài tương tự.",
    autoplay: "Tự phát bài tương tự khi hết Queue", resetTaste: "Đặt lại gu đã học",
    resetHint: "Gu nghe được học trên máy từ lịch sử, Like và bài bị chặn. Đặt lại không xoá lịch sử.",
    resetDone: "Đã đặt lại gu nghe.",
  },
};

const en: typeof vi = {
  radio: {
    title: "Radio", start: "Start radio", button: "Radio", nothing: "No similar Tracks found.",
    autoplay: "Autoplay similar Tracks when the Queue ends", resetTaste: "Reset learned taste",
    resetHint: "Taste is learned on this computer from history, Likes and blocked Tracks. Resetting keeps the history.",
    resetDone: "Learned taste reset.",
  },
};

i18n.addResourceBundle("vi", "translation", vi, true, true);
i18n.addResourceBundle("en", "translation", en, true, true);
