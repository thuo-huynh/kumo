/** Strings for radio, Autoplay, suggestions and Blend. */
import i18n from "./i18n";

const vi = {
  radio: {
    title: "Radio", start: "Mở Radio", button: "Radio", nothing: "Chưa tìm được bài tương tự.",
    autoplay: "Tự phát bài tương tự khi hết Queue", resetTaste: "Đặt lại gu đã học", resetNow: "Đặt lại",
    resetHint: "Gu nghe được học trên máy từ lịch sử, Like và bài bị chặn. Đặt lại không xoá lịch sử.",
    resetDone: "Đã đặt lại gu nghe.",
    builderHint: "Chọn tối đa {{max}} Artist, Track, thể loại hoặc mood.", seeds: "Đã chọn", remove: "Bỏ {{name}}",
    full: "Đã đủ {{max}}.", search: "Tìm Artist hoặc Track", category: "Thể loại / mood", add: "Thêm {{name}}",
    enhance: "Smart shuffle", unenhance: "Bỏ bài gợi ý", suggested: "Bài gợi ý",
    familiar: "Quen", discover: "Khám phá", discovery: "Độ khám phá", percentNew: "{{percent}}% bài mới", make: "Tạo radio",
  },
  blend: {
    ask: "Blend gu nghe", hint: "Gửi Artist và Track hàng đầu (không gửi lịch sử) cho người kia. Chỉ tạo khi cả hai đồng ý.",
    offer: "{{name}} muốn Blend. Bấm để đồng ý.", waiting: "Đang chờ người kia đồng ý…", two: "Blend cần phòng có đúng hai người.",
    title: "Blend của {{a}} và {{b}}", match: "Độ hợp gu {{score}}%",
  },
};

const en: typeof vi = {
  radio: {
    title: "Radio", start: "Start radio", button: "Radio", nothing: "No similar Tracks found.",
    autoplay: "Autoplay similar Tracks when the Queue ends", resetTaste: "Reset learned taste", resetNow: "Reset",
    resetHint: "Taste is learned on this computer from history, Likes and blocked Tracks. Resetting keeps the history.",
    resetDone: "Learned taste reset.",
    builderHint: "Choose up to {{max}} Artists, Tracks, genres or moods.", seeds: "Chosen", remove: "Remove {{name}}",
    full: "That is all {{max}}.", search: "Find an Artist or Track", category: "Genre / mood", add: "Add {{name}}",
    enhance: "Smart shuffle", unenhance: "Remove suggestions", suggested: "Suggested",
    familiar: "Familiar", discover: "Discover", discovery: "Discovery", percentNew: "{{percent}}% new Tracks", make: "Make radio",
  },
  blend: {
    ask: "Blend our taste", hint: "Sends your top Artists and Tracks (not your history) to the other person. Made only when you both agree.",
    offer: "{{name}} wants to Blend. Press to agree.", waiting: "Waiting for the other person to agree…", two: "A Blend needs a room of exactly two.",
    title: "Blend of {{a}} and {{b}}", match: "Taste match {{score}}%",
  },
};

i18n.addResourceBundle("vi", "translation", vi, true, true);
i18n.addResourceBundle("en", "translation", en, true, true);
