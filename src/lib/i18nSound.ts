/** Strings for the equalizer, transitions, speed, analysis and Smart reorder. */
import i18n from "./i18n";

const vi = {
  equalizer: {
    title: "Equalizer", enable: "Bật Equalizer", preset: "Preset", custom: "Tuỳ chỉnh", name: "Tên preset",
    save: "Lưu preset", delete: "Xoá preset này", unsupported: "Equalizer cần engine Native; WebView2 không hỗ trợ.",
    flat: "Phẳng", bass: "Tăng bass", treble: "Tăng treble", vocal: "Giọng hát", rock: "Rock",
    electronic: "Electronic", acoustic: "Acoustic",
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
};

i18n.addResourceBundle("vi", "translation", vi, true, true);
i18n.addResourceBundle("en", "translation", en, true, true);
