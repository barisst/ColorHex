//! Arayüz metinleri. Dil, Windows görüntüleme dilinden otomatik seçilir; bilinmeyen dillerde İngilizce.

pub struct Lang {
    pub language: &'static str,
    pub auto: &'static str,
    pub copied: &'static str,
    pub title: &'static str,
    pub hotkey: &'static str,
    pub hint: &'static str,
    pub press_keys: &'static str,
    pub capture_hint: &'static str,
    pub format: &'static str,
    pub hash: &'static str,
    pub autostart: &'static str,
    pub exit: &'static str,
    pub close: &'static str,
    pub need_two: &'static str,
    pub saved: &'static str,
    pub saved_hook: &'static str,
}

pub const EN: Lang = Lang {
    language: "Language",
    auto: "Automatic",
    copied: "Copied to clipboard",
    title: "Color Hex - Settings",
    hotkey: "Shortcut",
    hint: "Click to change, then press two keys.",
    press_keys: "Press the keys…",
    capture_hint: "E.g. Ctrl + Shift + X. Click the button again to cancel.",
    format: "Copy format",
    hash: "Include # in HEX code",
    autostart: "Start with Windows",
    exit: "Quit app",
    close: "Close",
    need_two: "Two keys required: Ctrl, Alt, Shift or Win + a key.",
    saved: "Saved.",
    saved_hook: "Saved (captured with a keyboard hook).",
};

pub const TR: Lang = Lang {
    language: "Dil",
    auto: "Otomatik",
    copied: "Panoya kopyalandı",
    title: "Color Hex - Ayarlar",
    hotkey: "Kısayol",
    hint: "Değiştirmek için tıklayın, ardından iki tuşa basın.",
    press_keys: "Tuşlara basın…",
    capture_hint: "Örn. Ctrl + Shift + X. İptal için butona tekrar tıklayın.",
    format: "Kopyalama formatı",
    hash: "HEX kodunda # işareti olsun",
    autostart: "Windows ile başlat",
    exit: "Uygulamadan çık",
    close: "Kapat",
    need_two: "İki tuş gerekli: Ctrl, Alt, Shift veya Win + bir tuş.",
    saved: "Kaydedildi.",
    saved_hook: "Kaydedildi (klavye kancasıyla yakalanıyor).",
};

pub const DE: Lang = Lang {
    language: "Sprache",
    auto: "Automatisch",
    copied: "In Zwischenablage kopiert",
    title: "Color Hex - Einstellungen",
    hotkey: "Tastenkürzel",
    hint: "Klicken, dann zwei Tasten drücken.",
    press_keys: "Tasten drücken…",
    capture_hint: "z. B. Strg + Umschalt + X. Zum Abbrechen erneut klicken.",
    format: "Kopierformat",
    hash: "# im HEX-Code anzeigen",
    autostart: "Mit Windows starten",
    exit: "Beenden",
    close: "Schließen",
    need_two: "Zwei Tasten nötig: Strg, Alt, Umschalt oder Win + Taste.",
    saved: "Gespeichert.",
    saved_hook: "Gespeichert (per Tastatur-Hook erfasst).",
};

pub const ES: Lang = Lang {
    language: "Idioma",
    auto: "Automático",
    copied: "Copiado al portapapeles",
    title: "Color Hex - Ajustes",
    hotkey: "Atajo",
    hint: "Haz clic y pulsa dos teclas.",
    press_keys: "Pulsa las teclas…",
    capture_hint: "P. ej. Ctrl + Mayús + X. Haz clic de nuevo para cancelar.",
    format: "Formato de copia",
    hash: "Incluir # en el código HEX",
    autostart: "Iniciar con Windows",
    exit: "Salir",
    close: "Cerrar",
    need_two: "Se requieren dos teclas: Ctrl, Alt, Mayús o Win + una tecla.",
    saved: "Guardado.",
    saved_hook: "Guardado (capturado con un hook de teclado).",
};

pub const FR: Lang = Lang {
    language: "Langue",
    auto: "Automatique",
    copied: "Copié dans le presse-papiers",
    title: "Color Hex - Paramètres",
    hotkey: "Raccourci",
    hint: "Cliquez, puis appuyez sur deux touches.",
    press_keys: "Appuyez sur les touches…",
    capture_hint: "Ex. Ctrl + Maj + X. Cliquez à nouveau pour annuler.",
    format: "Format de copie",
    hash: "Ajouter # au code HEX",
    autostart: "Lancer avec Windows",
    exit: "Quitter",
    close: "Fermer",
    need_two: "Deux touches requises : Ctrl, Alt, Maj ou Win + une touche.",
    saved: "Enregistré.",
    saved_hook: "Enregistré (capturé par un hook clavier).",
};

pub const RU: Lang = Lang {
    language: "Язык",
    auto: "Автоматически",
    copied: "Скопировано в буфер",
    title: "Color Hex - Настройки",
    hotkey: "Сочетание",
    hint: "Нажмите, затем нажмите две клавиши.",
    press_keys: "Нажмите клавиши…",
    capture_hint: "Напр. Ctrl + Shift + X. Нажмите снова для отмены.",
    format: "Формат копирования",
    hash: "Добавлять # к HEX-коду",
    autostart: "Запускать с Windows",
    exit: "Выйти",
    close: "Закрыть",
    need_two: "Нужно две клавиши: Ctrl, Alt, Shift или Win + клавиша.",
    saved: "Сохранено.",
    saved_hook: "Сохранено (через перехват клавиатуры).",
};

/// Ayar penceresindeki dil listesi (0 = otomatik).
pub const NAMES: [&str; 6] = ["English", "Türkçe", "Deutsch", "Español", "Français", "Русский"];
pub const ALL: [&Lang; 6] = [&EN, &TR, &DE, &ES, &FR, &RU];

/// sel: 0 = otomatik, 1.. = NAMES sırası
pub fn get(sel: usize) -> &'static Lang {
    if sel >= 1 && sel <= ALL.len() {
        return ALL[sel - 1];
    }
    detect()
}

/// Windows kullanıcı arayüzü dilini okur (LANGID'in birincil dil kısmı).
pub fn detect() -> &'static Lang {
    // COLORHEX_LANG=tr|en|de|es|fr|ru ile elle seçilebilir
    if let Ok(v) = std::env::var("COLORHEX_LANG") {
        match v.to_ascii_lowercase().as_str() {
            "tr" => return &TR,
            "en" => return &EN,
            "de" => return &DE,
            "es" => return &ES,
            "fr" => return &FR,
            "ru" => return &RU,
            _ => {}
        }
    }
    let id = unsafe { windows_sys::Win32::Globalization::GetUserDefaultUILanguage() } & 0x3FF;
    match id {
        0x1F => &TR,
        0x07 => &DE,
        0x0A => &ES,
        0x0C => &FR,
        0x19 => &RU,
        _ => &EN,
    }
}
