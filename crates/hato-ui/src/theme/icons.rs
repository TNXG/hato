//! Clean Lucide-style (24×24, 2 pt round stroke) static glyphs shared by every hato view.
//!
//! Glyphs draw in `currentColor`, so tint them with `rune::icon(&GLYPH, size).color(..)`.

use rune::Icon;

macro_rules! glyph {
    ($name:ident, $id:literal, $body:literal $(,)?) => {
        pub static $name: Icon = Icon {
            name: $id,
            view: 24.0,
            body: concat!(
                r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">"#,
                $body,
                r#"</g>"#
            ),
        };
    };
}

glyph!(PLUS, "plus", r#"<path d="M5 12h14M12 5v14"/>"#);
glyph!(INBOX, "inbox", r#"<polyline points="22 12 16 12 14 15 10 15 8 12 2 12"/><path d="M5.45 5.11 2 12v6a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2v-6l-3.45-6.89A2 2 0 0 0 16.76 4H7.24a2 2 0 0 0-1.79 1.11z"/>"#);
glyph!(MAIL, "mail", r#"<rect width="20" height="16" x="2" y="4" rx="2"/><path d="m22 7-8.97 5.7a1.94 1.94 0 0 1-2.06 0L2 7"/>"#);
glyph!(MAIL_OPEN, "mail-open", r#"<path d="M21.2 8.4a2 2 0 0 1 .8 1.6v9a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2v-9a2 2 0 0 1 .8-1.6l8-6a2 2 0 0 1 2.4 0z"/><path d="m22 10-8.97 5.7a1.94 1.94 0 0 1-2.06 0L2 10"/>"#);
glyph!(STAR, "star", r#"<polygon points="12 2 15.09 8.26 22 9.27 17 14.14 18.18 21.02 12 17.77 5.82 21.02 7 14.14 2 9.27 8.91 8.26 12 2"/>"#);
glyph!(FILE_TEXT, "file-text", r#"<path d="M15 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7Z"/><path d="M14 2v4a2 2 0 0 0 2 2h4"/><path d="M10 9H8M16 13H8M16 17H8"/>"#);
glyph!(SEND, "send", r#"<path d="m22 2-7 20-4-9-9-4Z"/><path d="M22 2 11 13"/>"#);
glyph!(ARCHIVE, "archive", r#"<rect width="20" height="5" x="2" y="3" rx="1"/><path d="M4 8v11a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8"/><path d="M10 12h4"/>"#);
glyph!(TRASH, "trash-2", r#"<path d="M3 6h18"/><path d="M19 6v14c0 1-1 2-2 2H7c-1 0-2-1-2-2V6"/><path d="M8 6V4c0-1 1-2 2-2h4c1 0 2 1 2 2v2"/>"#);
glyph!(SHIELD_ALERT, "shield-alert", r#"<path d="M20 13c0 5-3.5 7.5-7.66 8.95a1 1 0 0 1-.67-.01C7.5 20.5 4 18 4 13V6a1 1 0 0 1 1-1c2 0 4.5-1.2 6.24-2.72a1.17 1.17 0 0 1 1.52 0C14.51 3.81 17 5 19 5a1 1 0 0 1 1 1z"/><path d="M12 8v5M12 16h.01"/>"#);
glyph!(FOLDER, "folder", r#"<path d="M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z"/>"#);
glyph!(SEARCH, "search", r#"<circle cx="11" cy="11" r="8"/><path d="m21 21-4.3-4.3"/>"#);
glyph!(SLIDERS, "sliders-horizontal", r#"<line x1="4" x2="4" y1="21" y2="14"/><line x1="4" x2="4" y1="10" y2="3"/><line x1="12" x2="12" y1="21" y2="12"/><line x1="12" x2="12" y1="8" y2="3"/><line x1="20" x2="20" y1="21" y2="16"/><line x1="20" x2="20" y1="12" y2="3"/><line x1="2" x2="6" y1="14" y2="14"/><line x1="10" x2="14" y1="8" y2="8"/><line x1="18" x2="22" y1="16" y2="16"/>"#);
glyph!(REFRESH, "refresh-cw", r#"<path d="M3 12a9 9 0 0 1 9-9 9.75 9.75 0 0 1 6.74 2.74L21 8"/><path d="M21 3v5h-5"/><path d="M21 12a9 9 0 0 1-9 9 9.75 9.75 0 0 1-6.74-2.74L3 16"/><path d="M8 16H3v5"/>"#);
glyph!(REPLY, "reply", r#"<path d="m9 17-5-5 5-5"/><path d="M20 18v-2a4 4 0 0 0-4-4H4"/>"#);
glyph!(REPLY_ALL, "reply-all", r#"<polyline points="7 17 2 12 7 7"/><polyline points="12 17 7 12 12 7"/><path d="M22 18v-2a4 4 0 0 0-4-4H7"/>"#);
glyph!(FORWARD, "forward", r#"<polyline points="15 17 20 12 15 7"/><path d="M4 18v-2a4 4 0 0 1 4-4h12"/>"#);
glyph!(SHIELD_CHECK, "shield-check", r#"<path d="M20 13c0 5-3.5 7.5-7.66 8.95a1 1 0 0 1-.67-.01C7.5 20.5 4 18 4 13V6a1 1 0 0 1 1-1c2 0 4.5-1.2 6.24-2.72a1.17 1.17 0 0 1 1.52 0C14.51 3.81 17 5 19 5a1 1 0 0 1 1 1z"/><path d="m9 12 2 2 4-4"/>"#);
glyph!(IMAGE_OFF, "image-off", r#"<line x1="2" x2="22" y1="2" y2="22"/><path d="M5 20h14a2 2 0 0 0 2-2V7"/><path d="M3 5v13a2 2 0 0 0 2 2"/><path d="m14 14-2-2-6 6"/>"#);
glyph!(PAPERCLIP, "paperclip", r#"<path d="m21.44 11.05-9.19 9.19a6 6 0 0 1-8.49-8.49l8.57-8.57A4 4 0 1 1 18 8.84l-8.59 8.57a2 2 0 0 1-2.83-2.83l8.49-8.48"/>"#);
glyph!(DOWNLOAD, "download", r#"<path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><polyline points="7 10 12 15 17 10"/><line x1="12" x2="12" y1="15" y2="3"/>"#);
glyph!(EXTERNAL_LINK, "external-link", r#"<path d="M15 3h6v6"/><path d="M10 14 21 3"/><path d="M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6"/>"#);
glyph!(MORE, "more-horizontal", r#"<circle cx="12" cy="12" r="1"/><circle cx="19" cy="12" r="1"/><circle cx="5" cy="12" r="1"/>"#);
glyph!(X, "x", r#"<path d="M18 6 6 18"/><path d="m6 6 12 12"/>"#);
glyph!(CHEVRON_DOWN, "chevron-down", r#"<path d="m6 9 6 6 6-6"/>"#);
glyph!(CHEVRON_RIGHT, "chevron-right", r#"<path d="m9 18 6-6-6-6"/>"#);
glyph!(PANEL_LEFT_CLOSE, "panel-left-close", r#"<rect width="18" height="18" x="3" y="3" rx="2"/><path d="M9 3v18"/><path d="m16 15-3-3 3-3"/>"#);
glyph!(PANEL_LEFT_OPEN, "panel-left-open", r#"<rect width="18" height="18" x="3" y="3" rx="2"/><path d="M9 3v18"/><path d="m14 9 3 3-3 3"/>"#);
glyph!(SETTINGS, "settings", r#"<path d="M12.22 2h-.44a2 2 0 0 0-2 2v.18a2 2 0 0 1-1 1.73l-.43.25a2 2 0 0 1-2 0l-.15-.08a2 2 0 0 0-2.73.73l-.22.38a2 2 0 0 0 .73 2.73l.15.1a2 2 0 0 1 1 1.72v.51a2 2 0 0 1-1 1.74l-.15.09a2 2 0 0 0-.73 2.73l.22.38a2 2 0 0 0 2.73.73l.15-.08a2 2 0 0 1 2 0l.43.25a2 2 0 0 1 1 1.73V20a2 2 0 0 0 2 2h.44a2 2 0 0 0 2-2v-.18a2 2 0 0 1 1-1.73l.43-.25a2 2 0 0 1 2 0l.15.08a2 2 0 0 0 2.73-.73l.22-.39a2 2 0 0 0-.73-2.73l-.15-.08a2 2 0 0 1-1-1.74v-.5a2 2 0 0 1 1-1.74l.15-.09a2 2 0 0 0 .73-2.73l-.22-.38a2 2 0 0 0-2.73-.73l-.15.08a2 2 0 0 1-2 0l-.43-.25a2 2 0 0 1-1-1.73V4a2 2 0 0 0-2-2z"/><circle cx="12" cy="12" r="3"/>"#);
glyph!(MENU, "menu", r#"<path d="M4 12h16"/><path d="M4 6h16"/><path d="M4 18h16"/>"#);
glyph!(ARROW_LEFT, "arrow-left", r#"<path d="m12 19-7-7 7-7"/><path d="M19 12H5"/>"#);
glyph!(LOCK, "lock", r#"<rect width="18" height="11" x="3" y="11" rx="2" ry="2"/><path d="M7 11V7a5 5 0 0 1 10 0v4"/>"#);
glyph!(COMMAND, "command", r#"<path d="M15 6v12a3 3 0 1 0 3-3H6a3 3 0 1 0 3 3V6a3 3 0 1 0-3 3h12a3 3 0 1 0-3-3"/>"#);
glyph!(CHECK, "check", r#"<path d="M20 6 9 17l-5-5"/>"#);
glyph!(UNDO, "undo-2", r#"<path d="M3 7v6h6"/><path d="M21 17a9 9 0 0 0-9-9 9 9 0 0 0-6 2.3L3 13"/>"#);
glyph!(HARD_DRIVE, "hard-drive", r#"<line x1="22" x2="2" y1="12" y2="12"/><path d="M5.45 5.11 2 12v6a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2v-6l-3.45-6.89A2 2 0 0 0 16.76 4H7.24a2 2 0 0 0-1.79 1.11z"/><line x1="6" x2="6.01" y1="16" y2="16"/><line x1="10" x2="10.01" y1="16" y2="16"/>"#);
glyph!(FILTER, "filter", r#"<polygon points="22 3 2 3 10 12.46 10 19 14 21 14 12.46 22 3"/>"#);
glyph!(SPARKLES, "sparkles", r#"<path d="M9.937 15.5A2 2 0 0 0 8.5 14.063l-6.135-1.582a.5.5 0 0 1 0-.962L8.5 9.936A2 2 0 0 0 9.937 8.5l1.582-6.135a.5.5 0 0 1 .963 0L14.063 8.5A2 2 0 0 0 15.5 9.937l6.135 1.581a.5.5 0 0 1 0 .964L15.5 14.063a2 2 0 0 0-1.437 1.437l-1.582 6.135a.5.5 0 0 1-.963 0z"/><path d="M20 3v4"/><path d="M22 5h-4"/>"#);
glyph!(MINIMIZE, "minimize", r#"<line x1="5" x2="19" y1="12" y2="12"/>"#);
glyph!(MAXIMIZE, "maximize", r#"<rect width="18" height="18" x="3" y="3" rx="2"/>"#);
glyph!(RESTORE, "restore", r#"<rect width="14" height="14" x="8" y="8" rx="2"/><path d="M4 16c-1.1 0-2-.9-2-2V4c0-1.1.9-2 2-2h10c1.1 0 2 .9 2 2"/>"#);
glyph!(SUN, "sun", r#"<circle cx="12" cy="12" r="4"/><path d="M12 2v2"/><path d="M12 20v2"/><path d="m4.93 4.93 1.41 1.41"/><path d="m17.66 17.66 1.41 1.41"/><path d="M2 12h2"/><path d="M20 12h2"/><path d="m6.34 17.66-1.41 1.41"/><path d="m19.07 4.93-1.41 1.41"/>"#);
glyph!(MOON, "moon", r#"<path d="M12 3a6 6 0 0 0 9 9 9 9 0 1 1-9-9Z"/>"#);

/// Full purple-blue hato brand mark (24pt grid), drawn from `assets/icons/hato-mark.svg`.
pub static HATO_MARK: Icon = Icon::svg(
    "hato-mark",
    include_str!("../../../../assets/icons/hato-mark.svg"),
);

/// Left folded wing half of the hato brand mark, tinted via `currentColor`.
pub static HATO_MARK_LEFT: Icon = Icon {
    name: "hato-mark-left",
    view: 24.0,
    body: r#"<path d="M 3.5 8.2 C 3.5 7.4, 4.4 7.0, 5.0 7.4 L 11.1 11.8 C 11.3 12.0, 11.5 12.3, 11.5 12.6 V 17.5 C 11.5 18.3, 10.6 18.7, 10.0 18.3 L 3.9 13.9 C 3.6 13.7, 3.5 13.4, 3.5 13.1 V 8.2 Z" fill="currentColor"/>"#,
};

/// Right ascending wing half of the hato brand mark, tinted via `currentColor`.
pub static HATO_MARK_RIGHT: Icon = Icon {
    name: "hato-mark-right",
    view: 24.0,
    body: r#"<path d="M 12.5 12.6 C 12.5 12.3, 12.6 12.0, 12.9 11.8 L 19.0 5.5 C 19.6 4.9, 20.5 5.3, 20.5 6.1 V 11.0 C 20.5 11.3, 20.4 11.6, 20.1 11.9 L 14.0 18.1 C 13.4 18.7, 12.5 18.3, 12.5 17.5 V 12.6 Z" fill="currentColor"/>"#,
};

/// Google "G" brand mark segments (24pt grid), stacked with brand colors.
pub static GOOGLE_BLUE: Icon = Icon {
    name: "google-blue",
    view: 24.0,
    body: r#"<path d="M22.56 12.25c0-.78-.07-1.53-.2-2.25H12v4.26h5.92c-.26 1.37-1.04 2.53-2.21 3.31v2.77h3.57c2.08-1.92 3.28-4.74 3.28-8.09z" fill="currentColor"/>"#,
};
pub static GOOGLE_GREEN: Icon = Icon {
    name: "google-green",
    view: 24.0,
    body: r#"<path d="M12 23c2.97 0 5.46-.98 7.28-2.66l-3.57-2.77c-.98.66-2.23 1.06-3.71 1.06-2.86 0-5.29-1.93-6.16-4.53H2.18v2.84C3.99 20.53 7.7 23 12 23z" fill="currentColor"/>"#,
};
pub static GOOGLE_YELLOW: Icon = Icon {
    name: "google-yellow",
    view: 24.0,
    body: r#"<path d="M5.84 14.09c-.22-.66-.35-1.36-.35-2.09s.13-1.43.35-2.09V7.07H2.18C1.43 8.55 1 10.22 1 12s.43 3.45 1.18 4.93l2.85-2.22.81-.62z" fill="currentColor"/>"#,
};
pub static GOOGLE_RED: Icon = Icon {
    name: "google-red",
    view: 24.0,
    body: r#"<path d="M12 5.38c1.62 0 3.06.56 4.21 1.64l3.15-3.15C17.45 2.09 14.97 1 12 1 7.7 1 3.99 3.47 2.18 7.07l3.66 2.84c.87-2.6 3.3-4.53 6.16-4.53z" fill="currentColor"/>"#,
};

/// Microsoft 4-tile brand mark segments (24pt grid), stacked with brand colors.
pub static MICROSOFT_RED: Icon = Icon {
    name: "microsoft-red",
    view: 24.0,
    body: r#"<rect x="2" y="2" width="9.2" height="9.2" rx="1" fill="currentColor"/>"#,
};
pub static MICROSOFT_GREEN: Icon = Icon {
    name: "microsoft-green",
    view: 24.0,
    body: r#"<rect x="12.8" y="2" width="9.2" height="9.2" rx="1" fill="currentColor"/>"#,
};
pub static MICROSOFT_BLUE: Icon = Icon {
    name: "microsoft-blue",
    view: 24.0,
    body: r#"<rect x="2" y="12.8" width="9.2" height="9.2" rx="1" fill="currentColor"/>"#,
};
pub static MICROSOFT_YELLOW: Icon = Icon {
    name: "microsoft-yellow",
    view: 24.0,
    body: r#"<rect x="12.8" y="12.8" width="9.2" height="9.2" rx="1" fill="currentColor"/>"#,
};

/// Fastmail envelope mark (24pt grid), tinted via `currentColor`.
pub static FASTMAIL_MARK: Icon = Icon {
    name: "fastmail-mark",
    view: 24.0,
    body: r#"<path d="M3 6.5A2.5 2.5 0 0 1 5.5 4h13A2.5 2.5 0 0 1 21 6.5v11a2.5 2.5 0 0 1-2.5 2.5h-13A2.5 2.5 0 0 1 3 17.5v-11Zm2.1-.5L12 11.2 18.9 6H5.1Zm13.9 2.3-6.4 4.8a1 1 0 0 1-1.2 0L5 8.3v9.2c0 .3.2.5.5.5h13c.3 0 .5-.2.5-.5V8.3Z" fill="currentColor"/>"#,
};
