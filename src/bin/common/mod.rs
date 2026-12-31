use numera::UiLanguage;

// Help can short-circuit clap before a Cli value exists. Select its language
// early, leaving the full argument validation to the derived parser.
pub fn interface_language() -> UiLanguage {
    let mut args = std::env::args_os().skip(1);
    while let Some(arg) = args.next() {
        let Some(arg) = arg.to_str() else { continue };
        if arg == "--" {
            break;
        }
        if arg == "--ui-language" {
            return args
                .next()
                .and_then(|v| v.to_str()?.parse().ok())
                .unwrap_or_default();
        }
        if let Some(tag) = arg.strip_prefix("--ui-language=") {
            return tag.parse().unwrap_or_default();
        }
    }
    UiLanguage::default()
}
