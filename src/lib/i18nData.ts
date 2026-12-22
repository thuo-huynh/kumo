/** Strings for history, Queues, statistics, rules and Smart lists. */
import i18n from "./i18n";

const vi = {
  queues: { name: "Queue {{n}}", new: "Queue mới", delete: "Đóng Queue này" },
  history: {
    title: "Lịch sử nghe",
    private: "Private session",
    privateHint: "Không ghi lịch sử, thống kê hay gu nghe cho tới khi tắt hoặc đóng Kumo.",
    privateOn: "Private session đang bật. Bấm để tắt.",
    privateBadge: "Private session",
    deleteAll: "Xoá toàn bộ lịch sử",
    deleteRange: "Xoá các ngày này",
    from: "Từ ngày",
    to: "Đến ngày",
    confirmAll: "Xoá toàn bộ lịch sử nghe?",
    confirmRange: "Xoá lịch sử từ {{from}} đến {{to}}?",
    deleted: "Đã xoá lịch sử.",
  },
};

const en: typeof vi = {
  queues: { name: "Queue {{n}}", new: "New Queue", delete: "Close this Queue" },
  history: {
    title: "Listening history",
    private: "Private session",
    privateHint: "No history, statistics or taste are recorded until you turn it off or close Kumo.",
    privateOn: "Private session is on. Press to turn it off.",
    privateBadge: "Private session",
    deleteAll: "Delete all history",
    deleteRange: "Delete these days",
    from: "From",
    to: "To",
    confirmAll: "Delete all of the listening history?",
    confirmRange: "Delete the history from {{from}} to {{to}}?",
    deleted: "History deleted.",
  },
};

i18n.addResourceBundle("vi", "translation", vi, true, true);
i18n.addResourceBundle("en", "translation", en, true, true);
