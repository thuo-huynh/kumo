/** Strings for M4: what Kumo saves out, brings in and reports elsewhere. */
import i18n from "./i18n";

const vi = {
  export: { button: "Xuất", saved: "Đã lưu {{path}}" },
};

const en: typeof vi = {
  export: { button: "Export", saved: "Saved {{path}}" },
};

i18n.addResourceBundle("vi", "translation", vi, true, true);
i18n.addResourceBundle("en", "translation", en, true, true);
