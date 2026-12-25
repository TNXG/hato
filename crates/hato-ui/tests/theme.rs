use hato_domain::ThemeMode;
use hato_ui::{TonalZone, kit, palette};
use rune::{Color, hex};

fn c(value: &str) -> Color {
    hex(value).expect("valid test hex")
}

fn contrast(a: Color, b: Color) -> f32 {
    let la = a.luminance();
    let lb = b.luminance();
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

#[test]
fn schemes_are_identified_by_design_surfaces_and_accents() {
    let expected = [
        (ThemeMode::CleanLight, "#F2F3F5", "#F7F8FA", "#FFFFFF", "#255890"),
        (ThemeMode::GraphiteSeal, "#EFEFEF", "#F6F6F5", "#FFFFFF", "#B4452B"),
        (ThemeMode::WashiLight, "#F2EFE9", "#F8F6F1", "#FCFBF8", "#264B73"),
        (ThemeMode::SumiDark, "#111214", "#17181B", "#1E2024", "#6FA4DC"),
    ];
    for (mode, sidebar, list, reading, accent) in expected {
        let p = palette(mode);
        assert_eq!(p.is_dark, mode == ThemeMode::SumiDark, "{mode:?}");
        assert_eq!(p.sidebar, c(sidebar), "{mode:?}");
        assert_eq!(p.list, c(list), "{mode:?}");
        assert_eq!(p.reading, c(reading), "{mode:?}");
        assert_eq!(p.accent, c(accent), "{mode:?}");
        assert_eq!(p.unread_dot, p.accent, "{mode:?}");
        assert_eq!(p.surface(TonalZone::Sidebar), p.sidebar, "{mode:?}");
        assert_eq!(p.surface(TonalZone::List), p.list, "{mode:?}");
        assert_eq!(p.surface(TonalZone::Reading), p.reading, "{mode:?}");
    }

    let clean = palette(ThemeMode::CleanLight);
    assert_eq!(clean.accent_ink, Color::WHITE);
    assert_eq!(clean.selected, c("#255890").alpha(0.09));
    assert_eq!(clean.text_primary, c("#17181C"));
    let dark = palette(ThemeMode::SumiDark);
    assert_eq!(dark.raised, c("#26282E"));
    assert_eq!(dark.input, c("#151619"));
    assert_eq!(dark.accent_ink, c("#0E151E"));
    assert_eq!(dark.selected, c("#6FA4DC").alpha(0.14));

    assert_eq!(ThemeMode::default(), ThemeMode::CleanLight);
    for i in 0..ThemeMode::ALL.len() {
        for j in (i + 1)..ThemeMode::ALL.len() {
            assert_ne!(palette(ThemeMode::ALL[i]), palette(ThemeMode::ALL[j]));
        }
    }
}

#[test]
fn all_schemes_keep_text_and_cta_contrast_at_least_aa() {
    for mode in ThemeMode::ALL {
        let p = palette(mode);
        for surface in [p.sidebar, p.list, p.reading] {
            for ink in [p.text_primary, p.text_secondary, p.text_muted, p.accent] {
                let ratio = contrast(ink, surface);
                assert!(ratio >= 4.5, "{mode:?} ink contrast {ratio:.2}");
            }
        }
        let cta = contrast(p.accent_ink, p.accent);
        assert!(cta >= 4.5, "{mode:?} CTA contrast {cta:.2}");
    }
}

#[test]
fn all_schemes_lift_tonal_planes_and_match_ink_polarity() {
    for mode in ThemeMode::ALL {
        let p = palette(mode);
        assert!(p.sidebar.luminance() < p.list.luminance(), "{mode:?}");
        assert!(p.list.luminance() < p.reading.luminance(), "{mode:?}");
        if p.is_dark {
            assert!(p.reading.luminance() < p.text_primary.luminance(), "{mode:?}");
            assert!(p.reading.luminance() < p.raised.luminance(), "{mode:?}");
            assert!(p.accent_ink.luminance() < p.accent.luminance(), "{mode:?}");
        } else {
            assert!(p.text_primary.luminance() < p.sidebar.luminance(), "{mode:?}");
            assert!(p.accent_ink.luminance() > p.accent.luminance(), "{mode:?}");
        }
    }
}

#[test]
fn kit_mirrors_tonal_surfaces_for_every_scheme() {
    for mode in ThemeMode::ALL {
        let p = palette(mode);
        let kit = kit(mode);
        assert_eq!(kit.dark, p.is_dark, "{mode:?}");
        assert_eq!(kit.c.page, p.sidebar, "{mode:?}");
        assert_eq!(kit.c.bg_base, p.list, "{mode:?}");
        assert_eq!(kit.c.layer_03, p.reading, "{mode:?}");
        assert_eq!(kit.c.layer_04, p.raised, "{mode:?}");
        assert_eq!(kit.c.hover, p.hover, "{mode:?}");
        assert_eq!(kit.blend_over, Some(p.list), "{mode:?}");
    }
}
