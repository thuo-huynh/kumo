/** Strings for the sound output: devices, exclusive mode. */
import i18n from "./i18n";

const vi = {
  sound: {
    device: "Thiết bị đầu ra",
    systemDefault: "Mặc định của Windows",
    missing: "Thiết bị đã chọn (chưa kết nối, đang dùng mặc định)",
    nativeOnly: "Chọn thiết bị, WASAPI exclusive và crossfeed cần engine native.",
    exclusive: "WASAPI exclusive (phát theo sample rate của bài, ứng dụng khác sẽ im)",
    exclusiveRefused: "Thiết bị không cho dùng exclusive. Đang phát ở shared mode.",
  },
};

const en: typeof vi = {
  sound: {
    device: "Output device",
    systemDefault: "Windows default",
    missing: "Chosen device (not connected, using the default)",
    nativeOnly: "Choosing a device, WASAPI exclusive and crossfeed need the native engine.",
    exclusive: "WASAPI exclusive (plays at the Track's sample rate; other apps go quiet)",
    exclusiveRefused: "The device refused exclusive mode. Playing in shared mode.",
  },
};

i18n.addResourceBundle("vi", "translation", vi, true, true);
i18n.addResourceBundle("en", "translation", en, true, true);
