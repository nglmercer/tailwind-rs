#![allow(missing_docs)]

use utilitycss_compat::{
    compiler_config_for_preset, parse_fixtures_json, run_fixtures, CompatibilityPreset,
};
use utilitycss_compiler::{Compiler, CompilerConfig, ExplainRequest};

#[test]
fn native_fixture_file_matches_the_compiler() {
    let fixtures =
        parse_fixtures_json(include_str!("fixtures/native.json")).expect("fixture JSON is valid");
    let compiler = Compiler::new(CompilerConfig::new());
    let report = run_fixtures(&compiler, &fixtures);

    assert_eq!(report.failed, 0, "compatibility fixtures failed: {report:?}");
}

fn assert_fixture_file(path: &str, preset: CompatibilityPreset) {
    let fixtures = parse_fixtures_json(path).expect("fixture JSON is valid");
    let compiler = Compiler::new(compiler_config_for_preset(preset));
    let report = run_fixtures(&compiler, &fixtures);

    assert_eq!(report.failed, 0, "compatibility fixtures failed: {report:?}");
}

#[test]
fn tailwind_v4_fixture_file_matches_the_preset_compiler() {
    assert_fixture_file(
        include_str!("fixtures/tailwind-v4.json"),
        CompatibilityPreset::TailwindV4Subset,
    );
}

#[test]
fn tailwind_v3_fixture_file_matches_the_preset_compiler() {
    assert_fixture_file(
        include_str!("fixtures/tailwind-v3.json"),
        CompatibilityPreset::TailwindV3Subset,
    );
}

#[test]
fn tailwind_v4_numeric_line_heights_follow_spacing_overrides() {
    let file = utilitycss_config::parse_json(
        r#"{
            "preset": "tailwind-v4-subset",
            "theme": { "spacing": { "5": "2rem" } }
        }"#,
    )
    .expect("configuration is valid");
    let compiler = Compiler::new(
        CompilerConfig::new()
            .with_theme(file.theme().clone())
            .with_utility_registry(file.utilities().clone())
            .with_variant_registry(file.variants().clone()),
    );

    let explanation = compiler.explain(ExplainRequest::new("leading-5"));

    assert_eq!(explanation.css.as_deref(), Some(".leading-5{line-height:2rem;}"));
}

