use super::dialogs::avatar;
use amm_domain::game::fixture::snapshot;

#[test]
fn steam_picker_png_jpeg_and_initial_fallback_are_local_only() {
    let g = amm_domain::game::Installation::from(
        amm_domain::engine::parse(snapshot("26-accounts")).unwrap(),
    );
    let accounts = g.launch.unwrap().accounts;
    assert_eq!(accounts[0].name(), "Planet");
    let image = avatar(accounts[0].avatar.as_deref().unwrap()).unwrap();
    assert_eq!(image.format, gpui::ImageFormat::Png);
    assert!(accounts[1].avatar.is_none());
    assert_eq!(
        avatar("data:image/jpeg;base64,/9j/2Q==").unwrap().format,
        gpui::ImageFormat::Jpeg
    );
    for invalid in [
        "https://example.org/a.png",
        "data:image/svg+xml;base64,AAAA",
        "data:image/jpeg;base64,iVBORw==",
        "data:image/png;base64,!",
    ] {
        assert!(avatar(invalid).is_none());
    }
}
