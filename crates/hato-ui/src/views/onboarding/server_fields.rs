//! IMAP/SMTP host, port, and TLS fields shared by custom and advanced settings.
use rune::tok::type_;
use rune::{El, Tx, col, row, text};
use rune_kit::Kit;

use super::widgets::{field, tls_toggle};
use crate::model::AppState;
use crate::theme::ThemePalette;

fn section_title(label: &str, p: &ThemePalette) -> El {
    text(label.to_owned())
        .font(type_::LABEL)
        .color(p.text_muted)
        .w_full()
        .pt(4.0)
}

/// Full IMAP and SMTP server configuration block.
pub(super) fn fields(kit: &Kit, p: &ThemePalette, state: &AppState, mobile: bool) -> El {
    let form = &state.onboarding;
    col()
        .key("onboarding-server-fields")
        .w_full()
        .gap(12.0)
        .child(section_title("服务器设置", p))
        .child(field(
            kit,
            p,
            "IMAP 主机",
            "onboarding-imap-host",
            &form.imap_host,
            "imap.example.com",
            false,
            mobile,
            |s: &mut AppState| &mut s.onboarding.imap_host,
            Some(server_changed),
        ))
        .child(port_row(
            field(
                kit,
                p,
                "IMAP 端口",
                "onboarding-imap-port",
                &form.imap_port,
                "993",
                false,
                mobile,
                |s: &mut AppState| &mut s.onboarding.imap_port,
                None,
            ),
            form.imap_port_error(),
            "onboarding-imap-port-error",
            p,
            tls_toggle("onboarding-imap-tls", form.imap_tls, p, mobile, |s: &mut AppState| {
                s.toggle_onboarding_imap_tls()
            }),
        ))
        .child(field(
            kit,
            p,
            "SMTP 主机",
            "onboarding-smtp-host",
            &form.smtp_host,
            "smtp.example.com",
            false,
            mobile,
            |s: &mut AppState| &mut s.onboarding.smtp_host,
            Some(server_changed),
        ))
        .child(port_row(
            field(
                kit,
                p,
                "SMTP 端口",
                "onboarding-smtp-port",
                &form.smtp_port,
                "465",
                false,
                mobile,
                |s: &mut AppState| &mut s.onboarding.smtp_port,
                None,
            ),
            form.smtp_port_error(),
            "onboarding-smtp-port-error",
            p,
            tls_toggle("onboarding-smtp-tls", form.smtp_tls, p, mobile, |s: &mut AppState| {
                s.toggle_onboarding_smtp_tls()
            }),
        ))
}

fn server_changed(state: &mut AppState, _tx: &mut Tx) {
    state.on_onboarding_server_changed();
}

fn port_row(port: El, error: Option<&'static str>, error_key: &'static str, p: &ThemePalette, tls: El) -> El {
    let mut port_col = col().grow(1.0).min_w(0.0).child(port);
    if let Some(message) = error {
        port_col = port_col.child(
            row()
                .key(error_key)
                .role("alert")
                .label(message)
                .w_full()
                .child(text(message).font(type_::LABEL).color(p.danger)),
        );
    }
    row()
        .w_full()
        .gap(10.0)
        .items_end()
        .child(port_col)
        .child(tls)
}
