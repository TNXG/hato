#![forbid(unsafe_code)]

const APP_ICON_PNG: &[u8] = include_bytes!("../../../assets/icons/hato-icon-256.png");

#[test]
fn app_icon_is_a_valid_png_and_rune_accepts_it() {
    assert_eq!(
        &APP_ICON_PNG[..8],
        b"\x89PNG\r\n\x1a\n",
        "hato-icon-256.png must start with the PNG magic header"
    );
    rune::set_app_icon(APP_ICON_PNG).expect("rune::set_app_icon should accept the icon");
}
