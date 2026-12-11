use joy_core::{Config, config_tools};

#[test]
fn exact_legacy_fixture_migrates() {
    let bytes = include_bytes!("../../../examples/legacy-binds.json");
    let migration = config_tools::parse(bytes).unwrap();
    assert_eq!(migration.source_format, "legacy");
    assert_eq!(migration.legacy.unwrap().imported_maps, 2);
    migration.config.validate().unwrap();
    assert_eq!(
        migration.config.universal.output_count,
        Config::default().universal.output_count
    );
}

#[test]
fn modern_config_preserves_current_fields() {
    let mut config = Config::default();
    config.adaptive_polling = true;
    let value = serde_json::to_value(&config).unwrap();
    let parsed = config_tools::parse(&serde_json::to_vec(&value).unwrap()).unwrap();
    assert_eq!(parsed.source_format, "rust");
    assert_eq!(serde_json::to_value(parsed.config).unwrap(), value);
}

#[test]
fn malformed_or_future_schema_is_rejected() {
    for bytes in [
        b"{}".as_slice(),
        b"[]",
        b"{",
        b"{\"version\":99}",
        b"{\"unrelated\":true}",
    ] {
        assert!(config_tools::parse(bytes).is_err());
    }
}

#[test]
fn modern_parser_accepts_bom_and_rejects_legacy() {
    let config = Config::default();
    let mut bytes = vec![0xef, 0xbb, 0xbf];
    bytes.extend(serde_json::to_vec(&config).unwrap());
    assert_eq!(config_tools::parse_modern(&bytes).unwrap(), config);
    assert!(
        config_tools::parse_modern(include_bytes!("../../../examples/legacy-binds.json")).is_err()
    );
}

#[test]
fn parser_rejects_oversized_legacy_configuration() {
    let mut bytes = include_bytes!("../../../examples/legacy-binds.json").to_vec();
    bytes.resize(config_tools::MAX_BYTES as usize + 1, b' ');
    assert_eq!(
        config_tools::parse(&bytes).err().as_deref(),
        Some("Configuration exceeds 16 MiB")
    );
}

#[test]
fn write_new_identifies_a_destination_that_already_exists() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
    let original = std::fs::read(&path).unwrap();

    let error = config_tools::write_new(&path, b"replacement").unwrap_err();
    assert!(
        error.contains(&format!("Cannot create {}", path.display())),
        "{error}"
    );
    assert_eq!(std::fs::read(&path).unwrap(), original);
}
