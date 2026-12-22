/**
 * Strings for the equalizer, transitions, speed, analysis, Smart reorder, devices,
 * exclusive mode, headphones and the visualizer.
 */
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
  sound: {
    device: "Thiết bị đầu ra",
    systemDefault: "Mặc định của Windows",
    missing: "Thiết bị đã chọn (chưa kết nối, đang dùng mặc định)",
    nativeOnly: "Chọn thiết bị, WASAPI exclusive và crossfeed cần engine native.",
    exclusive: "WASAPI exclusive (phát theo sample rate của bài, ứng dụng khác sẽ im)",
    exclusiveRefused: "Thiết bị không cho dùng exclusive. Đang phát ở shared mode.",
    crossfeed: "Crossfeed cho tai nghe",
    profiles: "Hiệu chỉnh tai nghe",
    profilesHint: "Nhập file AutoEq (ParametricEQ, GraphicEQ) hoặc Equalizer APO, rồi gắn với thiết bị.",
    import: "Nhập profile",
    imported: "Đã nhập {{name}}",
    noProfile: "Không hiệu chỉnh",
    profileFor: "Profile cho {{device}}",
    deleteProfile: "Xoá {{name}}",
  },
  visualizer: {
    title: "Visualizer", close: "Đóng Visualizer", style: "Kiểu hình",
    spectrum: "Spectrum", ring: "Ring", wave: "Wave", aurora: "Aurora",
    needsNative: "Visualizer cần engine native. Chọn trong Settings.",
    away: "Âm thanh đang phát trên thiết bị khác nên không có hình.",
    reduced: "Đang giảm chuyển động theo thiết lập của Windows.",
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
  sound: {
    device: "Output device",
    systemDefault: "Windows default",
    missing: "Chosen device (not connected, using the default)",
    nativeOnly: "Choosing a device, WASAPI exclusive and crossfeed need the native engine.",
    exclusive: "WASAPI exclusive (plays at the Track's sample rate; other apps go quiet)",
    exclusiveRefused: "The device refused exclusive mode. Playing in shared mode.",
    crossfeed: "Headphone crossfeed",
    profiles: "Headphone correction",
    profilesHint: "Import an AutoEq (ParametricEQ, GraphicEQ) or Equalizer APO file, then give it to a device.",
    import: "Import a profile",
    imported: "Imported {{name}}",
    noProfile: "No correction",
    profileFor: "Profile for {{device}}",
    deleteProfile: "Delete {{name}}",
  },
  visualizer: {
    title: "Visualizer", close: "Close the visualizer", style: "Style",
    spectrum: "Spectrum", ring: "Ring", wave: "Wave", aurora: "Aurora",
    needsNative: "The visualizer needs the native engine. Choose it in Settings.",
    away: "The sound is on another device, so there is nothing to draw.",
    reduced: "Motion is reduced, as Windows asks.",
  },
};

i18n.addResourceBundle("vi", "translation", vi, true, true);
i18n.addResourceBundle("en", "translation", en, true, true);
