/** Strings for the equalizer, transitions, speed, analysis and Smart reorder. */
import i18n from "./i18n";

const vi = {
  equalizer: {
    title: "Equalizer", enable: "Bật Equalizer", preset: "Preset", custom: "Tuỳ chỉnh", name: "Tên preset",
    save: "Lưu preset", delete: "Xoá preset này", unsupported: "Equalizer cần engine Native; WebView2 không hỗ trợ.",
    flat: "Phẳng", bass: "Tăng bass", treble: "Tăng treble", vocal: "Giọng hát", rock: "Rock",
    electronic: "Electronic", acoustic: "Acoustic",
  },
  reorder: {
    title: "Smart reorder", preview: "Thứ tự mới", loading: "Đang đọc BPM và key…", apply: "Áp dụng",
    undo: "Khôi phục thứ tự cũ", analyse: "Phân tích ngay", stop: "Dừng",
    analysing: "Đang phân tích {{done}} / {{total}}…",
    unknown_one: "{{count}} bài chưa có BPM / key, giữ ở cuối.",
    unknown_other: "{{count}} bài chưa có BPM / key, giữ ở cuối.",
  },
};

const en: typeof vi = {
  equalizer: {
    title: "Equalizer", enable: "Turn the Equalizer on", preset: "Preset", custom: "Custom", name: "Preset name",
    save: "Save preset", delete: "Delete this preset",
    unsupported: "The Equalizer needs the Native engine; WebView2 does not support it.",
    flat: "Flat", bass: "Bass boost", treble: "Treble boost", vocal: "Vocal", rock: "Rock",
    electronic: "Electronic", acoustic: "Acoustic",
  },
  reorder: {
    title: "Smart reorder", preview: "New order", loading: "Reading BPM and key…", apply: "Apply",
    undo: "Restore the previous order", analyse: "Analyze now", stop: "Stop",
    analysing: "Analyzing {{done}} of {{total}}…",
    unknown_one: "{{count}} Track has no BPM or key yet and stays at the end.",
    unknown_other: "{{count}} Tracks have no BPM or key yet and stay at the end.",
  },
};

i18n.addResourceBundle("vi", "translation", vi, true, true);
i18n.addResourceBundle("en", "translation", en, true, true);
