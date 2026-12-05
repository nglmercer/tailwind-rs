//! Registry and semantic lowering for the initial utility set.
//!
//! Utility lowering produces declarations and an escaped class selector. Variants are applied by
//! the separate `utilitycss-variants` crate.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

use std::{collections::BTreeMap, error::Error, fmt};

use serde::Serialize;
use utilitycss_css_ir::{CssDeclaration, CssRule, OrderKey};
use utilitycss_diagnostics::{Diagnostic, DiagnosticCode};
use utilitycss_span::{SourceId, Span};
use utilitycss_syntax::{decode_arbitrary, parse_value_at, CandidateAst, ValueAst};
use utilitycss_theme::Theme;

/// Stable semantic identifier for a utility family.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize)]
pub struct UtilityId(String);

impl UtilityId {
    /// Creates an identifier from a canonical family name.
    #[must_use]
    pub fn new(name: impl Into<String>) -> Self {
        Self(name.into())
    }

    /// Returns the identifier text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

fn gradient_context_declarations(image: String) -> Vec<(String, String)> {
    vec![
        ("--tw-gradient-from".to_owned(), "transparent".to_owned()),
        ("--tw-gradient-via".to_owned(), "transparent".to_owned()),
        (
            "--tw-gradient-to".to_owned(),
            "color-mix(in srgb, var(--tw-gradient-from) 0%, transparent)".to_owned(),
        ),
        ("--tw-gradient-from-position".to_owned(), "0%".to_owned()),
        ("--tw-gradient-via-position".to_owned(), "50%".to_owned()),
        ("--tw-gradient-to-position".to_owned(), "100%".to_owned()),
        (
            "--tw-gradient-via-stops".to_owned(),
            "var(--tw-gradient-from) var(--tw-gradient-from-position), var(--tw-gradient-to) var(--tw-gradient-to-position)".to_owned(),
        ),
        ("--tw-gradient-stops".to_owned(), "var(--tw-gradient-via-stops)".to_owned()),
        ("background-image".to_owned(), image),
    ]
}

fn register_extended_utilities(registry: &mut UtilityRegistry) {
    for (name, property, value, order) in [
        ("inline-block", "display", "inline-block", 10),
        ("table", "display", "table", 10),
        ("inline-table", "display", "inline-table", 10),
        ("table-caption", "display", "table-caption", 10),
        ("table-cell", "display", "table-cell", 10),
        ("table-column", "display", "table-column", 10),
        ("table-column-group", "display", "table-column-group", 10),
        ("table-footer-group", "display", "table-footer-group", 10),
        ("table-header-group", "display", "table-header-group", 10),
        ("table-row-group", "display", "table-row-group", 10),
        ("table-row", "display", "table-row", 10),
        ("flow-root", "display", "flow-root", 10),
        ("list-item", "display", "list-item", 10),
        ("contents", "display", "contents", 10),
        ("inline-flex", "display", "inline-flex", 10),
        ("inline-grid", "display", "inline-grid", 10),
        ("static", "position", "static", 13),
        ("fixed", "position", "fixed", 13),
        ("absolute", "position", "absolute", 13),
        ("relative", "position", "relative", 13),
        ("sticky", "position", "sticky", 13),
        ("visible", "visibility", "visible", 14),
        ("invisible", "visibility", "hidden", 14),
        ("collapse", "visibility", "collapse", 14),
        ("isolate", "isolation", "isolate", 15),
        ("isolation-auto", "isolation", "auto", 15),
        ("float-right", "float", "right", 16),
        ("float-left", "float", "left", 16),
        ("float-start", "float", "inline-start", 16),
        ("float-end", "float", "inline-end", 16),
        ("float-none", "float", "none", 16),
        ("clear-left", "clear", "left", 17),
        ("clear-right", "clear", "right", 17),
        ("clear-start", "clear", "inline-start", 17),
        ("clear-end", "clear", "inline-end", 17),
        ("clear-both", "clear", "both", 17),
        ("clear-none", "clear", "none", 17),
        ("box-border", "box-sizing", "border-box", 18),
        ("box-content", "box-sizing", "content-box", 18),
        ("object-contain", "object-fit", "contain", 19),
        ("object-cover", "object-fit", "cover", 19),
        ("object-fill", "object-fit", "fill", 19),
        ("object-none", "object-fit", "none", 19),
        ("object-scale-down", "object-fit", "scale-down", 19),
        ("object-bottom", "object-position", "bottom", 20),
        ("object-center", "object-position", "center", 20),
        ("object-left", "object-position", "left", 20),
        ("object-right", "object-position", "right", 20),
        ("object-top", "object-position", "top", 20),
        ("object-left-top", "object-position", "left top", 20),
        ("object-left-bottom", "object-position", "left bottom", 20),
        ("object-right-top", "object-position", "right top", 20),
        ("object-right-bottom", "object-position", "right bottom", 20),
        ("overflow-auto", "overflow", "auto", 24),
        ("overflow-hidden", "overflow", "hidden", 24),
        ("overflow-clip", "overflow", "clip", 24),
        ("overflow-visible", "overflow", "visible", 24),
        ("overflow-scroll", "overflow", "scroll", 24),
        ("overscroll-auto", "overscroll-behavior", "auto", 25),
        ("overscroll-contain", "overscroll-behavior", "contain", 25),
        ("overscroll-none", "overscroll-behavior", "none", 25),
        ("aspect-auto", "aspect-ratio", "auto", 26),
        ("aspect-square", "aspect-ratio", "1 / 1", 26),
        ("aspect-video", "aspect-ratio", "16 / 9", 26),
        ("flex-row", "flex-direction", "row", 70),
        ("flex-row-reverse", "flex-direction", "row-reverse", 70),
        ("flex-col", "flex-direction", "column", 70),
        ("flex-col-reverse", "flex-direction", "column-reverse", 70),
        ("flex-wrap", "flex-wrap", "wrap", 71),
        ("flex-wrap-reverse", "flex-wrap", "wrap-reverse", 71),
        ("flex-nowrap", "flex-wrap", "nowrap", 71),
        ("flex-1", "flex", "1 1 0%", 72),
        ("flex-auto", "flex", "1 1 auto", 72),
        ("flex-initial", "flex", "0 1 auto", 72),
        ("flex-none", "flex", "none", 72),
        ("grow", "flex-grow", "1", 73),
        ("shrink", "flex-shrink", "1", 74),
        ("order-first", "order", "-9999", 77),
        ("order-last", "order", "9999", 77),
        ("order-none", "order", "0", 77),
        ("grid-flow-row", "grid-auto-flow", "row", 75),
        ("grid-flow-col", "grid-auto-flow", "column", 75),
        ("grid-flow-dense", "grid-auto-flow", "dense", 75),
        ("grid-flow-row-dense", "grid-auto-flow", "row dense", 75),
        ("grid-flow-col-dense", "grid-auto-flow", "column dense", 75),
        ("table-auto", "table-layout", "auto", 110),
        ("table-fixed", "table-layout", "fixed", 110),
        ("border-collapse", "border-collapse", "collapse", 111),
        ("border-separate", "border-collapse", "separate", 111),
        ("caption-top", "caption-side", "top", 112),
        ("caption-bottom", "caption-side", "bottom", 112),
        ("italic", "font-style", "italic", 120),
        ("not-italic", "font-style", "normal", 120),
        ("antialiased", "-webkit-font-smoothing", "antialiased", 121),
        ("subpixel-antialiased", "-webkit-font-smoothing", "auto", 121),
        ("uppercase", "text-transform", "uppercase", 130),
        ("lowercase", "text-transform", "lowercase", 130),
        ("capitalize", "text-transform", "capitalize", 130),
        ("normal-case", "text-transform", "none", 130),
        ("text-ellipsis", "text-overflow", "ellipsis", 134),
        ("text-clip", "text-overflow", "clip", 134),
        ("whitespace-normal", "white-space", "normal", 135),
        ("whitespace-nowrap", "white-space", "nowrap", 135),
        ("whitespace-pre", "white-space", "pre", 135),
        ("whitespace-pre-line", "white-space", "pre-line", 135),
        ("whitespace-pre-wrap", "white-space", "pre-wrap", 135),
        ("break-normal", "overflow-wrap", "normal", 136),
        ("break-words", "overflow-wrap", "break-word", 136),
        ("wrap-break-word", "overflow-wrap", "break-word", 136),
        ("wrap-anywhere", "overflow-wrap", "anywhere", 136),
        ("overflow-wrap-anywhere", "overflow-wrap", "anywhere", 136),
        ("wrap-normal", "overflow-wrap", "normal", 136),
        ("break-all", "word-break", "break-all", 136),
        ("break-keep", "word-break", "keep-all", 136),
        ("align-sub", "vertical-align", "sub", 139),
        ("align-super", "vertical-align", "super", 139),
        ("hyphens-none", "hyphens", "none", 139),
        ("hyphens-manual", "hyphens", "manual", 139),
        ("hyphens-auto", "hyphens", "auto", 139),
        ("underline", "text-decoration-line", "underline", 140),
        ("overline", "text-decoration-line", "overline", 140),
        ("line-through", "text-decoration-line", "line-through", 140),
        ("no-underline", "text-decoration-line", "none", 140),
        ("decoration-solid", "text-decoration-style", "solid", 141),
        ("decoration-double", "text-decoration-style", "double", 141),
        ("decoration-dotted", "text-decoration-style", "dotted", 141),
        ("decoration-dashed", "text-decoration-style", "dashed", 141),
        ("decoration-wavy", "text-decoration-style", "wavy", 141),
        ("bg-fixed", "background-attachment", "fixed", 150),
        ("bg-local", "background-attachment", "local", 150),
        ("bg-scroll", "background-attachment", "scroll", 150),
        ("bg-clip-border", "background-clip", "border-box", 151),
        ("bg-clip-padding", "background-clip", "padding-box", 151),
        ("bg-clip-content", "background-clip", "content-box", 151),
        ("bg-clip-text", "background-clip", "text", 151),
        ("bg-origin-border", "background-origin", "border-box", 152),
        ("bg-origin-padding", "background-origin", "padding-box", 152),
        ("bg-origin-content", "background-origin", "content-box", 152),
        ("bg-no-repeat", "background-repeat", "no-repeat", 153),
        ("bg-repeat", "background-repeat", "repeat", 153),
        ("bg-repeat-x", "background-repeat", "repeat-x", 153),
        ("bg-repeat-y", "background-repeat", "repeat-y", 153),
        ("bg-repeat-round", "background-repeat", "round", 153),
        ("bg-repeat-space", "background-repeat", "space", 153),
        ("bg-cover", "background-size", "cover", 154),
        ("bg-contain", "background-size", "contain", 154),
        ("bg-auto", "background-size", "auto", 154),
        ("bg-none", "background-image", "none", 155),
        ("bg-bottom", "background-position", "bottom", 149),
        ("bg-center", "background-position", "center", 149),
        ("bg-left", "background-position", "left", 149),
        ("bg-left-bottom", "background-position", "left bottom", 149),
        ("bg-left-top", "background-position", "left top", 149),
        ("bg-right", "background-position", "right", 149),
        ("bg-right-bottom", "background-position", "right bottom", 149),
        ("bg-right-top", "background-position", "right top", 149),
        ("bg-top", "background-position", "top", 149),
        ("bg-top-left", "background-position", "left top", 149),
        ("bg-top-right", "background-position", "right top", 149),
        ("bg-bottom-left", "background-position", "left bottom", 149),
        ("bg-bottom-right", "background-position", "right bottom", 149),
        ("border-solid", "border-style", "solid", 160),
        ("border-dashed", "border-style", "dashed", 160),
        ("border-dotted", "border-style", "dotted", 160),
        ("border-double", "border-style", "double", 160),
        ("border-hidden", "border-style", "hidden", 160),
        ("border-none", "border-style", "none", 160),
        ("outline-none", "outline", "2px solid transparent", 170),
        ("outline", "outline-style", "solid", 170),
        ("shadow-none", "box-shadow", "none", 180),
        ("shadow", "box-shadow", "0 1px 3px 0 rgb(0 0 0 / 0.1)", 180),
        ("shadow-sm", "box-shadow", "0 1px 2px 0 rgb(0 0 0 / 0.05)", 180),
        ("shadow-md", "box-shadow", "0 4px 6px -1px rgb(0 0 0 / 0.1)", 180),
        ("shadow-lg", "box-shadow", "0 10px 15px -3px rgb(0 0 0 / 0.1)", 180),
        ("shadow-xl", "box-shadow", "0 20px 25px -5px rgb(0 0 0 / 0.1)", 180),
        ("shadow-2xl", "box-shadow", "0 25px 50px -12px rgb(0 0 0 / 0.25)", 180),
        ("shadow-inner", "box-shadow", "inset 0 2px 4px 0 rgb(0 0 0 / 0.05)", 180),
        ("filter-none", "filter", "none", 182),
        ("backdrop-filter-none", "backdrop-filter", "none", 184),
        ("transform-none", "transform", "none", 196),
        ("transform-border", "transform-box", "border-box", 190),
        ("transform-content", "transform-box", "content-box", 190),
        ("transform-fill", "transform-box", "fill-box", 190),
        ("transform-stroke", "transform-box", "stroke-box", 190),
        ("transform-view", "transform-box", "view-box", 190),
        ("rotate-none", "rotate", "none", 193),
        ("scale-none", "scale", "none", 194),
        ("translate-none", "translate", "none", 192),
        ("container-type-normal", "container-type", "normal", 31),
        ("container-type-inline-size", "container-type", "inline-size", 31),
        ("container-type-size", "container-type", "size", 31),
        ("transform-flat", "transform-style", "flat", 190),
        ("transform-3d", "transform-style", "preserve-3d", 190),
        ("perspective-none", "perspective", "none", 191),
        ("perspective-dramatic", "perspective", "100px", 191),
        ("perspective-near", "perspective", "300px", 191),
        ("perspective-normal", "perspective", "500px", 191),
        ("perspective-midrange", "perspective", "800px", 191),
        ("perspective-distant", "perspective", "1200px", 191),
        ("backface-hidden", "backface-visibility", "hidden", 192),
        ("backface-visible", "backface-visibility", "visible", 192),
        ("transform-flat", "transform-style", "flat", 191),
        ("transform-3d", "transform-style", "preserve-3d", 191),
        ("transition-none", "transition-property", "none", 200),
        ("transition-all", "transition-property", "all", 200),
        ("transition", "transition-property", "color, background-color, border-color, outline-color, text-decoration-color, fill, stroke, opacity, box-shadow, transform, filter, backdrop-filter", 200),
        ("transition-colors", "transition-property", "color, background-color, border-color, outline-color, text-decoration-color, fill, stroke", 200),
        ("transition-opacity", "transition-property", "opacity", 200),
        ("transition-shadow", "transition-property", "box-shadow", 200),
        ("transition-transform", "transition-property", "transform", 200),
        ("transition-discrete", "transition-behavior", "allow-discrete", 201),
        ("transition-normal", "transition-behavior", "normal", 201),
        ("ease-linear", "transition-timing-function", "linear", 202),
        ("ease-in", "transition-timing-function", "cubic-bezier(0.4, 0, 1, 1)", 202),
        ("ease-out", "transition-timing-function", "cubic-bezier(0, 0, 0.2, 1)", 202),
        ("ease-in-out", "transition-timing-function", "cubic-bezier(0.4, 0, 0.2, 1)", 202),
        ("animate-none", "animation", "none", 210),
        ("animate-spin", "animation", "spin 1s linear infinite", 210),
        ("animate-ping", "animation", "ping 1s cubic-bezier(0, 0, 0.2, 1) infinite", 210),
        ("animate-pulse", "animation", "pulse 2s cubic-bezier(0.4, 0, 0.6, 1) infinite", 210),
        ("animate-bounce", "animation", "bounce 1s infinite", 210),
        ("pointer-events-none", "pointer-events", "none", 220),
        ("pointer-events-auto", "pointer-events", "auto", 220),
        ("select-none", "user-select", "none", 221),
        ("select-text", "user-select", "text", 221),
        ("select-all", "user-select", "all", 221),
        ("select-auto", "user-select", "auto", 221),
        ("resize-none", "resize", "none", 222),
        ("resize-y", "resize", "vertical", 222),
        ("resize-x", "resize", "horizontal", 222),
        ("resize", "resize", "both", 222),
        ("scroll-auto", "scroll-behavior", "auto", 223),
        ("scroll-smooth", "scroll-behavior", "smooth", 223),
        ("touch-auto", "touch-action", "auto", 224),
        ("touch-none", "touch-action", "none", 224),
        ("touch-pan-x", "touch-action", "pan-x", 224),
        ("touch-pan-y", "touch-action", "pan-y", 224),
        ("touch-pan-left", "touch-action", "pan-left", 224),
        ("touch-pan-right", "touch-action", "pan-right", 224),
        ("touch-pan-up", "touch-action", "pan-up", 224),
        ("touch-pan-down", "touch-action", "pan-down", 224),
        ("touch-pinch-zoom", "touch-action", "pinch-zoom", 224),
        ("touch-manipulation", "touch-action", "manipulation", 224),
        ("snap-start", "scroll-snap-align", "start", 225),
        ("snap-end", "scroll-snap-align", "end", 225),
        ("snap-center", "scroll-snap-align", "center", 225),
        ("snap-align-none", "scroll-snap-align", "none", 225),
        ("snap-none", "scroll-snap-type", "none", 226),
        ("snap-x", "scroll-snap-type", "x var(--tw-scroll-snap-strictness, mandatory)", 226),
        ("snap-y", "scroll-snap-type", "y var(--tw-scroll-snap-strictness, mandatory)", 226),
        ("snap-mandatory", "--tw-scroll-snap-strictness", "mandatory", 226),
        ("snap-proximity", "--tw-scroll-snap-strictness", "proximity", 226),
        ("snap-normal", "scroll-snap-stop", "normal", 225),
        ("snap-always", "scroll-snap-stop", "always", 225),
        ("text-nowrap", "text-wrap", "nowrap", 127),
        ("columns-xs", "columns", "20rem", 27),
        ("columns-sm", "columns", "24rem", 27),
        ("columns-md", "columns", "28rem", 27),
        ("columns-lg", "columns", "32rem", 27),
        ("columns-xl", "columns", "36rem", 27),
        ("columns-2xl", "columns", "42rem", 27),
        ("columns-3xl", "columns", "48rem", 27),
        ("columns-4xl", "columns", "56rem", 27),
        ("columns-5xl", "columns", "64rem", 27),
        ("columns-6xl", "columns", "72rem", 27),
        ("columns-7xl", "columns", "80rem", 27),
        ("appearance-none", "appearance", "none", 225),
        ("appearance-auto", "appearance", "auto", 225),
        ("forced-color-adjust-auto", "forced-color-adjust", "auto", 225),
        ("forced-color-adjust-none", "forced-color-adjust", "none", 225),
        ("scheme-normal", "color-scheme", "normal", 225),
        ("scheme-dark", "color-scheme", "dark", 225),
        ("scheme-light", "color-scheme", "light", 225),
        ("scheme-light-dark", "color-scheme", "light dark", 225),
        ("scheme-only-dark", "color-scheme", "only dark", 225),
        ("scheme-only-light", "color-scheme", "only light", 225),
        ("scrollbar-auto", "scrollbar-width", "auto", 225),
        ("scrollbar-thin", "scrollbar-width", "thin", 225),
        ("scrollbar-none", "scrollbar-width", "none", 225),
        ("scrollbar-gutter-auto", "scrollbar-gutter", "auto", 225),
        ("scrollbar-gutter-stable", "scrollbar-gutter", "stable", 225),
        ("scrollbar-gutter-both", "scrollbar-gutter", "stable both-edges", 225),
        ("accent-auto", "accent-color", "auto", 229),
        ("duration-initial", "transition-duration", "initial", 176),
        ("shadow-initial", "--tw-shadow-color", "initial", 180),
        ("inset-shadow-initial", "--tw-inset-shadow-color", "initial", 180),
        ("text-shadow-initial", "--tw-text-shadow-color", "initial", 188),
        ("bg-inherit", "background-color", "inherit", 40),
        ("bg-current", "background-color", "currentColor", 40),
        ("text-inherit", "color", "inherit", 41),
        ("text-current", "color", "currentColor", 41),
        ("text-transparent", "color", "transparent", 41),
        ("border-transparent", "border-color", "transparent", 42),
        ("border-current", "border-color", "currentColor", 42),
        ("content-none", "content", "none", 240),
        ("normal-nums", "font-variant-numeric", "normal", 125),
        ("ordinal", "font-variant-numeric", "ordinal", 125),
        ("slashed-zero", "font-variant-numeric", "slashed-zero", 125),
        ("lining-nums", "font-variant-numeric", "lining-nums", 125),
        ("oldstyle-nums", "font-variant-numeric", "oldstyle-nums", 125),
        ("proportional-nums", "font-variant-numeric", "proportional-nums", 125),
        ("tabular-nums", "font-variant-numeric", "tabular-nums", 125),
        ("diagonal-fractions", "font-variant-numeric", "diagonal-fractions", 125),
        ("stacked-fractions", "font-variant-numeric", "stacked-fractions", 125),
        ("content-auto", "content-visibility", "auto", 241),
        ("contain-none", "contain", "none", 242),
        ("contain-content", "contain", "content", 242),
        ("contain-strict", "contain", "strict", 242),
        ("field-sizing-content", "field-sizing", "content", 243),
        ("field-sizing-fixed", "field-sizing", "fixed", 243),
        ("text-xs", "font-size", "0.75rem", 124),
        ("text-sm", "font-size", "0.875rem", 124),
        ("text-base", "font-size", "1rem", 124),
        ("text-lg", "font-size", "1.125rem", 124),
        ("text-xl", "font-size", "1.25rem", 124),
        ("text-2xl", "font-size", "1.5rem", 124),
        ("text-3xl", "font-size", "1.875rem", 124),
        ("text-4xl", "font-size", "2.25rem", 124),
        ("text-5xl", "font-size", "3rem", 124),
        ("text-6xl", "font-size", "3.75rem", 124),
        ("text-7xl", "font-size", "4.5rem", 124),
        ("text-8xl", "font-size", "6rem", 124),
        ("text-9xl", "font-size", "8rem", 124),
    ] {
        registry.register(name, UtilityDefinition::static_declaration(property, value, order));
    }

    for (name, value) in [
        ("mask-add", "add"),
        ("mask-subtract", "subtract"),
        ("mask-intersect", "intersect"),
        ("mask-exclude", "exclude"),
    ] {
        registry.register(
            name,
            UtilityDefinition::composite(
                vec![
                    (
                        "mask-composite".to_owned(),
                        format!("var(--tw-mask-composite-layers,{value})"),
                    ),
                    ("--tw-mask-composite".to_owned(), value.to_owned()),
                ],
                229,
            ),
        );
    }

    registry.register(
        "container",
        UtilityDefinition::composite(vec![("width".to_owned(), "100%".to_owned())], 9),
    );

    for (name, variable, value) in [
        ("contain-size", "--tw-contain-size", "size"),
        ("contain-inline-size", "--tw-contain-size", "inline-size"),
        ("contain-layout", "--tw-contain-layout", "layout"),
        ("contain-paint", "--tw-contain-paint", "paint"),
        ("contain-style", "--tw-contain-style", "style"),
    ] {
        registry.register(
            name,
            UtilityDefinition::composite(
                vec![
                    (variable.to_owned(), value.to_owned()),
                    ("contain".to_owned(), contain_composition().to_owned()),
                ],
                242,
            ),
        );
    }

    for (name, value, order) in [
        ("transform-cpu", transform_composition().to_owned(), 190),
        ("transform-gpu", format!("translateZ(0) {}", transform_composition()), 190),
        ("translate-3d", transform_composition().to_owned(), 192),
        ("scale-3d", transform_composition().to_owned(), 194),
    ] {
        registry.register(
            name,
            UtilityDefinition::composite(vec![("transform".to_owned(), value)], order),
        );
    }

    for (family, kind) in [
        ("blur", FilterKind::Blur),
        ("brightness", FilterKind::Brightness),
        ("contrast", FilterKind::Contrast),
        ("grayscale", FilterKind::Grayscale),
        ("hue-rotate", FilterKind::HueRotate),
        ("invert", FilterKind::Invert),
        ("saturate", FilterKind::Saturate),
        ("sepia", FilterKind::Sepia),
    ] {
        registry.register(family, UtilityDefinition::filter(kind, false, 181));
    }
    registry.register("drop-shadow", UtilityDefinition::drop_shadow(181));
    registry.register(
        "inset-shadow",
        UtilityDefinition::functional("box-shadow", ValueNamespace::InsetShadow, false, false, 180),
    );
    registry.register("ring", UtilityDefinition::ring(false, 181));
    registry.register("ring-offset", UtilityDefinition::ring(true, 181));
    registry.register("inset-ring", UtilityDefinition::inset_ring(181));
    registry.register(
        "ring-inset",
        UtilityDefinition::composite(
            vec![
                ("--tw-ring-inset".to_owned(), "inset".to_owned()),
                ("box-shadow".to_owned(), ring_composition().to_owned()),
            ],
            181,
        ),
    );
    for (family, kind) in [
        ("backdrop-blur", FilterKind::Blur),
        ("backdrop-brightness", FilterKind::Brightness),
        ("backdrop-contrast", FilterKind::Contrast),
        ("backdrop-grayscale", FilterKind::Grayscale),
        ("backdrop-hue-rotate", FilterKind::HueRotate),
        ("backdrop-invert", FilterKind::Invert),
        ("backdrop-opacity", FilterKind::Opacity),
        ("backdrop-saturate", FilterKind::Saturate),
        ("backdrop-sepia", FilterKind::Sepia),
    ] {
        registry.register(family, UtilityDefinition::filter(kind, true, 183));
    }

    registry.register(
        "transform",
        UtilityDefinition::static_declaration("transform", transform_composition(), 190),
    );
    for (family, operation, order) in [
        ("translate", TransformOperation::Translate, 192),
        ("translate-x", TransformOperation::TranslateX, 192),
        ("translate-y", TransformOperation::TranslateY, 192),
        ("translate-z", TransformOperation::TranslateZ, 192),
        ("rotate", TransformOperation::Rotate, 193),
        ("rotate-x", TransformOperation::RotateX, 193),
        ("rotate-y", TransformOperation::RotateY, 193),
        ("rotate-z", TransformOperation::RotateZ, 193),
        ("scale", TransformOperation::Scale, 194),
        ("scale-x", TransformOperation::ScaleX, 194),
        ("scale-y", TransformOperation::ScaleY, 194),
        ("scale-z", TransformOperation::ScaleZ, 194),
        ("skew", TransformOperation::Skew, 195),
        ("skew-x", TransformOperation::SkewX, 195),
        ("skew-y", TransformOperation::SkewY, 195),
    ] {
        registry.register(family, UtilityDefinition::transform(operation, order));
    }

    for (name, property, namespace, negative, order) in [
        ("aspect", "aspect-ratio", ValueNamespace::Raw, false, 26),
        ("container-name", "container-name", ValueNamespace::Raw, true, 31),
        ("columns", "columns", ValueNamespace::Number, false, 27),
        ("break-after", "break-after", ValueNamespace::Raw, false, 28),
        ("break-before", "break-before", ValueNamespace::Raw, false, 28),
        ("break-inside", "break-inside", ValueNamespace::Raw, false, 28),
        ("object-position", "object-position", ValueNamespace::Raw, false, 29),
        ("overflow-x", "overflow-x", ValueNamespace::Raw, false, 24),
        ("overflow-y", "overflow-y", ValueNamespace::Raw, false, 24),
        ("overscroll-x", "overscroll-behavior-x", ValueNamespace::Raw, false, 25),
        ("overscroll-y", "overscroll-behavior-y", ValueNamespace::Raw, false, 25),
        ("inset", "inset", ValueNamespace::Spacing, true, 31),
        ("inset-x", "inset-inline", ValueNamespace::Spacing, true, 31),
        ("inset-y", "inset-block", ValueNamespace::Spacing, true, 31),
        ("top", "top", ValueNamespace::Spacing, true, 31),
        ("right", "right", ValueNamespace::Spacing, true, 31),
        ("bottom", "bottom", ValueNamespace::Spacing, true, 31),
        ("left", "left", ValueNamespace::Spacing, true, 31),
        ("start", "inset-inline-start", ValueNamespace::Spacing, true, 31),
        ("end", "inset-inline-end", ValueNamespace::Spacing, true, 31),
        ("basis", "flex-basis", ValueNamespace::Width, false, 76),
        ("order", "order", ValueNamespace::Integer, false, 77),
        ("grow", "flex-grow", ValueNamespace::Number, false, 73),
        ("shrink", "flex-shrink", ValueNamespace::Number, false, 74),
        ("z", "z-index", ValueNamespace::ZIndex, true, 78),
        ("grid-rows", "grid-template-rows", ValueNamespace::Raw, false, 78),
        ("grid-flow", "grid-auto-flow", ValueNamespace::Raw, false, 79),
        ("auto-cols", "grid-auto-columns", ValueNamespace::Raw, false, 80),
        ("auto-rows", "grid-auto-rows", ValueNamespace::Raw, false, 80),
        ("grid-column", "grid-column", ValueNamespace::Raw, false, 81),
        ("grid-row", "grid-row", ValueNamespace::Raw, false, 81),
        ("justify-items", "justify-items", ValueNamespace::Raw, false, 82),
        ("justify-self", "justify-self", ValueNamespace::Raw, false, 83),
        ("align-content", "align-content", ValueNamespace::Raw, false, 84),
        ("align-self", "align-self", ValueNamespace::Raw, false, 85),
        ("list-image", "list-style-image", ValueNamespace::Raw, false, 137),
        ("content", "content", ValueNamespace::Raw, false, 240),
        ("contain", "contain", ValueNamespace::Raw, true, 242),
        ("filter", "filter", ValueNamespace::Raw, false, 181),
        ("backdrop-filter", "backdrop-filter", ValueNamespace::Raw, false, 182),
        ("zoom", "zoom", ValueNamespace::Number, false, 196),
        ("place-content", "place-content", ValueNamespace::Raw, false, 86),
        ("place-items", "place-items", ValueNamespace::Raw, false, 87),
        ("place-self", "place-self", ValueNamespace::Raw, false, 88),
        ("font", "font-family", ValueNamespace::FontFamily, false, 122),
        ("font-family", "font-family", ValueNamespace::FontFamily, false, 122),
        ("font-size", "font-size", ValueNamespace::FontSize, false, 124),
        ("leading", "line-height", ValueNamespace::LineHeight, false, 123),
        ("line-height", "line-height", ValueNamespace::LineHeight, false, 123),
        ("tracking", "letter-spacing", ValueNamespace::LetterSpacing, false, 124),
        ("letter-spacing", "letter-spacing", ValueNamespace::LetterSpacing, false, 124),
        ("font-stretch", "font-stretch", ValueNamespace::Raw, false, 125),
        ("font-variant", "font-variant", ValueNamespace::Raw, false, 123),
        ("indent", "text-indent", ValueNamespace::Spacing, false, 131),
        ("text-indent", "text-indent", ValueNamespace::Spacing, false, 131),
        ("text-wrap", "text-wrap", ValueNamespace::Raw, false, 132),
        ("tab", "tab-size", ValueNamespace::Raw, false, 132),
        ("font-features", "font-feature-settings", ValueNamespace::Raw, false, 125),
        ("text-decoration", "text-decoration-color", ValueNamespace::Color, false, 142),
        ("text-underline", "text-underline-offset", ValueNamespace::Raw, false, 143),
        ("decoration", "text-decoration-thickness", ValueNamespace::Raw, false, 142),
        ("underline-offset", "text-underline-offset", ValueNamespace::Raw, false, 143),
        ("bg-position", "background-position", ValueNamespace::Raw, false, 149),
        ("bg-size", "background-size", ValueNamespace::Raw, false, 154),
        ("border-spacing", "border-spacing", ValueNamespace::Spacing, false, 162),
        ("outline-width", "outline-width", ValueNamespace::PixelLength, false, 170),
        ("outline-offset", "outline-offset", ValueNamespace::PixelLength, true, 171),
        ("stroke-width", "stroke-width", ValueNamespace::PixelLength, false, 229),
        ("opacity", "opacity", ValueNamespace::Percentage, false, 185),
        ("mix-blend", "mix-blend-mode", ValueNamespace::Raw, false, 186),
        ("bg-blend", "background-blend-mode", ValueNamespace::Raw, false, 187),
        ("perspective", "perspective", ValueNamespace::Length, false, 191),
        ("perspective-origin", "perspective-origin", ValueNamespace::Raw, false, 191),
        ("origin", "transform-origin", ValueNamespace::Raw, false, 192),
        ("animate", "animation", ValueNamespace::Raw, false, 210),
        ("delay", "transition-delay", ValueNamespace::Duration, false, 203),
        ("duration", "transition-duration", ValueNamespace::Duration, false, 204),
        ("cursor", "cursor", ValueNamespace::Raw, false, 225),
        ("will-change", "will-change", ValueNamespace::Raw, false, 226),
        ("scroll-m", "scroll-margin", ValueNamespace::Spacing, true, 227),
        ("scroll-mx", "scroll-margin-inline", ValueNamespace::Spacing, true, 227),
        ("scroll-my", "scroll-margin-block", ValueNamespace::Spacing, true, 227),
        ("scroll-mt", "scroll-margin-top", ValueNamespace::Spacing, true, 227),
        ("scroll-mr", "scroll-margin-right", ValueNamespace::Spacing, true, 227),
        ("scroll-mb", "scroll-margin-bottom", ValueNamespace::Spacing, true, 227),
        ("scroll-ml", "scroll-margin-left", ValueNamespace::Spacing, true, 227),
        ("scroll-p", "scroll-padding", ValueNamespace::Spacing, false, 228),
        ("scroll-px", "scroll-padding-inline", ValueNamespace::Spacing, false, 228),
        ("scroll-py", "scroll-padding-block", ValueNamespace::Spacing, false, 228),
        ("scroll-pt", "scroll-padding-top", ValueNamespace::Spacing, false, 228),
        ("scroll-pr", "scroll-padding-right", ValueNamespace::Spacing, false, 228),
        ("scroll-pb", "scroll-padding-bottom", ValueNamespace::Spacing, false, 228),
        ("scroll-pl", "scroll-padding-left", ValueNamespace::Spacing, false, 228),
        ("fill", "fill", ValueNamespace::Color, false, 229),
        ("stroke", "stroke", ValueNamespace::Color, false, 229),
        ("accent", "accent-color", ValueNamespace::Color, false, 229),
        ("caret", "caret-color", ValueNamespace::Color, false, 229),
        ("bg-linear", "background-image", ValueNamespace::Raw, true, 156),
        ("bg-radial", "background-image", ValueNamespace::Raw, false, 156),
        ("bg-conic", "background-image", ValueNamespace::Raw, true, 156),
        ("from", "--tw-gradient-from", ValueNamespace::Color, false, 157),
        ("via", "--tw-gradient-stops", ValueNamespace::Color, false, 158),
        ("to", "--tw-gradient-to", ValueNamespace::Color, false, 159),
        ("col", "grid-column", ValueNamespace::Raw, false, 89),
        ("row", "grid-row", ValueNamespace::Raw, false, 89),
        ("mask", "mask-image", ValueNamespace::Raw, false, 230),
        ("mask-type", "mask-type", ValueNamespace::Raw, false, 230),
        ("mask-clip", "mask-clip", ValueNamespace::Raw, false, 230),
        ("mask-mode", "mask-mode", ValueNamespace::Raw, false, 230),
        ("mask-composite", "mask-composite", ValueNamespace::Raw, false, 230),
        ("mask-origin", "mask-origin", ValueNamespace::Raw, false, 230),
        ("mask-position", "mask-position", ValueNamespace::Raw, false, 230),
        ("mask-repeat", "mask-repeat", ValueNamespace::Raw, false, 230),
        ("mask-size", "mask-size", ValueNamespace::Raw, false, 230),
    ] {
        registry.register(
            name,
            UtilityDefinition::functional(
                property,
                namespace,
                !matches!(name, "mask-repeat" | "text-wrap" | "grow" | "shrink" | "content"),
                negative,
                order,
            ),
        );
    }
    registry.register(
        "ease",
        UtilityDefinition::functional(
            "transition-timing-function",
            ValueNamespace::Ease,
            true,
            false,
            202,
        ),
    );
    registry.register(
        "text-shadow",
        UtilityDefinition::functional("text-shadow", ValueNamespace::TextShadow, false, false, 188),
    );

    registry.register("mask-linear", UtilityDefinition::mask(MaskKind::LinearPosition, 230));
    registry.register("mask-radial", UtilityDefinition::mask(MaskKind::RadialSize, 230));
    registry.register("mask-radial-at", UtilityDefinition::mask(MaskKind::RadialPosition, 230));
    registry.register("mask-conic", UtilityDefinition::mask(MaskKind::ConicPosition, 230));
    for (family, gradient, stop) in [
        ("mask-linear-from", MaskGradient::Linear, MaskStop::From),
        ("mask-linear-to", MaskGradient::Linear, MaskStop::To),
        ("mask-radial-from", MaskGradient::Radial, MaskStop::From),
        ("mask-radial-to", MaskGradient::Radial, MaskStop::To),
        ("mask-conic-from", MaskGradient::Conic, MaskStop::From),
        ("mask-conic-to", MaskGradient::Conic, MaskStop::To),
    ] {
        registry.register(
            family,
            UtilityDefinition::mask(MaskKind::GradientStop { gradient, stop }, 230),
        );
    }
    for (family, edges, stop) in [
        ("mask-x-from", &["right", "left"][..], MaskStop::From),
        ("mask-x-to", &["right", "left"][..], MaskStop::To),
        ("mask-y-from", &["top", "bottom"][..], MaskStop::From),
        ("mask-y-to", &["top", "bottom"][..], MaskStop::To),
        ("mask-t-from", &["top"][..], MaskStop::From),
        ("mask-t-to", &["top"][..], MaskStop::To),
        ("mask-r-from", &["right"][..], MaskStop::From),
        ("mask-r-to", &["right"][..], MaskStop::To),
        ("mask-b-from", &["bottom"][..], MaskStop::From),
        ("mask-b-to", &["bottom"][..], MaskStop::To),
        ("mask-l-from", &["left"][..], MaskStop::From),
        ("mask-l-to", &["left"][..], MaskStop::To),
    ] {
        registry.register(family, UtilityDefinition::mask(MaskKind::EdgeStop { edges, stop }, 231));
    }

    for (name, property, value, order) in [
        ("text-left", "text-align", "left", 125),
        ("text-center", "text-align", "center", 125),
        ("text-right", "text-align", "right", 125),
        ("text-justify", "text-align", "justify", 125),
        ("text-start", "text-align", "start", 125),
        ("text-end", "text-align", "end", 125),
        ("font-thin", "font-weight", "100", 126),
        ("font-extralight", "font-weight", "200", 126),
        ("font-light", "font-weight", "300", 126),
        ("font-normal", "font-weight", "400", 126),
        ("font-medium", "font-weight", "500", 126),
        ("font-semibold", "font-weight", "600", 126),
        ("font-bold", "font-weight", "700", 126),
        ("font-extrabold", "font-weight", "800", 126),
        ("font-black", "font-weight", "900", 126),
        ("font-sans", "font-family", "ui-sans-serif, system-ui, sans-serif", 122),
        ("font-serif", "font-family", "ui-serif, Georgia, serif", 122),
        ("font-mono", "font-family", "ui-monospace, SFMono-Regular, monospace", 122),
        ("leading-none", "line-height", "1", 123),
        ("leading-tight", "line-height", "1.25", 123),
        ("leading-snug", "line-height", "1.375", 123),
        ("leading-normal", "line-height", "1.5", 123),
        ("leading-relaxed", "line-height", "1.625", 123),
        ("leading-loose", "line-height", "2", 123),
    ] {
        registry.register(name, UtilityDefinition::static_declaration(property, value, order));
    }

    for (name, property, value, order) in [
        ("grid-cols-none", "grid-template-columns", "none", 62),
        ("grid-cols-subgrid", "grid-template-columns", "subgrid", 62),
        ("grid-rows-none", "grid-template-rows", "none", 78),
        ("grid-rows-subgrid", "grid-template-rows", "subgrid", 78),
        ("auto-cols-auto", "grid-auto-columns", "auto", 80),
        ("auto-cols-min", "grid-auto-columns", "min-content", 80),
        ("auto-cols-max", "grid-auto-columns", "max-content", 80),
        ("auto-cols-fr", "grid-auto-columns", "minmax(0, 1fr)", 80),
        ("auto-rows-auto", "grid-auto-rows", "auto", 80),
        ("auto-rows-min", "grid-auto-rows", "min-content", 80),
        ("auto-rows-max", "grid-auto-rows", "max-content", 80),
        ("auto-rows-fr", "grid-auto-rows", "minmax(0, 1fr)", 80),
        ("basis-auto", "flex-basis", "auto", 76),
        ("basis-full", "flex-basis", "100%", 76),
        ("items-start", "align-items", "flex-start", 60),
        ("items-end", "align-items", "flex-end", 60),
        ("items-center", "align-items", "center", 60),
        ("items-center-safe", "align-items", "safe center", 60),
        ("items-end-safe", "align-items", "safe flex-end", 60),
        ("items-baseline", "align-items", "baseline", 60),
        ("items-baseline-first", "align-items", "first baseline", 60),
        ("items-baseline-last", "align-items", "last baseline", 60),
        ("items-stretch", "align-items", "stretch", 60),
        ("self-auto", "align-self", "auto", 64),
        ("self-start", "align-self", "flex-start", 64),
        ("self-end", "align-self", "flex-end", 64),
        ("self-center", "align-self", "center", 64),
        ("self-center-safe", "align-self", "safe center", 64),
        ("self-end-safe", "align-self", "safe flex-end", 64),
        ("self-stretch", "align-self", "stretch", 64),
        ("self-baseline", "align-self", "baseline", 64),
        ("self-baseline-first", "align-self", "first baseline", 64),
        ("self-baseline-last", "align-self", "last baseline", 64),
        ("justify-normal", "justify-content", "normal", 61),
        ("justify-start", "justify-content", "flex-start", 61),
        ("justify-end", "justify-content", "flex-end", 61),
        ("justify-center", "justify-content", "center", 61),
        ("justify-center-safe", "justify-content", "safe center", 61),
        ("justify-end-safe", "justify-content", "safe flex-end", 61),
        ("justify-baseline", "justify-content", "baseline", 61),
        ("justify-between", "justify-content", "space-between", 61),
        ("justify-around", "justify-content", "space-around", 61),
        ("justify-evenly", "justify-content", "space-evenly", 61),
        ("justify-stretch", "justify-content", "stretch", 61),
        ("content-normal", "align-content", "normal", 63),
        ("content-center", "align-content", "center", 63),
        ("content-start", "align-content", "flex-start", 63),
        ("content-end", "align-content", "flex-end", 63),
        ("content-between", "align-content", "space-between", 63),
        ("content-around", "align-content", "space-around", 63),
        ("content-evenly", "align-content", "space-evenly", 63),
        ("content-baseline", "align-content", "baseline", 63),
        ("content-stretch", "align-content", "stretch", 63),
        ("mask-none", "mask-image", "none", 232),
        ("mask-clip-border", "mask-clip", "border-box", 230),
        ("mask-clip-padding", "mask-clip", "padding-box", 230),
        ("mask-clip-content", "mask-clip", "content-box", 230),
        ("mask-clip-fill", "mask-clip", "fill-box", 230),
        ("mask-clip-stroke", "mask-clip", "stroke-box", 230),
        ("mask-clip-view", "mask-clip", "view-box", 230),
        ("mask-origin-border", "mask-origin", "border-box", 230),
        ("mask-origin-padding", "mask-origin", "padding-box", 230),
        ("mask-origin-content", "mask-origin", "content-box", 230),
        ("mask-origin-fill", "mask-origin", "fill-box", 230),
        ("mask-origin-stroke", "mask-origin", "stroke-box", 230),
        ("mask-origin-view", "mask-origin", "view-box", 230),
        ("mask-alpha", "mask-mode", "alpha", 230),
        ("mask-luminance", "mask-mode", "luminance", 230),
        ("mask-match", "mask-mode", "match-source", 230),
        ("mask-type-alpha", "mask-type", "alpha", 230),
        ("mask-type-luminance", "mask-type", "luminance", 230),
        ("mask-auto", "mask-size", "auto", 230),
        ("mask-cover", "mask-size", "cover", 230),
        ("mask-contain", "mask-size", "contain", 230),
        ("mask-top", "mask-position", "top", 230),
        ("mask-top-left", "mask-position", "left top", 230),
        ("mask-top-right", "mask-position", "right top", 230),
        ("mask-bottom", "mask-position", "bottom", 230),
        ("mask-bottom-left", "mask-position", "left bottom", 230),
        ("mask-bottom-right", "mask-position", "right bottom", 230),
        ("mask-left", "mask-position", "left", 230),
        ("mask-right", "mask-position", "right", 230),
        ("mask-center", "mask-position", "center", 230),
        ("mask-no-repeat", "mask-repeat", "no-repeat", 230),
        ("mask-repeat-x", "mask-repeat", "repeat-x", 230),
        ("mask-repeat-y", "mask-repeat", "repeat-y", 230),
        ("mask-repeat-round", "mask-repeat", "round", 230),
        ("mask-repeat-space", "mask-repeat", "space", 230),
        ("mask-no-clip", "mask-clip", "no-clip", 230),
        ("mask-circle", "--tw-mask-radial-shape", "circle", 230),
        ("mask-ellipse", "--tw-mask-radial-shape", "ellipse", 230),
        ("mask-radial-closest-side", "--tw-mask-radial-size", "closest-side", 230),
        ("mask-radial-farthest-side", "--tw-mask-radial-size", "farthest-side", 230),
        ("mask-radial-closest-corner", "--tw-mask-radial-size", "closest-corner", 230),
        ("mask-radial-farthest-corner", "--tw-mask-radial-size", "farthest-corner", 230),
        ("mask-radial-at-top", "--tw-mask-radial-position", "top", 230),
        ("mask-radial-at-top-left", "--tw-mask-radial-position", "top left", 230),
        ("mask-radial-at-top-right", "--tw-mask-radial-position", "top right", 230),
        ("mask-radial-at-bottom", "--tw-mask-radial-position", "bottom", 230),
        ("mask-radial-at-bottom-left", "--tw-mask-radial-position", "bottom left", 230),
        ("mask-radial-at-bottom-right", "--tw-mask-radial-position", "bottom right", 230),
        ("mask-radial-at-left", "--tw-mask-radial-position", "left", 230),
        ("mask-radial-at-right", "--tw-mask-radial-position", "right", 230),
        ("mask-radial-at-center", "--tw-mask-radial-position", "center", 230),
        ("fill-none", "fill", "none", 229),
        ("stroke-none", "stroke", "none", 229),
        ("stroke-0", "stroke-width", "0", 229),
        ("stroke-1", "stroke-width", "1", 229),
        ("stroke-2", "stroke-width", "2", 229),
        ("text-balance", "text-wrap", "balance", 132),
        ("text-pretty", "text-wrap", "pretty", 132),
        ("decoration-auto", "text-decoration-thickness", "auto", 142),
        ("decoration-from-font", "text-decoration-thickness", "from-font", 142),
        ("underline-offset-auto", "text-underline-offset", "auto", 143),
        ("list-none", "list-style-type", "none", 137),
        ("list-image-none", "list-style-image", "none", 137),
        ("list-disc", "list-style-type", "disc", 137),
        ("list-decimal", "list-style-type", "decimal", 137),
        ("list-inside", "list-style-position", "inside", 138),
        ("list-outside", "list-style-position", "outside", 138),
        ("align-baseline", "vertical-align", "baseline", 139),
        ("align-top", "vertical-align", "top", 139),
        ("align-middle", "vertical-align", "middle", 139),
        ("align-bottom", "vertical-align", "bottom", 139),
        ("align-text-top", "vertical-align", "text-top", 139),
        ("align-text-bottom", "vertical-align", "text-bottom", 139),
        ("whitespace-break-spaces", "white-space", "break-spaces", 135),
        ("break-keep", "word-break", "keep-all", 136),
    ] {
        registry.register(name, UtilityDefinition::static_declaration(property, value, order));
    }

    registry.register(
        "sr-only",
        UtilityDefinition::composite(
            vec![
                ("position".to_owned(), "absolute".to_owned()),
                ("width".to_owned(), "1px".to_owned()),
                ("height".to_owned(), "1px".to_owned()),
                ("padding".to_owned(), "0".to_owned()),
                ("margin".to_owned(), "-1px".to_owned()),
                ("overflow".to_owned(), "hidden".to_owned()),
                ("clip-path".to_owned(), "inset(50%)".to_owned()),
                ("white-space".to_owned(), "nowrap".to_owned()),
                ("border-width".to_owned(), "0".to_owned()),
            ],
            11,
        ),
    );
    registry.register(
        "not-sr-only",
        UtilityDefinition::composite(
            vec![
                ("position".to_owned(), "static".to_owned()),
                ("width".to_owned(), "auto".to_owned()),
                ("height".to_owned(), "auto".to_owned()),
                ("padding".to_owned(), "0".to_owned()),
                ("margin".to_owned(), "0".to_owned()),
                ("overflow".to_owned(), "visible".to_owned()),
                ("clip-path".to_owned(), "none".to_owned()),
                ("white-space".to_owned(), "normal".to_owned()),
            ],
            12,
        ),
    );

    registry.register(
        "truncate",
        UtilityDefinition::composite(
            vec![
                ("overflow".to_owned(), "hidden".to_owned()),
                ("text-overflow".to_owned(), "ellipsis".to_owned()),
                ("white-space".to_owned(), "nowrap".to_owned()),
            ],
            134,
        ),
    );
    for (name, value) in [("box-decoration-clone", "clone"), ("box-decoration-slice", "slice")] {
        registry.register(
            name,
            UtilityDefinition::composite(
                vec![
                    ("-webkit-box-decoration-break".to_owned(), value.to_owned()),
                    ("box-decoration-break".to_owned(), value.to_owned()),
                ],
                136,
            ),
        );
    }
    registry.register("object", UtilityDefinition::object_position(20));
    for (name, variable) in [
        ("space-x-reverse", "--tw-space-x-reverse"),
        ("space-y-reverse", "--tw-space-y-reverse"),
        ("divide-x-reverse", "--tw-divide-x-reverse"),
        ("divide-y-reverse", "--tw-divide-y-reverse"),
    ] {
        registry.register(name, UtilityDefinition::reverse(variable, 24));
    }
    registry.register("line-clamp", UtilityDefinition::line_clamp(137));

    for (name, direction) in [
        ("bg-gradient-to-t", "to top"),
        ("bg-gradient-to-tr", "to top right"),
        ("bg-gradient-to-r", "to right"),
        ("bg-gradient-to-br", "to bottom right"),
        ("bg-gradient-to-b", "to bottom"),
        ("bg-gradient-to-bl", "to bottom left"),
        ("bg-gradient-to-l", "to left"),
        ("bg-gradient-to-tl", "to top left"),
    ] {
        registry.register(
            name,
            UtilityDefinition::composite(
                gradient_context_declarations(format!(
                    "linear-gradient({direction}, var(--tw-gradient-stops))"
                )),
                156,
            ),
        );
        registry.register(
            name.replacen("bg-gradient", "bg-linear", 1),
            UtilityDefinition::composite(
                gradient_context_declarations(format!(
                    "linear-gradient({direction}, var(--tw-gradient-stops))"
                )),
                156,
            ),
        );
    }
    const NUMERIC_VARIANT_COMPOSITION: &str = "var(--tw-ordinal,) var(--tw-slashed-zero,) var(--tw-numeric-figure,) var(--tw-numeric-spacing,) var(--tw-numeric-fraction,)";
    for (name, variable, keyword) in [
        ("ordinal", "--tw-ordinal", "ordinal"),
        ("slashed-zero", "--tw-slashed-zero", "slashed-zero"),
        ("lining-nums", "--tw-numeric-figure", "lining-nums"),
        ("oldstyle-nums", "--tw-numeric-figure", "oldstyle-nums"),
        ("proportional-nums", "--tw-numeric-spacing", "proportional-nums"),
        ("tabular-nums", "--tw-numeric-spacing", "tabular-nums"),
        ("diagonal-fractions", "--tw-numeric-fraction", "diagonal-fractions"),
        ("stacked-fractions", "--tw-numeric-fraction", "stacked-fractions"),
    ] {
        registry.register(
            name,
            UtilityDefinition::composite(
                vec![
                    (variable.to_owned(), keyword.to_owned()),
                    ("font-variant-numeric".to_owned(), NUMERIC_VARIANT_COMPOSITION.to_owned()),
                ],
                125,
            ),
        );
    }
    registry.register(
        "normal-nums",
        UtilityDefinition::composite(
            vec![
                ("--tw-ordinal".to_owned(), "initial".to_owned()),
                ("--tw-slashed-zero".to_owned(), "initial".to_owned()),
                ("--tw-numeric-figure".to_owned(), "initial".to_owned()),
                ("--tw-numeric-spacing".to_owned(), "initial".to_owned()),
                ("--tw-numeric-fraction".to_owned(), "initial".to_owned()),
                ("font-variant-numeric".to_owned(), "normal".to_owned()),
            ],
            124,
        ),
    );
}

/// High-level semantic category used by tooling and generated documentation.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize)]
pub enum UtilityCategory {
    /// Layout, display, position, overflow, and containment.
    Layout,
    /// Flexbox and grid behavior.
    FlexGrid,
    /// Margins, padding, gaps, and dimensions.
    SpacingSizing,
    /// Fonts, text, lists, and content.
    Typography,
    /// Backgrounds, gradients, borders, and outlines.
    BackgroundBorder,
    /// Shadows, opacity, filters, masks, and compositing.
    Effects,
    /// Transforms, transitions, and animations.
    TransformsTransitions,
    /// Pointer, scrolling, selection, and accessibility behavior.
    Interactivity,
    /// Table and SVG presentation.
    TablesSvg,
    /// New or browser-sensitive CSS features.
    ModernCss,
    /// User-provided extension.
    Custom,
}

/// Stability annotation exposed in capability manifests.
#[derive(Clone, Copy, Debug, Default, Eq, Ord, PartialEq, PartialOrd, Serialize)]
pub enum Stability {
    /// Supported native behavior.
    #[default]
    Stable,
    /// Implemented but browser or language behavior may evolve.
    Experimental,
    /// Retained for migration and not recommended for new code.
    Deprecated,
    /// Only enabled by an explicit compatibility profile.
    CompatibilityOnly,
}

/// Policy for a utility's negative marker.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize)]
pub enum NegativePolicy {
    /// A negative marker is rejected.
    Unsupported,
    /// A negative marker is lowered by negating the resolved value.
    Allowed,
}

/// Policy for bracketed arbitrary values.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize)]
pub enum ArbitraryPolicy {
    /// Bracketed values are rejected.
    Unsupported,
    /// Bracketed values are accepted after CSS safety validation.
    Allowed,
    /// Bracketed values are accepted and may carry a type hint.
    Typed,
}

/// Semantic kind of the value accepted after a utility modifier slash.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize)]
pub enum ModifierKind {
    /// The utility does not accept a modifier.
    Unsupported,
    /// The modifier is a numeric value.
    Numeric,
    /// The modifier is a percentage value.
    Percentage,
    /// The modifier resolves through a theme namespace.
    ThemeBacked,
    /// The modifier is arbitrary validated CSS.
    Arbitrary,
    /// The modifier has utility-specific semantics.
    UtilitySpecific,
}

/// Theme/value namespace consulted by a functional utility.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize)]
pub enum ValueNamespace {
    /// No theme lookup; values are validated CSS or keywords.
    Raw,
    /// Spacing tokens and numeric spacing scale values.
    Spacing,
    /// Color tokens.
    Color,
    /// Width tokens and spacing scale values.
    Width,
    /// Height tokens and spacing scale values.
    Height,
    /// Border-radius tokens.
    Radius,
    /// Font-family tokens.
    FontFamily,
    /// Font-size tokens.
    FontSize,
    /// Line-height tokens.
    LineHeight,
    /// Letter-spacing tokens.
    LetterSpacing,
    /// Box-shadow tokens.
    Shadow,
    /// Inset box-shadow tokens.
    InsetShadow,
    /// Text-shadow tokens.
    TextShadow,
    /// Transition duration tokens.
    Duration,
    /// Easing tokens.
    Ease,
    /// Z-index tokens.
    ZIndex,
    /// Numeric values.
    Number,
    /// CSS length values.
    Length,
    /// Numeric lengths rendered in pixels.
    PixelLength,
    /// Percentage values.
    Percentage,
    /// Integer values.
    Integer,
    /// A finite set of CSS keyword/value pairs.
    Keyword,
}

impl ValueNamespace {
    /// Returns the stable manifest name for this namespace.
    #[must_use]
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Raw => "raw",
            Self::Spacing => "spacing",
            Self::Color => "color",
            Self::Width => "width",
            Self::Height => "height",
            Self::Radius => "radius",
            Self::FontFamily => "font-family",
            Self::FontSize => "font-size",
            Self::LineHeight => "line-height",
            Self::LetterSpacing => "letter-spacing",
            Self::Shadow => "shadow",
            Self::InsetShadow => "inset-shadow",
            Self::TextShadow => "text-shadow",
            Self::Duration => "duration",
            Self::Ease => "ease",
            Self::ZIndex => "z-index",
            Self::Number => "number",
            Self::Length => "length",
            Self::PixelLength => "pixel-length",
            Self::Percentage => "percentage",
            Self::Integer => "integer",
            Self::Keyword => "keyword",
        }
    }
}

/// Schema for a utility's primary value.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct ValueSchema {
    /// Value namespace or primitive type.
    pub namespace: ValueNamespace,
    /// Whether the value is required.
    pub required: bool,
    /// Whether arbitrary bracketed values are accepted.
    pub arbitrary: ArbitraryPolicy,
    /// Finite named values accepted directly by the utility, when applicable.
    pub allowed_values: Vec<String>,
    /// Short human-readable description.
    pub description: String,
}

impl ValueSchema {
    /// Creates a value schema.
    #[must_use]
    pub fn new(namespace: ValueNamespace, required: bool, arbitrary: ArbitraryPolicy) -> Self {
        Self {
            namespace,
            required,
            arbitrary,
            allowed_values: Vec::new(),
            description: String::new(),
        }
    }

    /// Adds the finite named values accepted by the schema.
    #[must_use]
    pub fn with_allowed_values<I, S>(mut self, values: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.allowed_values = values.into_iter().map(Into::into).collect();
        self
    }

    /// Adds a description to the schema.
    #[must_use]
    pub fn with_description(mut self, description: impl Into<String>) -> Self {
        self.description = description.into();
        self
    }
}

/// Schema for a utility modifier after `/`.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct ModifierSchema {
    /// Whether the modifier may be omitted.
    pub supported: bool,
    /// Whether the modifier must be present for this utility family.
    pub required: bool,
    /// Accepted modifier value kind.
    pub namespace: ValueNamespace,
    /// Semantic kind of the modifier value.
    pub kind: ModifierKind,
    /// Whether arbitrary bracketed modifier values are accepted.
    pub arbitrary: ArbitraryPolicy,
    /// Short human-readable description.
    pub description: String,
}

impl ModifierSchema {
    /// Returns a schema for a utility with no modifier.
    #[must_use]
    pub fn unsupported() -> Self {
        Self {
            supported: false,
            required: false,
            namespace: ValueNamespace::Raw,
            kind: ModifierKind::Unsupported,
            arbitrary: ArbitraryPolicy::Unsupported,
            description: "Modifiers are not accepted by this utility family".to_owned(),
        }
    }

    /// Returns a schema for a supported modifier.
    #[must_use]
    pub fn optional(namespace: ValueNamespace, description: impl Into<String>) -> Self {
        let kind = modifier_kind_for_namespace(&namespace);
        Self {
            supported: true,
            required: false,
            namespace,
            kind,
            arbitrary: ArbitraryPolicy::Allowed,
            description: description.into(),
        }
    }

    /// Returns a schema for a required modifier with an explicit arbitrary-value policy.
    #[must_use]
    pub fn required(
        namespace: ValueNamespace,
        arbitrary: ArbitraryPolicy,
        description: impl Into<String>,
    ) -> Self {
        let kind = modifier_kind_for_namespace(&namespace);
        Self {
            supported: true,
            required: true,
            namespace,
            kind,
            arbitrary,
            description: description.into(),
        }
    }

    /// Returns a schema for a modifier with utility-specific semantics.
    #[must_use]
    pub fn utility_specific(description: impl Into<String>) -> Self {
        Self {
            supported: true,
            required: false,
            namespace: ValueNamespace::Raw,
            kind: ModifierKind::UtilitySpecific,
            arbitrary: ArbitraryPolicy::Allowed,
            description: description.into(),
        }
    }
}

fn modifier_kind_for_namespace(namespace: &ValueNamespace) -> ModifierKind {
    match namespace {
        ValueNamespace::Number
        | ValueNamespace::Integer
        | ValueNamespace::Length
        | ValueNamespace::PixelLength => ModifierKind::Numeric,
        ValueNamespace::Percentage => ModifierKind::Percentage,
        ValueNamespace::Raw | ValueNamespace::Keyword => ModifierKind::Arbitrary,
        ValueNamespace::Spacing
        | ValueNamespace::Color
        | ValueNamespace::Width
        | ValueNamespace::Height
        | ValueNamespace::Radius
        | ValueNamespace::FontFamily
        | ValueNamespace::FontSize
        | ValueNamespace::LineHeight
        | ValueNamespace::LetterSpacing
        | ValueNamespace::Shadow
        | ValueNamespace::InsetShadow
        | ValueNamespace::TextShadow
        | ValueNamespace::Duration
        | ValueNamespace::Ease
        | ValueNamespace::ZIndex => ModifierKind::ThemeBacked,
    }
}

/// A CSS property named in utility metadata.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize)]
pub struct CssProperty(String);

impl CssProperty {
    /// Creates a CSS property metadata value.
    #[must_use]
    pub fn new(property: impl Into<String>) -> Self {
        Self(property.into())
    }

    /// Returns the property name.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A deterministic utility documentation example.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct UtilityExample {
    /// Candidate text.
    pub candidate: String,
    /// Human-readable meaning.
    pub description: String,
}

/// Machine-readable metadata for one registered utility family.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct UtilityDescriptor {
    /// Stable semantic utility identifier.
    pub id: UtilityId,
    /// Canonical and alias names accepted by the registry.
    pub names: Vec<String>,
    /// Semantic category.
    pub category: UtilityCategory,
    /// Human-readable description.
    pub description: String,
    /// Primary value schema.
    pub value_schema: ValueSchema,
    /// Modifier schema.
    pub modifier_schema: ModifierSchema,
    /// Negative marker policy.
    pub negative_policy: NegativePolicy,
    /// Arbitrary value policy.
    pub arbitrary_policy: ArbitraryPolicy,
    /// Theme namespaces used by the utility.
    pub theme_namespaces: Vec<String>,
    /// CSS properties this family may emit.
    pub emitted_properties: Vec<CssProperty>,
    /// Custom-property dependencies emitted or consumed by this family.
    pub dependencies: Vec<String>,
    /// Stable ordering group.
    pub ordering_group: u32,
    /// Deterministic examples.
    pub examples: Vec<UtilityExample>,
    /// Documentation key.
    pub docs_key: String,
    /// Stability status.
    pub stability: Stability,
}

/// The edge or axis affected by a spacing utility.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum SpacingEdge {
    /// All sides or the unqualified property.
    All,
    /// Horizontal sides.
    X,
    /// Vertical sides.
    Y,
    /// The top side.
    Top,
    /// The right side.
    Right,
    /// The bottom side.
    Bottom,
    /// The left side.
    Left,
    /// The logical inline-start side.
    Start,
    /// The logical inline-end side.
    End,
}

/// A dimension affected by a sizing utility.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Dimension {
    /// The `width` property.
    Width,
    /// The `height` property.
    Height,
    /// The `min-width` property.
    MinWidth,
    /// The `max-width` property.
    MaxWidth,
    /// The `min-height` property.
    MinHeight,
    /// The `max-height` property.
    MaxHeight,
}

impl Dimension {
    fn property(self) -> &'static str {
        match self {
            Self::Width => "width",
            Self::Height => "height",
            Self::MinWidth => "min-width",
            Self::MaxWidth => "max-width",
            Self::MinHeight => "min-height",
            Self::MaxHeight => "max-height",
        }
    }
}

/// The color property affected by a color utility.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum ColorKind {
    /// The `background-color` property.
    Background,
    /// The `color` property.
    Text,
    /// The `border-color` property.
    Border,
}

impl ColorKind {
    fn property(self) -> &'static str {
        match self {
            Self::Background => "background-color",
            Self::Text => "color",
            Self::Border => "border-color",
        }
    }
}

/// A composable CSS filter function.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum FilterKind {
    /// The `blur()` filter function.
    Blur,
    /// The `brightness()` filter function.
    Brightness,
    /// The `contrast()` filter function.
    Contrast,
    /// The `grayscale()` filter function.
    Grayscale,
    /// The `hue-rotate()` filter function.
    HueRotate,
    /// The `invert()` filter function.
    Invert,
    /// The `opacity()` filter function.
    Opacity,
    /// The `saturate()` filter function.
    Saturate,
    /// The `sepia()` filter function.
    Sepia,
}

impl FilterKind {
    fn function_name(self) -> &'static str {
        match self {
            Self::Blur => "blur",
            Self::Brightness => "brightness",
            Self::Contrast => "contrast",
            Self::Grayscale => "grayscale",
            Self::HueRotate => "hue-rotate",
            Self::Invert => "invert",
            Self::Opacity => "opacity",
            Self::Saturate => "saturate",
            Self::Sepia => "sepia",
        }
    }

    fn variable_name(self, backdrop: bool) -> String {
        let prefix = if backdrop { "--tw-backdrop-" } else { "--tw-" };
        format!("{prefix}{}", self.function_name())
    }

    fn value_is_optional(self) -> bool {
        matches!(self, Self::Blur | Self::Grayscale | Self::Invert | Self::Sepia)
    }
}

/// A composable CSS transform operation.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum TransformOperation {
    /// Uniform horizontal and vertical translation.
    Translate,
    /// Horizontal translation.
    TranslateX,
    /// Vertical translation.
    TranslateY,
    /// Z-axis translation.
    TranslateZ,
    /// Z-axis rotation.
    Rotate,
    /// X-axis rotation.
    RotateX,
    /// Y-axis rotation.
    RotateY,
    /// Z-axis rotation.
    RotateZ,
    /// Uniform horizontal and vertical scaling.
    Scale,
    /// Horizontal scaling.
    ScaleX,
    /// Vertical scaling.
    ScaleY,
    /// Z-axis scaling.
    ScaleZ,
    /// Uniform horizontal and vertical skewing.
    Skew,
    /// Horizontal skewing.
    SkewX,
    /// Vertical skewing.
    SkewY,
}

impl TransformOperation {
    fn variables(self) -> &'static [&'static str] {
        match self {
            Self::Translate => &["--tw-translate-x", "--tw-translate-y"],
            Self::TranslateX => &["--tw-translate-x"],
            Self::TranslateY => &["--tw-translate-y"],
            Self::TranslateZ => &["--tw-translate-z"],
            Self::Rotate | Self::RotateZ => &["--tw-rotate-z"],
            Self::RotateX => &["--tw-rotate-x"],
            Self::RotateY => &["--tw-rotate-y"],
            Self::Scale => &["--tw-scale-x", "--tw-scale-y"],
            Self::ScaleX => &["--tw-scale-x"],
            Self::ScaleY => &["--tw-scale-y"],
            Self::ScaleZ => &["--tw-scale-z"],
            Self::Skew => &["--tw-skew-x", "--tw-skew-y"],
            Self::SkewX => &["--tw-skew-x"],
            Self::SkewY => &["--tw-skew-y"],
        }
    }

    fn is_angle(self) -> bool {
        matches!(
            self,
            Self::Rotate
                | Self::RotateX
                | Self::RotateY
                | Self::RotateZ
                | Self::Skew
                | Self::SkewX
                | Self::SkewY
        )
    }

    fn is_scale(self) -> bool {
        matches!(self, Self::Scale | Self::ScaleX | Self::ScaleY | Self::ScaleZ)
    }
}

/// A mask gradient family targeted by a composable mask utility.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum MaskGradient {
    /// Linear mask gradient.
    Linear,
    /// Radial mask gradient.
    Radial,
    /// Conic mask gradient.
    Conic,
}

impl MaskGradient {
    fn name(self) -> &'static str {
        match self {
            Self::Linear => "linear",
            Self::Radial => "radial",
            Self::Conic => "conic",
        }
    }
}

/// A mask gradient color stop.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum MaskStop {
    /// Starting stop.
    From,
    /// Ending stop.
    To,
}

impl MaskStop {
    fn name(self) -> &'static str {
        match self {
            Self::From => "from",
            Self::To => "to",
        }
    }
}

/// A composable CSS mask operation.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum MaskKind {
    /// Linear gradient angle or direction position.
    LinearPosition,
    /// Radial gradient size or complete shorthand input.
    RadialSize,
    /// Radial gradient center position.
    RadialPosition,
    /// Conic gradient angle.
    ConicPosition,
    /// A color or positional gradient stop.
    GradientStop {
        /// Target gradient family.
        gradient: MaskGradient,
        /// Stop updated by the utility.
        stop: MaskStop,
    },
    /// A color or positional edge-mask stop.
    EdgeStop {
        /// Edges updated by the utility.
        edges: &'static [&'static str],
        /// Stop updated by the utility.
        stop: MaskStop,
    },
}

/// A semantic utility definition registered under a family name.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum UtilityDefinition {
    /// A fixed property/value pair such as `flex` or `hidden`.
    Static {
        /// CSS property name.
        property: String,
        /// CSS property value.
        value: String,
        /// Stable utility ordering rank.
        order: u16,
    },
    /// The dual-purpose `flex` display and flex shorthand utility.
    Flex {
        /// Stable utility ordering rank.
        order: u16,
    },
    /// A fixed multi-declaration utility such as a gradient or transform preset.
    Composite {
        /// CSS declarations emitted in their authored order.
        declarations: Vec<(String, String)>,
        /// Stable utility ordering rank.
        order: u16,
    },
    /// A parameterized line-clamping utility.
    LineClamp {
        /// Stable utility ordering rank.
        order: u16,
    },
    /// A parameterized composable filter function.
    Filter {
        /// Filter function emitted by the utility.
        kind: FilterKind,
        /// Whether this utility writes `backdrop-filter` instead of `filter`.
        backdrop: bool,
        /// Stable utility ordering rank.
        order: u16,
    },
    /// A parameterized composable drop-shadow utility.
    DropShadow {
        /// Stable utility ordering rank.
        order: u16,
    },
    /// A parameterized composable transform operation.
    Transform {
        /// Transform operation emitted by the utility.
        operation: TransformOperation,
        /// Stable utility ordering rank.
        order: u16,
    },
    /// A composable ring width or color utility.
    Ring {
        /// Whether this utility writes ring-offset variables.
        offset: bool,
        /// Whether this utility writes inset-ring variables.
        inset: bool,
        /// Stable utility ordering rank.
        order: u16,
    },
    /// A padding or margin utility.
    Spacing {
        /// Whether the utility writes padding or margin.
        margin: bool,
        /// Sides affected by the utility.
        edge: SpacingEdge,
        /// Stable utility ordering rank.
        order: u16,
    },
    /// A sibling reverse-order custom property utility.
    Reverse {
        /// Custom property set to enable reversal.
        variable: String,
        /// Stable utility ordering rank.
        order: u16,
    },
    /// A gap utility.
    Gap {
        /// Sides/axes affected by the gap utility.
        edge: SpacingEdge,
        /// Stable utility ordering rank.
        order: u16,
    },
    /// A width or height utility.
    Size {
        /// Dimension affected by the utility.
        dimension: Dimension,
        /// Stable utility ordering rank.
        order: u16,
    },
    /// A color utility.
    Color {
        /// Color property affected by the utility.
        kind: ColorKind,
        /// Stable utility ordering rank.
        order: u16,
    },
    /// A border-radius utility.
    Radius {
        /// Stable utility ordering rank.
        order: u16,
    },
    /// An `align-items` utility.
    AlignItems {
        /// Stable utility ordering rank.
        order: u16,
    },
    /// A `justify-content` utility.
    JustifyContent {
        /// Stable utility ordering rank.
        order: u16,
    },
    /// A `grid-template-columns` utility.
    GridColumns {
        /// Stable utility ordering rank.
        order: u16,
    },
    /// A directional border-width utility.
    BorderWidth {
        /// Sides affected by the border width.
        edge: SpacingEdge,
        /// Stable utility ordering rank.
        order: u16,
    },
    /// A directional border-radius utility.
    RadiusEdge {
        /// Sides affected by the radius.
        edge: SpacingEdge,
        /// Stable utility ordering rank.
        order: u16,
    },
    /// A sibling spacing utility.
    Space {
        /// Axis affected by sibling spacing.
        edge: SpacingEdge,
        /// Stable utility ordering rank.
        order: u16,
    },
    /// A sibling divider utility.
    Divide {
        /// Axis affected by the divider.
        edge: SpacingEdge,
        /// Stable utility ordering rank.
        order: u16,
    },
    /// A sibling divider color or style utility.
    DivideStyleColor {
        /// Stable utility ordering rank.
        order: u16,
    },
    /// A utility that sets both width and height.
    SizeBoth {
        /// Stable utility ordering rank.
        order: u16,
    },
    /// A grid span utility.
    GridSpan {
        /// Whether this is a row span rather than a column span.
        row: bool,
        /// Stable utility ordering rank.
        order: u16,
    },
    /// A grid line start/end utility.
    GridLine {
        /// Whether this is a row line rather than a column line.
        row: bool,
        /// Whether this is a start rather than an end line.
        start: bool,
        /// Stable utility ordering rank.
        order: u16,
    },
    /// A composable mask gradient or edge utility.
    Mask {
        /// Mask operation emitted by the utility.
        kind: MaskKind,
        /// Stable utility ordering rank.
        order: u16,
    },
    /// A parameterized object-position utility.
    ObjectPosition {
        /// Stable utility ordering rank.
        order: u16,
    },
    /// A declarative one-property value utility.
    Functional {
        /// CSS property emitted by the family.
        property: String,
        /// Namespace used to resolve the primary value.
        namespace: ValueNamespace,
        /// Whether a value must be present.
        required: bool,
        /// Whether negative values are accepted.
        negative: bool,
        /// Stable utility ordering rank.
        order: u16,
    },
    /// A declarative multi-declaration value utility using `{{value}}` substitution.
    Match {
        /// CSS declaration templates emitted by the family.
        declarations: Vec<(String, String)>,
        /// Namespace used to resolve the primary value.
        namespace: ValueNamespace,
        /// Whether a value must be present.
        required: bool,
        /// Whether negative values are accepted.
        negative: bool,
        /// Stable utility ordering rank.
        order: u16,
    },
}

impl UtilityDefinition {
    /// Creates a fixed property/value utility definition.
    #[must_use]
    pub fn static_declaration(
        property: impl Into<String>,
        value: impl Into<String>,
        order: u16,
    ) -> Self {
        Self::Static { property: property.into(), value: value.into(), order }
    }

    /// Creates the dual-purpose `flex` utility definition.
    #[must_use]
    pub const fn flex(order: u16) -> Self {
        Self::Flex { order }
    }

    /// Creates a fixed utility that emits multiple declarations.
    #[must_use]
    pub fn composite(declarations: Vec<(String, String)>, order: u16) -> Self {
        Self::Composite { declarations, order }
    }

    /// Creates a parameterized line-clamping utility.
    #[must_use]
    pub const fn line_clamp(order: u16) -> Self {
        Self::LineClamp { order }
    }

    /// Creates a composable filter utility.
    #[must_use]
    pub const fn filter(kind: FilterKind, backdrop: bool, order: u16) -> Self {
        Self::Filter { kind, backdrop, order }
    }

    /// Creates a composable drop-shadow utility.
    #[must_use]
    pub const fn drop_shadow(order: u16) -> Self {
        Self::DropShadow { order }
    }

    /// Creates a composable transform utility.
    #[must_use]
    pub const fn transform(operation: TransformOperation, order: u16) -> Self {
        Self::Transform { operation, order }
    }

    /// Creates a composable ring utility.
    #[must_use]
    pub const fn ring(offset: bool, order: u16) -> Self {
        Self::Ring { offset, inset: false, order }
    }

    /// Creates a composable inset-ring width or color utility.
    #[must_use]
    pub const fn inset_ring(order: u16) -> Self {
        Self::Ring { offset: false, inset: true, order }
    }

    /// Creates a composable mask utility.
    #[must_use]
    pub const fn mask(kind: MaskKind, order: u16) -> Self {
        Self::Mask { kind, order }
    }

    /// Creates a sibling reverse-order custom property utility.
    #[must_use]
    pub fn reverse(variable: impl Into<String>, order: u16) -> Self {
        Self::Reverse { variable: variable.into(), order }
    }

    /// Creates a parameterized object-position utility.
    #[must_use]
    pub const fn object_position(order: u16) -> Self {
        Self::ObjectPosition { order }
    }

    /// Creates a functional one-property utility backed by a value namespace.
    #[must_use]
    pub fn functional(
        property: impl Into<String>,
        namespace: ValueNamespace,
        required: bool,
        negative: bool,
        order: u16,
    ) -> Self {
        Self::Functional { property: property.into(), namespace, required, negative, order }
    }

    /// Creates a declarative multi-declaration utility backed by a typed value namespace.
    ///
    /// Each declaration template uses `{{value}}` as the substitution marker for the resolved
    /// candidate value.
    #[must_use]
    pub fn match_utility(
        declarations: Vec<(String, String)>,
        namespace: ValueNamespace,
        required: bool,
        negative: bool,
        order: u16,
    ) -> Self {
        Self::Match { declarations, namespace, required, negative, order }
    }

    /// Returns a canonical semantic fingerprint for this definition.
    ///
    /// The representation is deliberately version-independent of Rust's formatting traits. Field
    /// tags, lengths, enum names, and values are encoded in the order defined by this method.
    #[must_use]
    pub fn fingerprint(&self) -> u64 {
        let mut hash = 0xcbf29ce484222325_u64;
        match self {
            Self::Static { property, value, order } => {
                hash = hash_tag(hash, 0);
                hash = hash_text(hash, property);
                hash = hash_text(hash, value);
                hash_u16(hash, *order)
            }
            Self::Flex { order } => hash_u16(hash_tag(hash, 27), *order),
            Self::Composite { declarations, order } => {
                hash = hash_tag(hash, 1);
                hash = hash_usize(hash, declarations.len());
                for (property, value) in declarations {
                    hash = hash_text(hash, property);
                    hash = hash_text(hash, value);
                }
                hash_u16(hash, *order)
            }
            Self::LineClamp { order } => hash_u16(hash_tag(hash, 18), *order),
            Self::Filter { kind, backdrop, order } => {
                hash = hash_tag(hash, 19);
                hash = hash_tag(hash, filter_kind_tag(*kind));
                hash = hash_bool(hash, *backdrop);
                hash_u16(hash, *order)
            }
            Self::DropShadow { order } => hash_u16(hash_tag(hash, 20), *order),
            Self::Transform { operation, order } => {
                hash = hash_tag(hash, 21);
                hash = hash_tag(hash, transform_operation_tag(*operation));
                hash_u16(hash, *order)
            }
            Self::Ring { offset, inset, order } => {
                hash = hash_tag(hash, 22);
                hash = hash_bool(hash, *offset);
                hash = hash_bool(hash, *inset);
                hash_u16(hash, *order)
            }
            Self::Spacing { margin, edge, order } => {
                hash = hash_tag(hash, 2);
                hash = hash_bool(hash, *margin);
                hash = hash_tag(hash, spacing_edge_tag(*edge));
                hash_u16(hash, *order)
            }
            Self::Reverse { variable, order } => {
                hash = hash_tag(hash, 25);
                hash = hash_text(hash, variable);
                hash_u16(hash, *order)
            }
            Self::Gap { edge, order } => {
                hash = hash_tag(hash, 3);
                hash = hash_tag(hash, spacing_edge_tag(*edge));
                hash_u16(hash, *order)
            }
            Self::Size { dimension, order } => {
                hash = hash_tag(hash, 4);
                hash = hash_tag(hash, dimension_tag(*dimension));
                hash_u16(hash, *order)
            }
            Self::Color { kind, order } => {
                hash = hash_tag(hash, 5);
                hash = hash_tag(hash, color_kind_tag(*kind));
                hash_u16(hash, *order)
            }
            Self::Radius { order } => hash_u16(hash_tag(hash, 6), *order),
            Self::AlignItems { order } => hash_u16(hash_tag(hash, 7), *order),
            Self::JustifyContent { order } => hash_u16(hash_tag(hash, 8), *order),
            Self::GridColumns { order } => hash_u16(hash_tag(hash, 9), *order),
            Self::BorderWidth { edge, order } => {
                hash = hash_tag(hash, 10);
                hash = hash_tag(hash, spacing_edge_tag(*edge));
                hash_u16(hash, *order)
            }
            Self::RadiusEdge { edge, order } => {
                hash = hash_tag(hash, 11);
                hash = hash_tag(hash, spacing_edge_tag(*edge));
                hash_u16(hash, *order)
            }
            Self::Space { edge, order } => {
                hash = hash_tag(hash, 12);
                hash = hash_tag(hash, spacing_edge_tag(*edge));
                hash_u16(hash, *order)
            }
            Self::Divide { edge, order } => {
                hash = hash_tag(hash, 13);
                hash = hash_tag(hash, spacing_edge_tag(*edge));
                hash_u16(hash, *order)
            }
            Self::DivideStyleColor { order } => hash_u16(hash_tag(hash, 24), *order),
            Self::SizeBoth { order } => hash_u16(hash_tag(hash, 14), *order),
            Self::GridSpan { row, order } => {
                hash = hash_tag(hash, 15);
                hash = hash_bool(hash, *row);
                hash_u16(hash, *order)
            }
            Self::GridLine { row, start, order } => {
                hash = hash_tag(hash, 16);
                hash = hash_bool(hash, *row);
                hash = hash_bool(hash, *start);
                hash_u16(hash, *order)
            }
            Self::Mask { kind, order } => {
                hash = hash_tag(hash, 23);
                match kind {
                    MaskKind::GradientStop { gradient, stop } => {
                        hash = hash_tag(hash, 0);
                        hash = hash_tag(hash, mask_gradient_tag(*gradient));
                        hash = hash_bool(hash, *stop == MaskStop::To);
                    }
                    MaskKind::EdgeStop { edges, stop } => {
                        hash = hash_tag(hash, 1);
                        hash = hash_usize(hash, edges.len());
                        for edge in *edges {
                            hash = hash_text(hash, edge);
                        }
                        hash = hash_bool(hash, *stop == MaskStop::To);
                    }
                    MaskKind::LinearPosition => hash = hash_tag(hash, 2),
                    MaskKind::RadialSize => hash = hash_tag(hash, 3),
                    MaskKind::RadialPosition => hash = hash_tag(hash, 4),
                    MaskKind::ConicPosition => hash = hash_tag(hash, 5),
                }
                hash_u16(hash, *order)
            }
            Self::ObjectPosition { order } => hash_u16(hash_tag(hash, 24), *order),
            Self::Functional { property, namespace, required, negative, order } => {
                hash = hash_tag(hash, 17);
                hash = hash_text(hash, property);
                hash = hash_text(hash, namespace.as_str());
                hash = hash_bool(hash, *required);
                hash = hash_bool(hash, *negative);
                hash_u16(hash, *order)
            }
            Self::Match { declarations, namespace, required, negative, order } => {
                hash = hash_tag(hash, 26);
                hash = hash_usize(hash, declarations.len());
                for (property, value) in declarations {
                    hash = hash_text(hash, property);
                    hash = hash_text(hash, value);
                }
                hash = hash_text(hash, namespace.as_str());
                hash = hash_bool(hash, *required);
                hash = hash_bool(hash, *negative);
                hash_u16(hash, *order)
            }
        }
    }

    fn order(&self) -> u16 {
        match self {
            Self::Static { order, .. }
            | Self::Flex { order }
            | Self::Composite { order, .. }
            | Self::LineClamp { order }
            | Self::Filter { order, .. }
            | Self::DropShadow { order }
            | Self::Transform { order, .. }
            | Self::Ring { order, .. }
            | Self::Spacing { order, .. }
            | Self::Reverse { order, .. }
            | Self::Gap { order, .. }
            | Self::Size { order, .. }
            | Self::Color { order, .. }
            | Self::Radius { order }
            | Self::AlignItems { order }
            | Self::JustifyContent { order }
            | Self::GridColumns { order }
            | Self::BorderWidth { order, .. }
            | Self::RadiusEdge { order, .. }
            | Self::Space { order, .. }
            | Self::Divide { order, .. }
            | Self::DivideStyleColor { order }
            | Self::SizeBoth { order }
            | Self::GridSpan { order, .. }
            | Self::GridLine { order, .. }
            | Self::Mask { order, .. }
            | Self::ObjectPosition { order }
            | Self::Functional { order, .. }
            | Self::Match { order, .. } => *order,
        }
    }
}

fn hash_tag(hash: u64, tag: u8) -> u64 {
    fnv1a(hash, &[tag])
}

fn hash_bool(hash: u64, value: bool) -> u64 {
    hash_tag(hash, u8::from(value))
}

fn hash_u16(hash: u64, value: u16) -> u64 {
    fnv1a(hash, &value.to_le_bytes())
}

fn hash_usize(hash: u64, value: usize) -> u64 {
    hash_usize_bytes(hash, value)
}

fn hash_text(hash: u64, value: &str) -> u64 {
    let hash = hash_usize_bytes(hash, value.len());
    fnv1a(hash, value.as_bytes())
}

fn hash_usize_bytes(hash: u64, value: usize) -> u64 {
    fnv1a(hash, &u64::try_from(value).unwrap_or(u64::MAX).to_le_bytes())
}

fn mask_gradient_tag(gradient: MaskGradient) -> u8 {
    match gradient {
        MaskGradient::Linear => 0,
        MaskGradient::Radial => 1,
        MaskGradient::Conic => 2,
    }
}

fn spacing_edge_tag(edge: SpacingEdge) -> u8 {
    match edge {
        SpacingEdge::All => 0,
        SpacingEdge::X => 1,
        SpacingEdge::Y => 2,
        SpacingEdge::Top => 3,
        SpacingEdge::Right => 4,
        SpacingEdge::Bottom => 5,
        SpacingEdge::Left => 6,
        SpacingEdge::Start => 7,
        SpacingEdge::End => 8,
    }
}

fn transform_operation_tag(operation: TransformOperation) -> u8 {
    match operation {
        TransformOperation::Translate => 0,
        TransformOperation::TranslateX => 1,
        TransformOperation::TranslateY => 2,
        TransformOperation::TranslateZ => 3,
        TransformOperation::Rotate => 4,
        TransformOperation::RotateX => 5,
        TransformOperation::RotateY => 6,
        TransformOperation::RotateZ => 7,
        TransformOperation::Scale => 8,
        TransformOperation::ScaleX => 9,
        TransformOperation::ScaleY => 10,
        TransformOperation::ScaleZ => 11,
        TransformOperation::Skew => 12,
        TransformOperation::SkewX => 13,
        TransformOperation::SkewY => 14,
    }
}

fn filter_kind_tag(kind: FilterKind) -> u8 {
    match kind {
        FilterKind::Blur => 0,
        FilterKind::Brightness => 1,
        FilterKind::Contrast => 2,
        FilterKind::Grayscale => 3,
        FilterKind::HueRotate => 4,
        FilterKind::Invert => 5,
        FilterKind::Opacity => 6,
        FilterKind::Saturate => 7,
        FilterKind::Sepia => 8,
    }
}

fn dimension_tag(dimension: Dimension) -> u8 {
    match dimension {
        Dimension::Width => 0,
        Dimension::Height => 1,
        Dimension::MinWidth => 2,
        Dimension::MaxWidth => 3,
        Dimension::MinHeight => 4,
        Dimension::MaxHeight => 5,
    }
}

fn color_kind_tag(kind: ColorKind) -> u8 {
    match kind {
        ColorKind::Background => 0,
        ColorKind::Text => 1,
        ColorKind::Border => 2,
    }
}

fn fnv1a(mut hash: u64, bytes: &[u8]) -> u64 {
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

/// Built-in utility definitions indexed by family.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UtilityRegistry {
    definitions: BTreeMap<String, UtilityDefinition>,
    order_aliases: BTreeMap<String, String>,
}

impl UtilityRegistry {
    /// Creates a registry containing the initial built-in utility set.
    #[must_use]
    pub fn new() -> Self {
        let mut registry = Self { definitions: BTreeMap::new(), order_aliases: BTreeMap::new() };
        registry.register("block", UtilityDefinition::static_declaration("display", "block", 10));
        registry.register("inline", UtilityDefinition::static_declaration("display", "inline", 10));
        registry.register("flex", UtilityDefinition::flex(10));
        registry.register("grid", UtilityDefinition::static_declaration("display", "grid", 10));
        registry.register("hidden", UtilityDefinition::static_declaration("display", "none", 10));

        for (family, edge) in [
            ("p", SpacingEdge::All),
            ("px", SpacingEdge::X),
            ("py", SpacingEdge::Y),
            ("ps", SpacingEdge::Start),
            ("pe", SpacingEdge::End),
            ("pt", SpacingEdge::Top),
            ("pr", SpacingEdge::Right),
            ("pb", SpacingEdge::Bottom),
            ("pl", SpacingEdge::Left),
        ] {
            registry
                .register(family, UtilityDefinition::Spacing { margin: false, edge, order: 20 });
        }
        for (family, edge) in [
            ("m", SpacingEdge::All),
            ("mx", SpacingEdge::X),
            ("my", SpacingEdge::Y),
            ("ms", SpacingEdge::Start),
            ("me", SpacingEdge::End),
            ("mt", SpacingEdge::Top),
            ("mr", SpacingEdge::Right),
            ("mb", SpacingEdge::Bottom),
            ("ml", SpacingEdge::Left),
        ] {
            registry.register(family, UtilityDefinition::Spacing { margin: true, edge, order: 21 });
        }
        for (family, edge) in
            [("gap", SpacingEdge::All), ("gap-x", SpacingEdge::X), ("gap-y", SpacingEdge::Y)]
        {
            let order = if edge == SpacingEdge::All { 22 } else { 23 };
            registry.register(family, UtilityDefinition::Gap { edge, order });
        }

        for (family, dimension) in [
            ("w", Dimension::Width),
            ("h", Dimension::Height),
            ("min-w", Dimension::MinWidth),
            ("max-w", Dimension::MaxWidth),
            ("min-h", Dimension::MinHeight),
            ("max-h", Dimension::MaxHeight),
        ] {
            registry.register(family, UtilityDefinition::Size { dimension, order: 30 });
        }

        registry
            .register("bg", UtilityDefinition::Color { kind: ColorKind::Background, order: 40 });
        registry.register("text", UtilityDefinition::Color { kind: ColorKind::Text, order: 41 });
        registry
            .register("border", UtilityDefinition::Color { kind: ColorKind::Border, order: 42 });
        registry.register("rounded", UtilityDefinition::Radius { order: 50 });
        for (family, edge) in [
            ("rounded-s", SpacingEdge::Start),
            ("rounded-e", SpacingEdge::End),
            ("rounded-t", SpacingEdge::Top),
            ("rounded-r", SpacingEdge::Right),
            ("rounded-b", SpacingEdge::Bottom),
            ("rounded-l", SpacingEdge::Left),
        ] {
            registry.register(family, UtilityDefinition::RadiusEdge { edge, order: 51 });
        }
        for (family, edge) in [
            ("border-x", SpacingEdge::X),
            ("border-y", SpacingEdge::Y),
            ("border-s", SpacingEdge::Start),
            ("border-e", SpacingEdge::End),
            ("border-t", SpacingEdge::Top),
            ("border-r", SpacingEdge::Right),
            ("border-b", SpacingEdge::Bottom),
            ("border-l", SpacingEdge::Left),
        ] {
            registry.register(family, UtilityDefinition::BorderWidth { edge, order: 43 });
        }
        for (family, edge) in [("space-x", SpacingEdge::X), ("space-y", SpacingEdge::Y)] {
            registry.register(family, UtilityDefinition::Space { edge, order: 23 });
        }
        for (family, edge) in [("divide-x", SpacingEdge::X), ("divide-y", SpacingEdge::Y)] {
            registry.register(family, UtilityDefinition::Divide { edge, order: 44 });
        }
        registry.register("divide", UtilityDefinition::DivideStyleColor { order: 45 });
        registry.register("size", UtilityDefinition::SizeBoth { order: 32 });
        for (family, row) in [("col-span", false), ("row-span", true)] {
            registry.register(family, UtilityDefinition::GridSpan { row, order: 89 });
        }
        for (family, row, start) in [
            ("col-start", false, true),
            ("col-end", false, false),
            ("row-start", true, true),
            ("row-end", true, false),
        ] {
            registry.register(family, UtilityDefinition::GridLine { row, start, order: 90 });
        }
        registry.register("items", UtilityDefinition::AlignItems { order: 60 });
        registry.register("justify", UtilityDefinition::JustifyContent { order: 61 });
        registry.register("grid-cols", UtilityDefinition::GridColumns { order: 62 });
        register_extended_utilities(&mut registry);
        registry.register_order_alias("overflow-wrap-anywhere", "wrap-anywhere");
        registry
    }

    /// Registers or replaces a utility family.
    pub fn register(&mut self, family: impl Into<String>, definition: UtilityDefinition) {
        self.definitions.insert(family.into(), definition);
    }

    /// Registers a utility after validating its public family name.
    pub fn register_checked(
        &mut self,
        family: impl Into<String>,
        definition: UtilityDefinition,
    ) -> Result<(), RegistryError> {
        let family = family.into();
        if family.is_empty()
            || !family
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
        {
            return Err(RegistryError::InvalidName(family));
        }
        if self.definitions.contains_key(&family) {
            return Err(RegistryError::DuplicateName(family));
        }
        self.definitions.insert(family, definition);
        Ok(())
    }

    /// Returns a registered definition for a utility family.
    #[must_use]
    pub fn get(&self, family: &str) -> Option<&UtilityDefinition> {
        self.definitions.get(family)
    }

    /// Returns whether a utility family is registered.
    #[must_use]
    pub fn contains(&self, family: &str) -> bool {
        self.definitions.contains_key(family)
    }

    /// Returns all registered family names in deterministic order.
    #[must_use]
    pub fn families(&self) -> Vec<&str> {
        self.definitions.keys().map(String::as_str).collect()
    }

    /// Registers a candidate whose cascade tie-breaker follows another candidate.
    pub fn register_order_alias(&mut self, alias: impl Into<String>, canonical: impl Into<String>) {
        self.order_aliases.insert(alias.into(), canonical.into());
    }

    /// Returns the candidate whose ordering key this candidate should share.
    #[must_use]
    pub fn order_key_candidate<'a>(&'a self, candidate: &'a str) -> &'a str {
        self.order_aliases.get(candidate).map_or(candidate, String::as_str)
    }

    /// Returns every registered definition in deterministic name order.
    pub fn definitions(&self) -> impl Iterator<Item = (&str, &UtilityDefinition)> {
        self.definitions.iter().map(|(name, definition)| (name.as_str(), definition))
    }

    /// Returns metadata for one utility family.
    #[must_use]
    pub fn descriptor(&self, family: &str) -> Option<UtilityDescriptor> {
        self.get(family).map(|definition| descriptor_for(family, definition))
    }

    /// Returns all utility metadata in deterministic order.
    #[must_use]
    pub fn descriptors(&self) -> Vec<UtilityDescriptor> {
        self.definitions().map(|(name, definition)| descriptor_for(name, definition)).collect()
    }

    /// Validates names and ordering ambiguity in the registry.
    pub fn validate(&self) -> Result<(), RegistryError> {
        for (name, definition) in &self.definitions {
            if name.is_empty()
                || !name
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
            {
                return Err(RegistryError::InvalidName(name.clone()));
            }
            match definition {
                UtilityDefinition::Static { property, value, .. } => {
                    validate_declaration(name, property, value)?;
                }
                UtilityDefinition::Flex { .. } => {}
                UtilityDefinition::Composite { declarations, .. } => {
                    for (property, value) in declarations {
                        validate_declaration(name, property, value)?;
                    }
                }
                UtilityDefinition::Functional { property, .. } if !safe_property(property) => {
                    return Err(RegistryError::InvalidDefinition {
                        name: name.clone(),
                        message: format!("invalid CSS property `{property}`"),
                    });
                }
                UtilityDefinition::Match { declarations, .. } => {
                    if declarations.is_empty()
                        || !declarations.iter().any(|(_, value)| value.contains("{{value}}"))
                    {
                        return Err(RegistryError::InvalidDefinition {
                            name: name.clone(),
                            message: "match utility templates require `{{value}}`".to_owned(),
                        });
                    }
                    for (property, template) in declarations {
                        if !safe_property(property) {
                            return Err(RegistryError::InvalidDefinition {
                                name: name.clone(),
                                message: format!("invalid CSS property `{property}`"),
                            });
                        }
                        let static_template = template.replace("{{value}}", "");
                        if static_template.contains("{{")
                            || static_template.contains("}}")
                            || unsafe_css_fragment(&static_template)
                        {
                            return Err(RegistryError::InvalidDefinition {
                                name: name.clone(),
                                message: format!("unsafe declaration template `{template}`"),
                            });
                        }
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }
}

impl Default for UtilityRegistry {
    fn default() -> Self {
        Self::new()
    }
}

/// Validation errors raised by a utility registry.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RegistryError {
    /// A family name contains unsupported characters or is empty.
    InvalidName(String),
    /// A checked registration attempted to reuse an existing name.
    DuplicateName(String),
    /// A definition would emit unsafe CSS.
    InvalidDefinition {
        /// Utility family containing the invalid definition.
        name: String,
        /// Validation failure detail.
        message: String,
    },
}

impl fmt::Display for RegistryError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidName(name) => write!(formatter, "invalid utility name `{name}`"),
            Self::DuplicateName(name) => write!(formatter, "duplicate utility name `{name}`"),
            Self::InvalidDefinition { name, message } => {
                write!(formatter, "invalid utility definition `{name}`: {message}")
            }
        }
    }
}

fn validate_declaration(name: &str, property: &str, value: &str) -> Result<(), RegistryError> {
    if !safe_property(property) {
        return Err(RegistryError::InvalidDefinition {
            name: name.to_owned(),
            message: format!("invalid CSS property `{property}`"),
        });
    }
    if unsafe_css_fragment(value) {
        return Err(RegistryError::InvalidDefinition {
            name: name.to_owned(),
            message: "CSS declaration value contains an unsafe fragment".to_owned(),
        });
    }
    Ok(())
}

impl Error for RegistryError {}

fn descriptor_for(name: &str, definition: &UtilityDefinition) -> UtilityDescriptor {
    let (value_schema, negative_policy, arbitrary_policy, properties, category, description) =
        match definition {
            UtilityDefinition::Static { property, .. } => {
                let namespace =
                    static_theme_namespace(name, property).unwrap_or(ValueNamespace::Keyword);
                (
                    ValueSchema::new(namespace, false, ArbitraryPolicy::Unsupported),
                    NegativePolicy::Unsupported,
                    ArbitraryPolicy::Unsupported,
                    vec![CssProperty::new(property)],
                    category_for(name),
                    format!("Sets {property}"),
                )
            }
            UtilityDefinition::Flex { .. } => (
                ValueSchema::new(ValueNamespace::Raw, false, ArbitraryPolicy::Allowed),
                NegativePolicy::Unsupported,
                ArbitraryPolicy::Allowed,
                vec![CssProperty::new("display"), CssProperty::new("flex")],
                UtilityCategory::Layout,
                "Sets display or the flex shorthand".to_owned(),
            ),
            UtilityDefinition::Composite { declarations, .. } => (
                ValueSchema::new(ValueNamespace::Keyword, false, ArbitraryPolicy::Unsupported),
                NegativePolicy::Unsupported,
                ArbitraryPolicy::Unsupported,
                declarations.iter().map(|(property, _)| CssProperty::new(property)).collect(),
                category_for(name),
                "Emits a deterministic declaration bundle".to_owned(),
            ),
            UtilityDefinition::LineClamp { .. } => (
                ValueSchema::new(ValueNamespace::Integer, true, ArbitraryPolicy::Allowed),
                NegativePolicy::Unsupported,
                ArbitraryPolicy::Allowed,
                ["overflow", "display", "-webkit-box-orient", "-webkit-line-clamp"]
                    .into_iter()
                    .map(CssProperty::new)
                    .collect(),
                UtilityCategory::Typography,
                "Clamps text to a number of lines".to_owned(),
            ),
            UtilityDefinition::Filter { kind, backdrop, .. } => (
                ValueSchema::new(
                    ValueNamespace::Raw,
                    !kind.value_is_optional(),
                    ArbitraryPolicy::Allowed,
                ),
                if matches!(kind, FilterKind::HueRotate) {
                    NegativePolicy::Allowed
                } else {
                    NegativePolicy::Unsupported
                },
                ArbitraryPolicy::Allowed,
                vec![
                    CssProperty::new(kind.variable_name(*backdrop)),
                    CssProperty::new(if *backdrop { "backdrop-filter" } else { "filter" }),
                ],
                UtilityCategory::Effects,
                format!("Emits a composable {}() filter", kind.function_name()),
            ),
            UtilityDefinition::DropShadow { .. } => (
                ValueSchema::new(ValueNamespace::Shadow, false, ArbitraryPolicy::Allowed),
                NegativePolicy::Unsupported,
                ArbitraryPolicy::Allowed,
                vec![CssProperty::new("--tw-drop-shadow"), CssProperty::new("filter")],
                UtilityCategory::Effects,
                "Emits a composable drop-shadow filter".to_owned(),
            ),
            UtilityDefinition::Transform { operation, .. } => {
                let mut properties = operation
                    .variables()
                    .iter()
                    .map(|property| CssProperty::new(*property))
                    .collect::<Vec<_>>();
                properties.push(CssProperty::new("transform"));
                (
                    ValueSchema::new(
                        if operation.is_scale() {
                            ValueNamespace::Number
                        } else if operation.is_angle() {
                            ValueNamespace::Raw
                        } else {
                            ValueNamespace::Spacing
                        },
                        true,
                        ArbitraryPolicy::Allowed,
                    ),
                    if operation.is_scale() {
                        NegativePolicy::Unsupported
                    } else {
                        NegativePolicy::Allowed
                    },
                    ArbitraryPolicy::Allowed,
                    properties,
                    UtilityCategory::TransformsTransitions,
                    "Emits a composable transform operation".to_owned(),
                )
            }
            UtilityDefinition::Ring { offset, inset, .. } => (
                ValueSchema::new(ValueNamespace::Raw, !offset && !inset, ArbitraryPolicy::Allowed),
                NegativePolicy::Unsupported,
                ArbitraryPolicy::Allowed,
                vec![
                    CssProperty::new(if *inset {
                        "--tw-inset-ring-width"
                    } else if *offset {
                        "--tw-ring-offset-width"
                    } else {
                        "--tw-ring-width"
                    }),
                    CssProperty::new(if *inset {
                        "--tw-inset-ring-color"
                    } else if *offset {
                        "--tw-ring-offset-color"
                    } else {
                        "--tw-ring-color"
                    }),
                    CssProperty::new("box-shadow"),
                ],
                UtilityCategory::Effects,
                "Emits a composable ring shadow".to_owned(),
            ),
            UtilityDefinition::Spacing { margin, edge, .. } => (
                ValueSchema::new(ValueNamespace::Spacing, true, ArbitraryPolicy::Allowed),
                NegativePolicy::Allowed,
                ArbitraryPolicy::Allowed,
                spacing_properties(*margin, *edge),
                UtilityCategory::SpacingSizing,
                if *margin { "Sets margin spacing" } else { "Sets padding spacing" }.to_owned(),
            ),
            UtilityDefinition::Reverse { variable, .. } => (
                ValueSchema::new(ValueNamespace::Keyword, false, ArbitraryPolicy::Unsupported),
                NegativePolicy::Unsupported,
                ArbitraryPolicy::Unsupported,
                vec![CssProperty::new(variable)],
                UtilityCategory::SpacingSizing,
                "Reverses sibling spacing or divider placement".to_owned(),
            ),
            UtilityDefinition::Gap { edge, .. } => (
                ValueSchema::new(ValueNamespace::Spacing, true, ArbitraryPolicy::Allowed),
                NegativePolicy::Unsupported,
                ArbitraryPolicy::Allowed,
                gap_properties(*edge),
                UtilityCategory::FlexGrid,
                "Sets a grid or flex gap".to_owned(),
            ),
            UtilityDefinition::Size { dimension, .. } => (
                ValueSchema::new(
                    match dimension {
                        Dimension::Width | Dimension::MinWidth | Dimension::MaxWidth => {
                            ValueNamespace::Width
                        }
                        Dimension::Height | Dimension::MinHeight | Dimension::MaxHeight => {
                            ValueNamespace::Height
                        }
                    },
                    true,
                    ArbitraryPolicy::Allowed,
                ),
                NegativePolicy::Unsupported,
                ArbitraryPolicy::Allowed,
                vec![CssProperty::new(dimension.property())],
                UtilityCategory::SpacingSizing,
                "Sets a box dimension".to_owned(),
            ),
            UtilityDefinition::Color { kind, .. } => (
                ValueSchema::new(ValueNamespace::Color, true, ArbitraryPolicy::Allowed),
                NegativePolicy::Unsupported,
                ArbitraryPolicy::Allowed,
                vec![CssProperty::new(kind.property())],
                UtilityCategory::BackgroundBorder,
                "Sets a color".to_owned(),
            ),
            UtilityDefinition::Radius { .. } => (
                ValueSchema::new(ValueNamespace::Radius, false, ArbitraryPolicy::Allowed),
                NegativePolicy::Unsupported,
                ArbitraryPolicy::Allowed,
                vec![CssProperty::new("border-radius")],
                UtilityCategory::BackgroundBorder,
                "Sets border radius".to_owned(),
            ),
            UtilityDefinition::AlignItems { .. } => (
                ValueSchema::new(ValueNamespace::Keyword, true, ArbitraryPolicy::Unsupported),
                NegativePolicy::Unsupported,
                ArbitraryPolicy::Unsupported,
                vec![CssProperty::new("align-items")],
                UtilityCategory::FlexGrid,
                "Aligns items on the cross axis".to_owned(),
            ),
            UtilityDefinition::JustifyContent { .. } => (
                ValueSchema::new(ValueNamespace::Keyword, true, ArbitraryPolicy::Unsupported),
                NegativePolicy::Unsupported,
                ArbitraryPolicy::Unsupported,
                vec![CssProperty::new("justify-content")],
                UtilityCategory::FlexGrid,
                "Justifies content on the main axis".to_owned(),
            ),
            UtilityDefinition::GridColumns { .. } => (
                ValueSchema::new(ValueNamespace::Integer, true, ArbitraryPolicy::Allowed),
                NegativePolicy::Unsupported,
                ArbitraryPolicy::Allowed,
                vec![CssProperty::new("grid-template-columns")],
                UtilityCategory::FlexGrid,
                "Defines grid columns".to_owned(),
            ),
            UtilityDefinition::BorderWidth { edge, .. } => (
                ValueSchema::new(ValueNamespace::Length, false, ArbitraryPolicy::Allowed),
                NegativePolicy::Unsupported,
                ArbitraryPolicy::Allowed,
                border_properties(*edge),
                UtilityCategory::BackgroundBorder,
                "Sets border width".to_owned(),
            ),
            UtilityDefinition::RadiusEdge { edge, .. } => (
                ValueSchema::new(ValueNamespace::Radius, false, ArbitraryPolicy::Allowed),
                NegativePolicy::Unsupported,
                ArbitraryPolicy::Allowed,
                radius_properties(*edge),
                UtilityCategory::BackgroundBorder,
                "Sets directional border radius".to_owned(),
            ),
            UtilityDefinition::Space { edge, .. } => (
                ValueSchema::new(ValueNamespace::Spacing, true, ArbitraryPolicy::Allowed),
                NegativePolicy::Allowed,
                ArbitraryPolicy::Allowed,
                vec![CssProperty::new(match edge {
                    SpacingEdge::X => "margin-left",
                    SpacingEdge::Y => "margin-top",
                    _ => "margin",
                })],
                UtilityCategory::SpacingSizing,
                "Adds spacing between siblings".to_owned(),
            ),
            UtilityDefinition::Divide { edge, .. } => (
                ValueSchema::new(ValueNamespace::Keyword, false, ArbitraryPolicy::Unsupported),
                NegativePolicy::Unsupported,
                ArbitraryPolicy::Unsupported,
                vec![CssProperty::new(match edge {
                    SpacingEdge::X => "border-left-width",
                    SpacingEdge::Y => "border-top-width",
                    _ => "border-width",
                })],
                UtilityCategory::BackgroundBorder,
                "Adds borders between siblings".to_owned(),
            ),
            UtilityDefinition::DivideStyleColor { .. } => (
                ValueSchema::new(ValueNamespace::Color, true, ArbitraryPolicy::Allowed),
                NegativePolicy::Unsupported,
                ArbitraryPolicy::Allowed,
                vec![CssProperty::new("border-color"), CssProperty::new("border-style")],
                UtilityCategory::BackgroundBorder,
                "Sets sibling divider color or style".to_owned(),
            ),
            UtilityDefinition::SizeBoth { .. } => (
                ValueSchema::new(ValueNamespace::Spacing, true, ArbitraryPolicy::Allowed),
                NegativePolicy::Unsupported,
                ArbitraryPolicy::Allowed,
                vec![CssProperty::new("width"), CssProperty::new("height")],
                UtilityCategory::SpacingSizing,
                "Sets width and height together".to_owned(),
            ),
            UtilityDefinition::GridSpan { row, .. } => (
                ValueSchema::new(ValueNamespace::Integer, true, ArbitraryPolicy::Allowed),
                NegativePolicy::Unsupported,
                ArbitraryPolicy::Allowed,
                vec![CssProperty::new(if *row { "grid-row" } else { "grid-column" })],
                UtilityCategory::FlexGrid,
                "Sets a grid span".to_owned(),
            ),
            UtilityDefinition::GridLine { row, start, .. } => (
                ValueSchema::new(ValueNamespace::Integer, true, ArbitraryPolicy::Allowed),
                NegativePolicy::Unsupported,
                ArbitraryPolicy::Allowed,
                vec![CssProperty::new(if *row {
                    if *start {
                        "grid-row-start"
                    } else {
                        "grid-row-end"
                    }
                } else if *start {
                    "grid-column-start"
                } else {
                    "grid-column-end"
                })],
                UtilityCategory::FlexGrid,
                "Sets a grid line".to_owned(),
            ),
            UtilityDefinition::Mask { kind, .. } => (
                ValueSchema::new(ValueNamespace::Raw, true, ArbitraryPolicy::Typed),
                if matches!(kind, MaskKind::LinearPosition | MaskKind::ConicPosition) {
                    NegativePolicy::Allowed
                } else {
                    NegativePolicy::Unsupported
                },
                ArbitraryPolicy::Typed,
                vec![CssProperty::new("mask-image"), CssProperty::new("mask-composite")],
                UtilityCategory::Effects,
                "Composes a CSS mask gradient or edge mask".to_owned(),
            ),
            UtilityDefinition::ObjectPosition { .. } => (
                ValueSchema::new(ValueNamespace::Raw, true, ArbitraryPolicy::Allowed),
                NegativePolicy::Unsupported,
                ArbitraryPolicy::Allowed,
                vec![CssProperty::new("object-position")],
                UtilityCategory::Layout,
                "Sets object-position".to_owned(),
            ),
            UtilityDefinition::Functional { property, namespace, required, negative, .. } => (
                ValueSchema::new(
                    namespace.clone(),
                    *required || !namespace_has_theme_defaults(namespace),
                    ArbitraryPolicy::Allowed,
                ),
                if *negative { NegativePolicy::Allowed } else { NegativePolicy::Unsupported },
                ArbitraryPolicy::Allowed,
                vec![CssProperty::new(property)],
                category_for(name),
                format!("Sets {property}"),
            ),
            UtilityDefinition::Match { declarations, namespace, required, negative, .. } => (
                ValueSchema::new(
                    namespace.clone(),
                    *required || !namespace_has_theme_defaults(namespace),
                    ArbitraryPolicy::Allowed,
                ),
                if *negative { NegativePolicy::Allowed } else { NegativePolicy::Unsupported },
                ArbitraryPolicy::Allowed,
                declarations.iter().map(|(property, _)| CssProperty::new(property)).collect(),
                category_for(name),
                "Emits typed multi-declaration templates".to_owned(),
            ),
        };
    let modifier_schema = if matches!(
        definition,
        UtilityDefinition::Color { .. }
            | UtilityDefinition::Ring { .. }
            | UtilityDefinition::DivideStyleColor { .. }
    ) {
        ModifierSchema::optional(ValueNamespace::Percentage, "Optional color alpha modifier")
    } else if name.starts_with("shadow") {
        ModifierSchema::utility_specific("Optional shadow alpha modifier")
    } else {
        ModifierSchema::unsupported()
    };
    let value_schema = if value_schema.description.is_empty() {
        let namespace = value_schema.namespace.as_str();
        value_schema.with_description(format!("{namespace} values"))
    } else {
        value_schema
    };
    let value_schema = match definition {
        UtilityDefinition::AlignItems { .. } => {
            value_schema.with_allowed_values(["start", "end", "center", "baseline", "stretch"])
        }
        UtilityDefinition::JustifyContent { .. } => value_schema.with_allowed_values([
            "normal", "start", "end", "center", "between", "around", "evenly", "stretch",
        ]),
        _ => value_schema,
    };
    let namespaces = match &value_schema.namespace {
        ValueNamespace::Keyword | ValueNamespace::Raw => Vec::new(),
        namespace => vec![namespace.as_str().to_owned()],
    };
    UtilityDescriptor {
        id: UtilityId::new(name),
        names: vec![name.to_owned()],
        category,
        description,
        value_schema,
        modifier_schema,
        negative_policy,
        arbitrary_policy,
        theme_namespaces: namespaces,
        emitted_properties: properties,
        dependencies: descriptor_dependencies(definition),
        ordering_group: u32::from(definition.order()),
        examples: vec![UtilityExample {
            candidate: name.to_owned(),
            description: "Registered utility family".to_owned(),
        }],
        docs_key: format!("utility.{name}"),
        stability: Stability::Stable,
    }
}

fn descriptor_dependencies(definition: &UtilityDefinition) -> Vec<String> {
    let mut dependencies = BTreeMap::new();
    let declarations = match definition {
        UtilityDefinition::Composite { declarations, .. }
        | UtilityDefinition::Match { declarations, .. } => Some(declarations),
        _ => None,
    };
    if let Some(declarations) = declarations {
        for (_, value) in declarations {
            for name in css_dependencies(value) {
                dependencies.insert(name, ());
            }
        }
    }
    dependencies.into_keys().collect()
}

fn static_theme_namespace(name: &str, property: &str) -> Option<ValueNamespace> {
    match property {
        "font-size" if name.starts_with("text-") => Some(ValueNamespace::FontSize),
        "font-family" if name.starts_with("font-") => Some(ValueNamespace::FontFamily),
        "line-height" if name.starts_with("leading-") => Some(ValueNamespace::LineHeight),
        "box-shadow" if name.starts_with("shadow") => Some(ValueNamespace::Shadow),
        _ => None,
    }
}

fn category_for(name: &str) -> UtilityCategory {
    match name {
        name if name.starts_with("text-")
            || matches!(name, "text" | "font" | "leading" | "tracking") =>
        {
            UtilityCategory::Typography
        }
        name if name.starts_with("bg")
            || name.starts_with("border")
            || name.starts_with("rounded") =>
        {
            UtilityCategory::BackgroundBorder
        }
        name if name.starts_with("shadow")
            || name.starts_with("opacity")
            || name.starts_with("filter") =>
        {
            UtilityCategory::Effects
        }
        name if name.starts_with("transition")
            || name.starts_with("duration")
            || name.starts_with("ease")
            || name.starts_with("animate") =>
        {
            UtilityCategory::TransformsTransitions
        }
        name if name.starts_with("grid")
            || name.starts_with("flex")
            || name.starts_with("justify")
            || name.starts_with("items")
            || name.starts_with("gap") =>
        {
            UtilityCategory::FlexGrid
        }
        name if name.starts_with("p")
            || name.starts_with("m")
            || name.starts_with("w")
            || name.starts_with("h")
            || name.starts_with("size") =>
        {
            UtilityCategory::SpacingSizing
        }
        _ => UtilityCategory::Layout,
    }
}

fn spacing_properties(margin: bool, edge: SpacingEdge) -> Vec<CssProperty> {
    let property = if margin { "margin" } else { "padding" };
    match edge {
        SpacingEdge::All => vec![CssProperty::new(property)],
        SpacingEdge::X => vec![
            CssProperty::new(format!("{property}-left")),
            CssProperty::new(format!("{property}-right")),
        ],
        SpacingEdge::Y => vec![
            CssProperty::new(format!("{property}-top")),
            CssProperty::new(format!("{property}-bottom")),
        ],
        SpacingEdge::Top => vec![CssProperty::new(format!("{property}-top"))],
        SpacingEdge::Right => vec![CssProperty::new(format!("{property}-right"))],
        SpacingEdge::Bottom => vec![CssProperty::new(format!("{property}-bottom"))],
        SpacingEdge::Left => vec![CssProperty::new(format!("{property}-left"))],
        SpacingEdge::Start => vec![CssProperty::new(format!("{property}-inline-start"))],
        SpacingEdge::End => vec![CssProperty::new(format!("{property}-inline-end"))],
    }
}

fn gap_properties(edge: SpacingEdge) -> Vec<CssProperty> {
    vec![CssProperty::new(match edge {
        SpacingEdge::All => "gap",
        SpacingEdge::X => "column-gap",
        SpacingEdge::Y => "row-gap",
        SpacingEdge::Top
        | SpacingEdge::Right
        | SpacingEdge::Bottom
        | SpacingEdge::Left
        | SpacingEdge::Start
        | SpacingEdge::End => "gap",
    })]
}

fn border_properties(edge: SpacingEdge) -> Vec<CssProperty> {
    let sides: &[&str] = match edge {
        SpacingEdge::All => &[""],
        SpacingEdge::X => &["left", "right"],
        SpacingEdge::Y => &["top", "bottom"],
        SpacingEdge::Top => &["top"],
        SpacingEdge::Right => &["right"],
        SpacingEdge::Bottom => &["bottom"],
        SpacingEdge::Left => &["left"],
        SpacingEdge::Start => &["inline-start"],
        SpacingEdge::End => &["inline-end"],
    };
    let mut properties = Vec::new();
    for component in ["width", "color", "style"] {
        for side in sides {
            let property = if side.is_empty() {
                format!("border-{component}")
            } else {
                format!("border-{side}-{component}")
            };
            properties.push(CssProperty::new(property));
        }
    }
    properties
}
fn radius_properties(edge: SpacingEdge) -> Vec<CssProperty> {
    match edge {
        SpacingEdge::All => vec![CssProperty::new("border-radius")],
        SpacingEdge::X => vec![
            CssProperty::new("border-start-start-radius"),
            CssProperty::new("border-end-end-radius"),
        ],
        SpacingEdge::Y => vec![
            CssProperty::new("border-start-start-radius"),
            CssProperty::new("border-end-end-radius"),
        ],
        SpacingEdge::Top => vec![
            CssProperty::new("border-top-left-radius"),
            CssProperty::new("border-top-right-radius"),
        ],
        SpacingEdge::Right => vec![
            CssProperty::new("border-top-right-radius"),
            CssProperty::new("border-bottom-right-radius"),
        ],
        SpacingEdge::Bottom => vec![
            CssProperty::new("border-bottom-left-radius"),
            CssProperty::new("border-bottom-right-radius"),
        ],
        SpacingEdge::Left => vec![
            CssProperty::new("border-top-left-radius"),
            CssProperty::new("border-bottom-left-radius"),
        ],
        SpacingEdge::Start => vec![
            CssProperty::new("border-start-start-radius"),
            CssProperty::new("border-end-start-radius"),
            CssProperty::new("border-radius"),
        ],
        SpacingEdge::End => vec![
            CssProperty::new("border-start-end-radius"),
            CssProperty::new("border-end-end-radius"),
            CssProperty::new("border-radius"),
        ],
    }
}

/// The category of a utility resolution error.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UtilityErrorKind {
    /// No definition was registered for the family.
    UnknownUtility,
    /// A value was required but was absent.
    MissingValue,
    /// A named value was not found in the relevant theme map.
    UnknownThemeValue,
    /// An arbitrary value contains characters that could escape a declaration.
    InvalidArbitraryValue,
    /// A negative marker was used by a utility that does not support it.
    UnsupportedNegative,
    /// A named value is not accepted by the utility family.
    InvalidValue,
    /// A utility that accepts no value received one.
    UnexpectedValue,
    /// A registered static declaration would produce invalid or unsafe CSS.
    InvalidDeclaration,
    /// A parsed modifier is not supported by the utility definition.
    UnsupportedModifier,
    /// A supported modifier has the wrong value shape.
    InvalidModifier,
}

impl UtilityErrorKind {
    const fn code(self) -> DiagnosticCode {
        DiagnosticCode::new(match self {
            Self::UnknownUtility => "utility.unknown",
            Self::MissingValue => "utility.missing-value",
            Self::UnknownThemeValue => "utility.unknown-theme-value",
            Self::InvalidArbitraryValue => "utility.invalid-arbitrary-value",
            Self::UnsupportedNegative => "utility.unsupported-negative",
            Self::InvalidValue => "utility.invalid-value",
            Self::UnexpectedValue => "utility.unexpected-value",
            Self::InvalidDeclaration => "utility.invalid-declaration",
            Self::UnsupportedModifier => "utility.unsupported-modifier",
            Self::InvalidModifier => "utility.invalid-modifier",
        })
    }
}

/// A typed error raised while lowering one parsed utility.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UtilityError {
    kind: UtilityErrorKind,
    family: String,
    value: Option<String>,
}

impl UtilityError {
    fn new(kind: UtilityErrorKind, family: &str, value: Option<&str>) -> Self {
        Self { kind, family: family.to_owned(), value: value.map(str::to_owned) }
    }

    /// Returns the error category.
    #[must_use]
    pub const fn kind(&self) -> UtilityErrorKind {
        self.kind
    }

    /// Returns the utility family involved in the error.
    #[must_use]
    pub fn family(&self) -> &str {
        &self.family
    }

    /// Returns the optional value involved in the error.
    #[must_use]
    pub fn value(&self) -> Option<&str> {
        self.value.as_deref()
    }

    /// Converts the error into a source-aware diagnostic.
    #[must_use]
    pub fn to_diagnostic(&self, source: SourceId, span: Span) -> Diagnostic {
        Diagnostic::error(self.kind.code(), self.to_string())
            .with_source(source)
            .with_span(span)
            .with_explanation(
            "The parsed utility was rejected by its declarative value, modifier, or safety policy.",
        )
    }
}

impl fmt::Display for UtilityError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match (self.kind, self.value.as_deref()) {
            (UtilityErrorKind::UnknownUtility, _) => {
                write!(formatter, "unknown utility family `{}`", self.family)
            }
            (UtilityErrorKind::MissingValue, _) => {
                write!(formatter, "utility `{}` requires a value", self.family)
            }
            (UtilityErrorKind::UnknownThemeValue, Some(value)) => {
                write!(formatter, "unknown theme value `{value}` for utility `{}`", self.family)
            }
            (UtilityErrorKind::InvalidArbitraryValue, Some(value)) => {
                write!(formatter, "unsafe arbitrary value `{value}` for utility `{}`", self.family)
            }
            (UtilityErrorKind::UnsupportedNegative, _) => {
                write!(formatter, "utility `{}` does not support negative values", self.family)
            }
            (UtilityErrorKind::InvalidValue, Some(value)) => {
                write!(formatter, "invalid value `{value}` for utility `{}`", self.family)
            }
            (UtilityErrorKind::UnexpectedValue, Some(value)) => {
                write!(formatter, "utility `{}` does not accept value `{value}`", self.family)
            }
            (UtilityErrorKind::InvalidDeclaration, Some(value)) => {
                write!(
                    formatter,
                    "unsafe static declaration `{value}` for utility `{}`",
                    self.family
                )
            }
            (UtilityErrorKind::UnsupportedModifier, Some(value)) => {
                write!(formatter, "utility `{}` does not support modifier `{value}`", self.family)
            }
            (UtilityErrorKind::InvalidModifier, Some(value)) => {
                write!(formatter, "invalid modifier `{value}` for utility `{}`", self.family)
            }
            _ => write!(formatter, "invalid utility `{}`", self.family),
        }
    }
}

impl Error for UtilityError {}

/// A utility lowered into a selector, declarations, and a stable utility rank.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ResolvedUtility {
    selector: String,
    declarations: Vec<CssDeclaration>,
    order: u16,
    value: Option<ResolvedValue>,
    modifier: Option<ResolvedValue>,
}

/// A typed value produced by semantic resolution.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub enum ResolvedValue {
    /// A CSS length.
    Length(String),
    /// A CSS number.
    Number(String),
    /// A CSS integer.
    Integer(String),
    /// A CSS percentage.
    Percentage(String),
    /// A CSS color.
    Color(String),
    /// A CSS ratio.
    Ratio(String),
    /// A CSS time.
    Time(String),
    /// A CSS angle.
    Angle(String),
    /// A CSS keyword.
    Keyword(String),
    /// Validated raw CSS content.
    RawCss(String),
}

impl ResolvedValue {
    /// Returns the CSS serialization of the typed value.
    #[must_use]
    pub fn css(&self) -> &str {
        match self {
            Self::Length(value)
            | Self::Number(value)
            | Self::Integer(value)
            | Self::Percentage(value)
            | Self::Color(value)
            | Self::Ratio(value)
            | Self::Time(value)
            | Self::Angle(value)
            | Self::Keyword(value)
            | Self::RawCss(value) => value,
        }
    }
}

impl ResolvedUtility {
    /// Returns the escaped class selector.
    #[must_use]
    pub fn selector(&self) -> &str {
        &self.selector
    }

    /// Returns declarations in their deterministic property order.
    #[must_use]
    pub fn declarations(&self) -> &[CssDeclaration] {
        &self.declarations
    }

    /// Returns the utility ordering rank.
    #[must_use]
    pub const fn order(&self) -> u16 {
        self.order
    }

    /// Returns the typed primary value, if this utility has one.
    #[must_use]
    pub fn value(&self) -> Option<&ResolvedValue> {
        self.value.as_ref()
    }

    /// Returns the typed modifier, if one was consumed.
    #[must_use]
    pub fn modifier(&self) -> Option<&ResolvedValue> {
        self.modifier.as_ref()
    }

    /// Converts this utility into a CSS IR style rule.
    #[must_use]
    pub fn into_rule(self, tie_breaker: u64) -> CssRule {
        CssRule::style(
            OrderKey::new(0, 0, self.order, tie_breaker),
            self.selector,
            self.declarations,
        )
    }
}

fn accepts_compound_values(definition: &UtilityDefinition) -> bool {
    !matches!(
        definition,
        UtilityDefinition::Static { .. }
            | UtilityDefinition::Composite { .. }
            | UtilityDefinition::Reverse { .. }
    )
}

/// Resolves a parsed candidate through a registry and theme.
pub fn resolve(
    candidate: &CandidateAst<'_>,
    theme: &Theme,
    registry: &UtilityRegistry,
) -> Result<ResolvedUtility, UtilityError> {
    let utility = candidate.utility();
    if let Some(property) = utility.arbitrary_property() {
        if !safe_property(property.property) || unsafe_css_fragment(property.value.content()) {
            return Err(UtilityError::new(
                UtilityErrorKind::InvalidDeclaration,
                property.property,
                Some(property.value.content()),
            ));
        }
        let value = decode_arbitrary(property.value.content()).map_err(|_| {
            UtilityError::new(
                UtilityErrorKind::InvalidArbitraryValue,
                property.property,
                Some(property.value.content()),
            )
        })?;
        let declaration =
            declaration_with_dependencies(property.property, value, candidate.is_important());
        return Ok(ResolvedUtility {
            selector: escape_class_selector(candidate.raw()),
            declarations: vec![declaration],
            order: 1,
            value: Some(ResolvedValue::RawCss(property.value.content().to_owned())),
            modifier: None,
        });
    }
    let mut family_override = None;
    let mut value_override = None;
    if registry.get(utility.raw()).is_some() && utility.raw() != utility.family() {
        family_override = Some(utility.raw().to_owned());
        value_override = Some(None);
    } else if let Some(original_value) = utility.value() {
        let exact_compound = format!("{}-{}", utility.family(), original_value.raw());
        if registry.get(&exact_compound).is_some_and(accepts_compound_values) {
            family_override = Some(exact_compound);
            value_override = Some(None);
        }
        let mut longest = None;
        for (index, _) in original_value.raw().match_indices('-') {
            let prefix = &original_value.raw()[..index];
            if prefix.is_empty() || prefix.starts_with('[') || prefix.starts_with('(') {
                continue;
            }
            let candidate_family = format!("{}-{}", utility.family(), prefix);
            if registry.get(&candidate_family).is_some_and(accepts_compound_values) {
                longest = Some((index, candidate_family));
            }
        }
        if let Some((index, candidate_family)) = longest {
            if let Ok(value) = parse_value_at(original_value.raw(), index + 1) {
                family_override = Some(candidate_family);
                value_override = Some(Some(value));
            }
        }
    }
    let family = family_override.as_deref().unwrap_or_else(|| utility.family());
    let effective_value = match &value_override {
        Some(value) => value.as_ref().copied(),
        None => utility.value(),
    };
    let family_definition = registry.get(family);
    let exact_base_name = effective_value.map(|value| format!("{}-{}", family, value.raw()));
    let exact_definition = registry
        .get(utility.raw())
        .or_else(|| exact_base_name.as_deref().and_then(|name| registry.get(name)));
    let exact_name_match = utility.raw() != family && exact_definition.is_some();
    let definition =
        if exact_name_match { exact_definition } else { family_definition.or(exact_definition) }
            .ok_or_else(|| UtilityError::new(UtilityErrorKind::UnknownUtility, family, None))?;
    validate_typed_value(effective_value, definition, family)?;
    let value_text = effective_value.map(ValueAst::content);
    let important = candidate.is_important();
    let mut resolved_value = None;
    let mut resolved_modifier = None;
    let mut resolved_order = definition.order();
    let declarations = match definition {
        UtilityDefinition::Static { property, value, .. } => {
            if !safe_property(property) || unsafe_css_fragment(value) {
                return Err(UtilityError::new(
                    UtilityErrorKind::InvalidDeclaration,
                    family,
                    Some(value),
                ));
            }
            if utility.is_negative() {
                return Err(UtilityError::new(
                    UtilityErrorKind::UnsupportedNegative,
                    family,
                    value_text,
                ));
            }
            if value_text.is_some()
                && !exact_name_match
                && property != "box-shadow"
                && property != "outline-style"
            {
                return Err(UtilityError::new(
                    UtilityErrorKind::UnexpectedValue,
                    family,
                    value_text,
                ));
            }
            if property == "box-shadow" && !exact_name_match && effective_value.is_some() {
                if let Some(color) = box_shadow_color_value(
                    required_value(effective_value, family)?,
                    theme,
                    family,
                    "shadow",
                )? {
                    let mut color = color;
                    resolved_value = Some(ResolvedValue::Color(color.clone()));
                    if let Some(modifier) = utility.modifier() {
                        let (css_modifier, typed_modifier) = color_modifier(modifier, family)?;
                        resolved_modifier = Some(typed_modifier);
                        color = format!("color-mix(in srgb, {color} {css_modifier}, transparent)");
                    }
                    return Ok(ResolvedUtility {
                        selector: escape_class_selector(candidate.raw()),
                        declarations: vec![
                            CssDeclaration::new("--tw-shadow-color", color)
                                .with_important(important),
                            CssDeclaration::new("--tw-shadow", "var(--tw-shadow-colored)")
                                .with_important(important),
                        ],
                        order: 182,
                        value: resolved_value,
                        modifier: resolved_modifier,
                    });
                }
            }
            if property == "outline-style" && value_text.is_some() && !exact_name_match {
                let value = required_value(effective_value, family)?;
                ensure_no_modifier(utility.modifier(), family)?;
                if let Some(style) = border_style_value(value) {
                    if style == "hidden" {
                        resolved_value = Some(ResolvedValue::Keyword(style.to_owned()));
                        return Ok(ResolvedUtility {
                            selector: escape_class_selector(candidate.raw()),
                            declarations: vec![
                                CssDeclaration::new("outline", "2px solid transparent")
                                    .with_important(important),
                                CssDeclaration::new("outline-offset", "2px")
                                    .with_important(important),
                            ],
                            order: definition.order(),
                            value: resolved_value,
                            modifier: resolved_modifier,
                        });
                    }
                    resolved_value = Some(ResolvedValue::Keyword(style.to_owned()));
                    return Ok(ResolvedUtility {
                        selector: escape_class_selector(candidate.raw()),
                        declarations: vec![
                            CssDeclaration::new("outline-style", style).with_important(important)
                        ],
                        order: definition.order(),
                        value: resolved_value,
                        modifier: resolved_modifier,
                    });
                }
                if border_value_is_width(value) {
                    let width = border_width_value(value, family)?;
                    resolved_value = Some(ResolvedValue::Length(width.clone()));
                    return Ok(ResolvedUtility {
                        selector: escape_class_selector(candidate.raw()),
                        declarations: vec![
                            CssDeclaration::new("outline-width", width).with_important(important)
                        ],
                        order: definition.order(),
                        value: resolved_value,
                        modifier: resolved_modifier,
                    });
                }
                return Err(UtilityError::new(UtilityErrorKind::InvalidValue, family, value_text));
            }
            let mut rendered_value = static_theme_value(utility.raw(), property, value, theme);
            if value_text.is_some() && !exact_name_match {
                rendered_value =
                    shadow_value(required_value(effective_value, family)?, theme, family)?;
            }
            if unsafe_css_fragment(&rendered_value) {
                return Err(UtilityError::new(
                    UtilityErrorKind::InvalidDeclaration,
                    family,
                    Some(&rendered_value),
                ));
            }
            if let Some(modifier) = utility.modifier() {
                if property != "box-shadow" {
                    return Err(UtilityError::new(
                        UtilityErrorKind::UnsupportedModifier,
                        family,
                        Some(modifier.content()),
                    ));
                }
                let (shadow, typed_modifier) = shadow_modifier(&rendered_value, modifier, family)?;
                rendered_value = shadow;
                resolved_modifier = Some(typed_modifier);
            }
            resolved_value = Some(ResolvedValue::RawCss(rendered_value.clone()));
            if property == "box-shadow" && is_css_wide_keyword(&rendered_value) {
                let shadow = if is_reverting_keyword(&rendered_value) {
                    rendered_value.as_str()
                } else {
                    "0 0 #0000"
                };
                vec![
                    CssDeclaration::new("--tw-shadow", shadow).with_important(important),
                    CssDeclaration::new(property.clone(), rendered_value).with_important(important),
                ]
            } else if property == "box-shadow" {
                let shadow = if is_none_shadow(&rendered_value) {
                    "0 0 #0000".to_owned()
                } else {
                    rendered_value.clone()
                };
                let (fallback_shadow, colored_shadow) =
                    shadow_color_custom_properties(&shadow, "--tw-shadow-color")
                        .unwrap_or_else(|| (shadow.clone(), shadow.clone()));
                let shadow = if candidate.variants().is_empty() { shadow } else { fallback_shadow };
                vec![
                    CssDeclaration::new("--tw-shadow", shadow).with_important(important),
                    CssDeclaration::new("--tw-shadow-colored", colored_shadow)
                        .with_important(important),
                    declaration_with_dependencies("box-shadow", ring_composition(), important),
                ]
            } else {
                vec![CssDeclaration::new(property.clone(), rendered_value).with_important(important)]
            }
        }
        UtilityDefinition::Flex { .. } => {
            ensure_no_modifier(utility.modifier(), family)?;
            if utility.is_negative() {
                return Err(UtilityError::new(
                    UtilityErrorKind::UnsupportedNegative,
                    family,
                    value_text,
                ));
            }
            if let Some(value) = effective_value {
                let value = raw_value(value, family)?;
                resolved_value = Some(ResolvedValue::RawCss(value.clone()));
                vec![CssDeclaration::new("flex", value).with_important(important)]
            } else {
                resolved_value = Some(ResolvedValue::Keyword("flex".to_owned()));
                vec![CssDeclaration::new("display", "flex").with_important(important)]
            }
        }
        UtilityDefinition::Composite { declarations, .. } => {
            ensure_no_modifier(utility.modifier(), family)?;
            if utility.is_negative() {
                return Err(UtilityError::new(
                    UtilityErrorKind::UnsupportedNegative,
                    family,
                    value_text,
                ));
            }
            if value_text.is_some() && !exact_name_match {
                return Err(UtilityError::new(
                    UtilityErrorKind::UnexpectedValue,
                    family,
                    value_text,
                ));
            }
            declarations
                .iter()
                .map(|(property, value)| {
                    if !safe_property(property) || unsafe_css_fragment(value) {
                        return Err(UtilityError::new(
                            UtilityErrorKind::InvalidDeclaration,
                            family,
                            Some(value),
                        ));
                    }
                    Ok(declaration_with_dependencies(property.clone(), value.clone(), important))
                })
                .collect::<Result<Vec<_>, _>>()?
        }
        UtilityDefinition::Ring { offset, inset, .. } => {
            if utility.is_negative() {
                return Err(UtilityError::new(
                    UtilityErrorKind::UnsupportedNegative,
                    family,
                    value_text,
                ));
            }
            let Some(value) = effective_value else {
                if *offset {
                    return Err(UtilityError::new(UtilityErrorKind::MissingValue, family, None));
                }
                ensure_no_modifier(utility.modifier(), family)?;
                resolved_value =
                    Some(ResolvedValue::Length(if *inset { "1px" } else { "3px" }.to_owned()));
                return Ok(ResolvedUtility {
                    selector: escape_class_selector(candidate.raw()),
                    declarations: ring_declarations(
                        if *inset { "--tw-inset-ring-width" } else { "--tw-ring-width" },
                        if *inset { "1px" } else { "3px" },
                        important,
                    ),
                    order: definition.order(),
                    value: resolved_value,
                    modifier: None,
                });
            };
            let is_width = ring_value_is_width(value, theme);
            if is_width {
                ensure_no_modifier(utility.modifier(), family)?;
                let width = ring_width_value(value, family)?;
                resolved_value = Some(ResolvedValue::Length(width.clone()));
                let property = if *inset {
                    "--tw-inset-ring-width"
                } else if *offset {
                    "--tw-ring-offset-width"
                } else {
                    "--tw-ring-width"
                };
                ring_declarations(property, &width, important)
            } else {
                let color = color_value(value, theme, family, ColorKind::Border)?;
                let color = if let Some(modifier) = utility.modifier() {
                    let (alpha, typed_modifier) = color_modifier(modifier, family)?;
                    resolved_modifier = Some(typed_modifier);
                    format!("color-mix(in srgb, {color} {alpha}, transparent)")
                } else {
                    color
                };
                resolved_value = Some(ResolvedValue::Color(color.clone()));
                let property = if *inset {
                    "--tw-inset-ring-color"
                } else if *offset {
                    "--tw-ring-offset-color"
                } else {
                    "--tw-ring-color"
                };
                ring_declarations(property, &color, important)
            }
        }
        UtilityDefinition::Transform { operation, .. } => {
            ensure_no_modifier(utility.modifier(), family)?;
            let value = required_value(effective_value, family)?;
            let value = transform_operation_value(*operation, value, theme, family)?;
            let values = transform_component_values(*operation, &value, family)?;
            let values = values
                .into_iter()
                .map(|value| if utility.is_negative() { negate(value) } else { value })
                .collect::<Vec<_>>();
            resolved_value = Some(if operation.is_scale() {
                ResolvedValue::Number(value.clone())
            } else {
                ResolvedValue::RawCss(value.clone())
            });
            let mut declarations = operation
                .variables()
                .iter()
                .zip(values)
                .map(|(property, value)| {
                    CssDeclaration::new(*property, value).with_important(important)
                })
                .collect::<Vec<_>>();
            declarations.push(declaration_with_dependencies(
                "transform",
                transform_composition(),
                important,
            ));
            declarations
        }
        UtilityDefinition::Spacing { margin, edge, .. } => {
            ensure_no_modifier(utility.modifier(), family)?;
            let value = required_value(effective_value, family)?;
            let value = if *margin
                && matches!(value, ValueAst::Named("auto"))
                && theme.spacing("auto").is_none()
            {
                "auto".to_owned()
            } else {
                spacing_value(value, theme, family)?
            };
            let value = if utility.is_negative() { negate(value) } else { value };
            resolved_value = Some(ResolvedValue::Length(value.clone()));
            spacing_declarations(*margin, *edge, value, important)
        }
        UtilityDefinition::Reverse { variable, .. } => {
            ensure_no_modifier(utility.modifier(), family)?;
            if utility.is_negative() || (effective_value.is_some() && !exact_name_match) {
                return Err(if utility.is_negative() {
                    UtilityError::new(UtilityErrorKind::UnsupportedNegative, family, value_text)
                } else {
                    UtilityError::new(UtilityErrorKind::UnexpectedValue, family, value_text)
                });
            }
            vec![CssDeclaration::new(variable.clone(), "1").with_important(important)]
        }
        UtilityDefinition::Gap { edge, .. } => {
            ensure_no_modifier(utility.modifier(), family)?;
            if utility.is_negative() {
                return Err(UtilityError::new(
                    UtilityErrorKind::UnsupportedNegative,
                    family,
                    value_text,
                ));
            }
            let value = required_value(effective_value, family)?;
            let value = spacing_value(value, theme, family)?;
            resolved_value = Some(ResolvedValue::Length(value.clone()));
            gap_declarations(*edge, value, important)
        }
        UtilityDefinition::Size { dimension, .. } => {
            ensure_no_modifier(utility.modifier(), family)?;
            if utility.is_negative() {
                return Err(UtilityError::new(
                    UtilityErrorKind::UnsupportedNegative,
                    family,
                    value_text,
                ));
            }
            let value = required_value(effective_value, family)?;
            let value = size_value(value, theme, *dimension, family)?;
            resolved_value = Some(ResolvedValue::Length(value.clone()));
            vec![CssDeclaration::new(dimension.property(), value).with_important(important)]
        }
        UtilityDefinition::Color { kind, .. } => {
            if utility.is_negative() {
                return Err(UtilityError::new(
                    UtilityErrorKind::UnsupportedNegative,
                    family,
                    value_text,
                ));
            }
            if *kind == ColorKind::Border && effective_value.is_none() {
                ensure_no_modifier(utility.modifier(), family)?;
                resolved_value = Some(ResolvedValue::Length("1px".to_owned()));
                return Ok(ResolvedUtility {
                    selector: escape_class_selector(candidate.raw()),
                    declarations: vec![
                        CssDeclaration::new("border-width", "1px").with_important(important)
                    ],
                    order: definition.order(),
                    value: resolved_value,
                    modifier: None,
                });
            }
            if *kind == ColorKind::Border
                && effective_value.is_some_and(|value| {
                    matches!(value, ValueAst::Named(name) if name == "0" || name.parse::<u16>().is_ok())
                })
            {
                ensure_no_modifier(utility.modifier(), family)?;
                let value = border_width_value(required_value(effective_value, family)?, family)?;
                resolved_value = Some(ResolvedValue::Length(value.clone()));
                return Ok(ResolvedUtility {
                    selector: escape_class_selector(candidate.raw()),
                    declarations: vec![
                        CssDeclaration::new("border-width", value).with_important(important),
                    ],
                    order: definition.order(),
                    value: resolved_value,
                    modifier: None,
                });
            }
            if *kind == ColorKind::Border
                && effective_value.is_some_and(|value| value.type_hint() == Some("length"))
            {
                ensure_no_modifier(utility.modifier(), family)?;
                let value = border_width_value(required_value(effective_value, family)?, family)?;
                resolved_value = Some(ResolvedValue::Length(value.clone()));
                return Ok(ResolvedUtility {
                    selector: escape_class_selector(candidate.raw()),
                    declarations: vec![
                        CssDeclaration::new("border-width", value).with_important(important)
                    ],
                    order: definition.order(),
                    value: resolved_value,
                    modifier: None,
                });
            }
            let value = required_value(effective_value, family)?;
            if let Some(hint) = value.type_hint() {
                if *kind == ColorKind::Background && hint == "image" {
                    ensure_no_modifier(utility.modifier(), family)?;
                    let image = match value {
                        ValueAst::CustomProperty { name, .. } => custom_property_reference(name),
                        _ => safe_arbitrary(value.content(), family)?,
                    };
                    resolved_value = Some(ResolvedValue::RawCss(image.clone()));
                    return Ok(ResolvedUtility {
                        selector: escape_class_selector(candidate.raw()),
                        declarations: vec![declaration_with_dependencies(
                            "background-image",
                            image,
                            important,
                        )],
                        order: definition.order(),
                        value: resolved_value,
                        modifier: None,
                    });
                }
                if !((hint == "color")
                    || (*kind == ColorKind::Text && matches!(hint, "length" | "number")))
                {
                    return Err(UtilityError::new(
                        UtilityErrorKind::InvalidValue,
                        family,
                        Some(hint),
                    ));
                }
            }
            if *kind == ColorKind::Background
                && value.type_hint().is_none()
                && matches!(value, ValueAst::Arbitrary { .. })
            {
                let image = safe_arbitrary(value.content(), family)?;
                if is_background_image_value(&image) {
                    ensure_no_modifier(utility.modifier(), family)?;
                    resolved_value = Some(ResolvedValue::RawCss(image.clone()));
                    return Ok(ResolvedUtility {
                        selector: escape_class_selector(candidate.raw()),
                        declarations: vec![declaration_with_dependencies(
                            "background-image",
                            image,
                            important,
                        )],
                        order: definition.order(),
                        value: resolved_value,
                        modifier: None,
                    });
                }
            }
            if *kind == ColorKind::Text
                && value.type_hint().is_some_and(|hint| matches!(hint, "length" | "number"))
            {
                ensure_no_modifier(utility.modifier(), family)?;
                let value = size_value(value, theme, Dimension::Width, family)?;
                resolved_value = Some(ResolvedValue::Length(value.clone()));
                return Ok(ResolvedUtility {
                    selector: escape_class_selector(candidate.raw()),
                    declarations: vec![
                        CssDeclaration::new("font-size", value).with_important(important)
                    ],
                    order: definition.order(),
                    value: resolved_value,
                    modifier: None,
                });
            }
            let value = color_value(value, theme, family, *kind)?;
            resolved_value = Some(ResolvedValue::Color(value.clone()));
            let value = if let Some(modifier) = utility.modifier() {
                let (css_modifier, typed_modifier) = color_modifier(modifier, family)?;
                resolved_modifier = Some(typed_modifier);
                format!("color-mix(in srgb, {value} {css_modifier}, transparent)")
            } else {
                value
            };
            vec![CssDeclaration::new(kind.property(), value).with_important(important)]
        }
        UtilityDefinition::Radius { .. } => {
            ensure_no_modifier(utility.modifier(), family)?;
            if utility.is_negative() {
                return Err(UtilityError::new(
                    UtilityErrorKind::UnsupportedNegative,
                    family,
                    value_text,
                ));
            }
            let value = match effective_value {
                Some(value) => radius_value(value, theme, family)?,
                None => theme
                    .radius("DEFAULT")
                    .map(|value| validated_theme_value(value, family))
                    .transpose()?
                    .ok_or_else(|| {
                        UtilityError::new(UtilityErrorKind::UnknownThemeValue, family, value_text)
                    })?,
            };
            resolved_value = Some(ResolvedValue::Length(value.clone()));
            vec![CssDeclaration::new("border-radius", value).with_important(important)]
        }
        UtilityDefinition::AlignItems { .. } => {
            ensure_no_modifier(utility.modifier(), family)?;
            let value = named_choice(
                effective_value,
                family,
                &["start", "end", "center", "baseline", "stretch"],
            )?;
            resolved_value = Some(ResolvedValue::Keyword(value.clone()));
            vec![CssDeclaration::new("align-items", value.clone()).with_important(important)]
        }
        UtilityDefinition::JustifyContent { .. } => {
            ensure_no_modifier(utility.modifier(), family)?;
            let value = named_choice(
                effective_value,
                family,
                &["normal", "start", "end", "center", "between", "around", "evenly", "stretch"],
            )?;
            let value = match value.as_str() {
                "between" => "space-between",
                "around" => "space-around",
                "evenly" => "space-evenly",
                _ => value.as_str(),
            };
            resolved_value = Some(ResolvedValue::Keyword(value.to_owned()));
            vec![CssDeclaration::new("justify-content", value.to_owned()).with_important(important)]
        }
        UtilityDefinition::GridColumns { .. } => {
            ensure_no_modifier(utility.modifier(), family)?;
            if utility.is_negative() {
                return Err(UtilityError::new(
                    UtilityErrorKind::UnsupportedNegative,
                    family,
                    value_text,
                ));
            }
            let value = required_value(effective_value, family)?;
            let value = grid_columns_value(value, family)?;
            resolved_value = Some(ResolvedValue::RawCss(value.clone()));
            vec![CssDeclaration::new("grid-template-columns", value).with_important(important)]
        }
        UtilityDefinition::BorderWidth { edge, .. } => {
            if utility.is_negative() {
                return Err(UtilityError::new(
                    UtilityErrorKind::UnsupportedNegative,
                    family,
                    value_text,
                ));
            }
            let Some(value) = effective_value else {
                ensure_no_modifier(utility.modifier(), family)?;
                resolved_value = Some(ResolvedValue::Length("1px".to_owned()));
                return Ok(ResolvedUtility {
                    selector: escape_class_selector(candidate.raw()),
                    declarations: border_side_declarations(*edge, "width", "1px", important),
                    order: definition.order(),
                    value: resolved_value,
                    modifier: None,
                });
            };
            if let Some(style) = border_style_value(value) {
                ensure_no_modifier(utility.modifier(), family)?;
                resolved_order = 161;
                resolved_value = Some(ResolvedValue::Keyword(style.to_owned()));
                border_side_declarations(*edge, "style", style, important)
            } else if border_value_is_width(value) {
                ensure_no_modifier(utility.modifier(), family)?;
                let value = border_width_value(value, family)?;
                resolved_value = Some(ResolvedValue::Length(value.clone()));
                border_side_declarations(*edge, "width", &value, important)
            } else {
                let color = color_value(value, theme, family, ColorKind::Border)?;
                let color = if let Some(modifier) = utility.modifier() {
                    let (alpha, typed_modifier) = color_modifier(modifier, family)?;
                    resolved_modifier = Some(typed_modifier);
                    format!("color-mix(in srgb, {color} {alpha}, transparent)")
                } else {
                    color
                };
                resolved_value = Some(ResolvedValue::Color(color.clone()));
                border_side_declarations(*edge, "color", &color, important)
            }
        }
        UtilityDefinition::RadiusEdge { edge, .. } => {
            ensure_no_modifier(utility.modifier(), family)?;
            if utility.is_negative() {
                return Err(UtilityError::new(
                    UtilityErrorKind::UnsupportedNegative,
                    family,
                    value_text,
                ));
            }
            let legacy_value = if matches!(edge, SpacingEdge::Start | SpacingEdge::End) {
                legacy_logical_radius_key(family, effective_value)
                    .and_then(|key| theme.radius(&key))
            } else {
                None
            };
            if let Some(value) = legacy_value {
                resolved_order = 50;
                let value = validated_theme_value(value, family)?;
                resolved_value = Some(ResolvedValue::Length(value.clone()));
                vec![CssDeclaration::new("border-radius", value).with_important(important)]
            } else {
                let value = directional_radius_value(effective_value, theme, family, value_text)?;
                resolved_value = Some(ResolvedValue::Length(value.clone()));
                radius_declarations(*edge, value, important)
            }
        }
        UtilityDefinition::Space { edge, .. } => {
            if utility.modifier().is_some() {
                return Err(UtilityError::new(
                    UtilityErrorKind::UnsupportedModifier,
                    family,
                    utility.modifier().map(ValueAst::content),
                ));
            }
            let value = required_value(effective_value, family)?;
            let value = spacing_value(value, theme, family)?;
            let value = if utility.is_negative() { negate(value) } else { value };
            resolved_value = Some(ResolvedValue::Length(value.clone()));
            let variable = if *edge == SpacingEdge::X {
                "--tw-space-x-reverse"
            } else {
                "--tw-space-y-reverse"
            };
            let mut declarations = Vec::new();
            if calc_multiplicable(&value) {
                let (before, after) = if *edge == SpacingEdge::X {
                    ("margin-right", "margin-left")
                } else {
                    ("margin-bottom", "margin-top")
                };
                declarations.push(
                    CssDeclaration::new(before, format!("calc({value} * var({variable}, 0))"))
                        .with_important(important),
                );
                declarations.push(
                    CssDeclaration::new(
                        after,
                        format!("calc({value} * calc(1 - var({variable}, 0)))"),
                    )
                    .with_important(important),
                );
            } else {
                declarations.push(
                    CssDeclaration::new(
                        if *edge == SpacingEdge::X { "margin-right" } else { "margin-bottom" },
                        "0",
                    )
                    .with_important(important),
                );
                declarations.push(
                    CssDeclaration::new(
                        if *edge == SpacingEdge::X { "margin-left" } else { "margin-top" },
                        value,
                    )
                    .with_important(important),
                );
            }
            declarations
        }
        UtilityDefinition::Divide { edge, .. } => {
            ensure_no_modifier(utility.modifier(), family)?;
            if utility.is_negative() {
                return Err(UtilityError::new(
                    UtilityErrorKind::UnsupportedNegative,
                    family,
                    value_text,
                ));
            }
            let value = utility
                .value()
                .map(|value| border_width_value(value, family))
                .transpose()?
                .unwrap_or_else(|| "1px".to_owned());
            resolved_value = Some(ResolvedValue::Length(value.clone()));
            let variable = if *edge == SpacingEdge::X {
                "--tw-divide-x-reverse"
            } else {
                "--tw-divide-y-reverse"
            };
            let mut declarations = Vec::new();
            if calc_multiplicable(&value) {
                let (before, after) = if *edge == SpacingEdge::X {
                    ("border-right-width", "border-left-width")
                } else {
                    ("border-bottom-width", "border-top-width")
                };
                declarations.push(
                    CssDeclaration::new(before, format!("calc({value} * var({variable}, 0))"))
                        .with_important(important),
                );
                declarations.push(
                    CssDeclaration::new(
                        after,
                        format!("calc({value} * calc(1 - var({variable}, 0)))"),
                    )
                    .with_important(important),
                );
            } else {
                declarations.push(
                    CssDeclaration::new(
                        if *edge == SpacingEdge::X {
                            "border-right-width"
                        } else {
                            "border-bottom-width"
                        },
                        "0",
                    )
                    .with_important(important),
                );
                declarations.push(
                    CssDeclaration::new(
                        if *edge == SpacingEdge::X {
                            "border-left-width"
                        } else {
                            "border-top-width"
                        },
                        value,
                    )
                    .with_important(important),
                );
            }
            declarations
        }
        UtilityDefinition::DivideStyleColor { .. } => {
            if utility.is_negative() {
                return Err(UtilityError::new(
                    UtilityErrorKind::UnsupportedNegative,
                    family,
                    value_text,
                ));
            }
            let value = required_value(effective_value, family)?;
            if let ValueAst::Named(name) = value {
                if matches!(name, "solid" | "dashed" | "dotted" | "double" | "hidden" | "none") {
                    ensure_no_modifier(utility.modifier(), family)?;
                    resolved_value = Some(ResolvedValue::RawCss(name.to_owned()));
                    vec![CssDeclaration::new("border-style", name).with_important(important)]
                } else {
                    let color = if matches!(name, "current" | "transparent" | "inherit") {
                        if name == "current" {
                            "currentColor".to_owned()
                        } else {
                            name.to_owned()
                        }
                    } else {
                        color_value(value, theme, family, ColorKind::Border)?
                    };
                    resolved_value = Some(ResolvedValue::Color(color.clone()));
                    let color = if let Some(modifier) = utility.modifier() {
                        let (css_modifier, typed_modifier) = color_modifier(modifier, family)?;
                        resolved_modifier = Some(typed_modifier);
                        format!("color-mix(in srgb, {color} {css_modifier}, transparent)")
                    } else {
                        color
                    };
                    vec![CssDeclaration::new("border-color", color).with_important(important)]
                }
            } else {
                let color = color_value(value, theme, family, ColorKind::Border)?;
                resolved_value = Some(ResolvedValue::Color(color.clone()));
                let color = if let Some(modifier) = utility.modifier() {
                    let (css_modifier, typed_modifier) = color_modifier(modifier, family)?;
                    resolved_modifier = Some(typed_modifier);
                    format!("color-mix(in srgb, {color} {css_modifier}, transparent)")
                } else {
                    color
                };
                vec![CssDeclaration::new("border-color", color).with_important(important)]
            }
        }
        UtilityDefinition::SizeBoth { .. } => {
            ensure_no_modifier(utility.modifier(), family)?;
            if utility.is_negative() {
                return Err(UtilityError::new(
                    UtilityErrorKind::UnsupportedNegative,
                    family,
                    value_text,
                ));
            }
            let value = required_value(effective_value, family)?;
            let value = size_value(value, theme, Dimension::Width, family)?;
            resolved_value = Some(ResolvedValue::Length(value.clone()));
            vec![
                CssDeclaration::new("width", value.clone()).with_important(important),
                CssDeclaration::new("height", value).with_important(important),
            ]
        }
        UtilityDefinition::GridSpan { row, .. } => {
            ensure_no_modifier(utility.modifier(), family)?;
            if utility.is_negative() {
                return Err(UtilityError::new(
                    UtilityErrorKind::UnsupportedNegative,
                    family,
                    value_text,
                ));
            }
            let value = required_value(effective_value, family)?;
            let ValueAst::Named(value) = value else {
                return Err(UtilityError::new(UtilityErrorKind::InvalidValue, family, value_text));
            };
            if value != "full" && value.parse::<u16>().is_err() {
                return Err(UtilityError::new(UtilityErrorKind::InvalidValue, family, Some(value)));
            }
            let property = if *row { "grid-row" } else { "grid-column" };
            let rendered = if value == "full" {
                "1 / -1".to_owned()
            } else {
                format!("span {value} / span {value}")
            };
            resolved_value = Some(if value == "full" {
                ResolvedValue::Keyword(value.to_owned())
            } else {
                ResolvedValue::Integer(value.to_owned())
            });
            vec![CssDeclaration::new(property, rendered).with_important(important)]
        }
        UtilityDefinition::GridLine { row, start, .. } => {
            ensure_no_modifier(utility.modifier(), family)?;
            if utility.is_negative() {
                return Err(UtilityError::new(
                    UtilityErrorKind::UnsupportedNegative,
                    family,
                    value_text,
                ));
            }
            let value = required_value(effective_value, family)?;
            let value = match value {
                ValueAst::Named(value) => value.to_owned(),
                ValueAst::Arbitrary { content, .. } | ValueAst::TypedArbitrary { content, .. } => {
                    safe_arbitrary(content, family)?
                }
                ValueAst::CustomProperty { name, .. } => custom_property_reference(name),
                ValueAst::Fraction { numerator, .. } => numerator.to_owned(),
            };
            let property = if *row {
                if *start {
                    "grid-row-start"
                } else {
                    "grid-row-end"
                }
            } else if *start {
                "grid-column-start"
            } else {
                "grid-column-end"
            };
            resolved_value = Some(ResolvedValue::Integer(value.clone()));
            vec![CssDeclaration::new(property, value).with_important(important)]
        }
        UtilityDefinition::LineClamp { .. } => {
            ensure_no_modifier(utility.modifier(), family)?;
            if utility.is_negative() {
                return Err(UtilityError::new(
                    UtilityErrorKind::UnsupportedNegative,
                    family,
                    value_text,
                ));
            }
            let value = required_value(effective_value, family)?;
            let value = match value {
                ValueAst::Named(value) => value.to_owned(),
                ValueAst::Arbitrary { content, .. } | ValueAst::TypedArbitrary { content, .. } => {
                    decode_arbitrary(content).map_err(|_| {
                        UtilityError::new(UtilityErrorKind::InvalidValue, family, Some(content))
                    })?
                }
                ValueAst::CustomProperty { name, .. } => custom_property_reference(name),
                ValueAst::Fraction { numerator, .. } => {
                    return Err(UtilityError::new(
                        UtilityErrorKind::InvalidValue,
                        family,
                        Some(numerator),
                    ));
                }
            };
            if unsafe_css_fragment(&value) {
                return Err(UtilityError::new(
                    UtilityErrorKind::InvalidValue,
                    family,
                    Some(&value),
                ));
            }
            let declarations = if value == "none" {
                vec![
                    ("overflow", "visible"),
                    ("display", "block"),
                    ("-webkit-box-orient", "horizontal"),
                    ("-webkit-line-clamp", "none"),
                ]
            } else {
                if !is_css_function_value(&value) && value.parse::<u16>().is_err() {
                    return Err(UtilityError::new(
                        UtilityErrorKind::InvalidValue,
                        family,
                        Some(&value),
                    ));
                }
                vec![
                    ("overflow", "hidden"),
                    ("display", "-webkit-box"),
                    ("-webkit-box-orient", "vertical"),
                    ("-webkit-line-clamp", value.as_str()),
                ]
            };
            resolved_value = Some(ResolvedValue::Integer(value.clone()));
            declarations
                .into_iter()
                .map(|(property, value)| {
                    CssDeclaration::new(property, value).with_important(important)
                })
                .collect()
        }
        UtilityDefinition::Filter { kind, backdrop, .. } => {
            ensure_no_modifier(utility.modifier(), family)?;
            if utility.is_negative() && !matches!(kind, FilterKind::HueRotate) {
                return Err(UtilityError::new(
                    UtilityErrorKind::UnsupportedNegative,
                    family,
                    value_text,
                ));
            }
            let value = filter_function_value(effective_value, *kind, family)?;
            let value = if utility.is_negative() { negate(value) } else { value };
            let function = format!("{}({value})", kind.function_name());
            let property = if *backdrop { "backdrop-filter" } else { "filter" };
            resolved_value = Some(ResolvedValue::RawCss(function.clone()));
            vec![
                CssDeclaration::new(kind.variable_name(*backdrop), function)
                    .with_important(important),
                declaration_with_dependencies(property, filter_composition(*backdrop), important),
            ]
        }
        UtilityDefinition::DropShadow { .. } => {
            ensure_no_modifier(utility.modifier(), family)?;
            if utility.is_negative() {
                return Err(UtilityError::new(
                    UtilityErrorKind::UnsupportedNegative,
                    family,
                    value_text,
                ));
            }
            let value = match effective_value {
                Some(ValueAst::Named(key)) => {
                    theme.token("drop-shadow", key).map(str::to_owned).ok_or_else(|| {
                        UtilityError::new(UtilityErrorKind::UnknownThemeValue, family, Some(key))
                    })?
                }
                Some(ValueAst::Arbitrary { content, .. })
                | Some(ValueAst::TypedArbitrary { content, .. }) => {
                    safe_arbitrary(content, family)?
                }
                Some(ValueAst::CustomProperty { name, .. }) => custom_property_reference(name),
                Some(ValueAst::Fraction { numerator, .. }) => {
                    return Err(UtilityError::new(
                        UtilityErrorKind::InvalidValue,
                        family,
                        Some(numerator),
                    ));
                }
                None => {
                    theme.token("drop-shadow", "DEFAULT").map(str::to_owned).ok_or_else(|| {
                        UtilityError::new(UtilityErrorKind::UnknownThemeValue, family, None)
                    })?
                }
            };
            let value = validated_theme_value(&value, family)?;
            let value = drop_shadow_function_value(&value);
            resolved_value = Some(ResolvedValue::RawCss(value.clone()));
            vec![
                CssDeclaration::new("--tw-drop-shadow", value).with_important(important),
                declaration_with_dependencies("filter", filter_composition(false), important),
            ]
        }
        UtilityDefinition::Mask { kind, .. } => {
            if utility.is_negative()
                && !matches!(kind, MaskKind::LinearPosition | MaskKind::ConicPosition)
            {
                return Err(UtilityError::new(
                    UtilityErrorKind::UnsupportedNegative,
                    family,
                    value_text,
                ));
            }
            let value = required_value(effective_value, family)?;
            let pairs = mask_value_pairs(
                *kind,
                value,
                utility.modifier(),
                utility.is_negative(),
                theme,
                family,
            )?;
            resolved_value = Some(ResolvedValue::RawCss(
                pairs.last().map(|(_, value)| value.clone()).unwrap_or_default(),
            ));
            pairs
                .into_iter()
                .map(|(property, value)| {
                    CssDeclaration::new(property, value).with_important(important)
                })
                .collect()
        }
        UtilityDefinition::ObjectPosition { .. } => {
            ensure_no_modifier(utility.modifier(), family)?;
            if utility.is_negative() || !has_explicit_object_position_value(effective_value) {
                return Err(if utility.is_negative() {
                    UtilityError::new(UtilityErrorKind::UnsupportedNegative, family, value_text)
                } else {
                    UtilityError::new(UtilityErrorKind::UnknownUtility, family, None)
                });
            }
            let value = raw_value(required_value(effective_value, family)?, family)?;
            resolved_value = Some(ResolvedValue::RawCss(value.clone()));
            vec![CssDeclaration::new("object-position", value).with_important(important)]
        }
        UtilityDefinition::Match { declarations, namespace, required, negative, .. } => {
            ensure_no_modifier(utility.modifier(), family)?;
            if utility.is_negative() && !negative {
                return Err(UtilityError::new(
                    UtilityErrorKind::UnsupportedNegative,
                    family,
                    value_text,
                ));
            }
            let value = if *required {
                required_value(effective_value, family)?
            } else if let Some(value) = effective_value {
                value
            } else if namespace_has_theme_defaults(namespace) {
                ValueAst::Named("DEFAULT")
            } else {
                return Err(UtilityError::new(UtilityErrorKind::MissingValue, family, None));
            };
            let mut value = resolve_namespace_value(value, theme, namespace, family)?;
            if utility.is_negative() {
                value = negate(value);
            }
            resolved_value = Some(resolved_value_for_namespace(value.clone(), namespace));
            declarations
                .iter()
                .map(|(property, template)| {
                    if !safe_property(property) {
                        return Err(UtilityError::new(
                            UtilityErrorKind::InvalidDeclaration,
                            family,
                            Some(template),
                        ));
                    }
                    let rendered = template.replace("{{value}}", &value);
                    if rendered.contains("{{")
                        || rendered.contains("}}")
                        || unsafe_css_fragment(&rendered)
                    {
                        return Err(UtilityError::new(
                            UtilityErrorKind::InvalidDeclaration,
                            family,
                            Some(&rendered),
                        ));
                    }
                    Ok(declaration_with_dependencies(property.clone(), rendered, important))
                })
                .collect::<Result<Vec<_>, _>>()?
        }
        UtilityDefinition::Functional { property, namespace, required, negative, .. } => {
            if utility.is_negative() && !negative {
                return Err(UtilityError::new(
                    UtilityErrorKind::UnsupportedNegative,
                    family,
                    value_text,
                ));
            }
            if family == "bg-blend" && property == "background-blend-mode" {
                if let Some(ValueAst::Named(key)) = effective_value {
                    if !is_blend_mode(key) && !is_css_wide_keyword(key) {
                        let color_key = format!("blend-{key}");
                        if let Some(color) = theme.color(&color_key) {
                            let mut color = validated_theme_value(color, family)?;
                            resolved_value = Some(ResolvedValue::Color(color.clone()));
                            if let Some(modifier) = utility.modifier() {
                                let (css_modifier, typed_modifier) =
                                    color_modifier(modifier, family)?;
                                resolved_modifier = Some(typed_modifier);
                                color = format!(
                                    "color-mix(in srgb, {color} {css_modifier}, transparent)"
                                );
                            }
                            return Ok(ResolvedUtility {
                                selector: escape_class_selector(candidate.raw()),
                                declarations: vec![CssDeclaration::new("background-color", color)
                                    .with_important(important)],
                                order: registry
                                    .get("bg")
                                    .map(UtilityDefinition::order)
                                    .unwrap_or(40),
                                value: resolved_value,
                                modifier: resolved_modifier,
                            });
                        }
                    }
                }
            }
            if matches!(family, "bg-linear" | "bg-radial" | "bg-conic") {
                ensure_no_modifier(utility.modifier(), family)?;
                let image =
                    gradient_image_value(family, effective_value, utility.is_negative(), family)?;
                resolved_value = Some(ResolvedValue::RawCss(image.clone()));
                return Ok(ResolvedUtility {
                    selector: escape_class_selector(candidate.raw()),
                    declarations: gradient_context_declarations(image)
                        .into_iter()
                        .map(|(property, value)| {
                            CssDeclaration::new(property, value).with_important(important)
                        })
                        .collect(),
                    order: definition.order(),
                    value: resolved_value,
                    modifier: resolved_modifier,
                });
            }
            if matches!(family, "filter" | "backdrop-filter") {
                ensure_no_modifier(utility.modifier(), family)?;
                if utility.is_negative() {
                    return Err(UtilityError::new(
                        UtilityErrorKind::UnsupportedNegative,
                        family,
                        value_text,
                    ));
                }
                let backdrop = family == "backdrop-filter";
                let (value, declarations) = if let Some(value) = effective_value {
                    let value = raw_value(value, family)?;
                    (
                        value.clone(),
                        vec![CssDeclaration::new(property.clone(), value).with_important(important)],
                    )
                } else {
                    let value = filter_composition(backdrop);
                    (
                        value.to_owned(),
                        vec![declaration_with_dependencies(property.clone(), value, important)],
                    )
                };
                resolved_value = Some(ResolvedValue::RawCss(value));
                return Ok(ResolvedUtility {
                    selector: escape_class_selector(candidate.raw()),
                    declarations,
                    order: definition.order(),
                    value: resolved_value,
                    modifier: resolved_modifier,
                });
            }
            if matches!(family, "from" | "via" | "to") {
                let value = required_value(effective_value, family)?;
                if let Some(position) = gradient_stop_position(value, family)? {
                    ensure_no_modifier(utility.modifier(), family)?;
                    resolved_value = Some(ResolvedValue::RawCss(position.clone()));
                    return Ok(ResolvedUtility {
                        selector: escape_class_selector(candidate.raw()),
                        declarations: vec![CssDeclaration::new(
                            format!("--tw-gradient-{family}-position"),
                            position,
                        )
                        .with_important(important)],
                        order: definition.order(),
                        value: resolved_value,
                        modifier: resolved_modifier,
                    });
                }
                let base_color = resolve_namespace_value(value, theme, namespace, family)?;
                let mut color = base_color.clone();
                if let Some(modifier) = utility.modifier() {
                    let (css_modifier, typed_modifier) = color_modifier(modifier, family)?;
                    resolved_modifier = Some(typed_modifier);
                    color = format!("color-mix(in srgb, {color} {css_modifier}, transparent)");
                }
                let transparent = format!("color-mix(in srgb, {base_color} 0%, transparent)");
                let declarations = match family {
                    "from" => vec![
                        CssDeclaration::new("--tw-gradient-from", color.clone())
                            .with_important(important),
                        CssDeclaration::new(
                            "--tw-gradient-stops",
                            format!(
                                "var(--tw-gradient-via-stops, var(--tw-gradient-from) var(--tw-gradient-from-position, 0%), var(--tw-gradient-to, {transparent}) var(--tw-gradient-to-position, 100%))"
                            ),
                        )
                        .with_important(important),
                    ],
                    "via" => vec![
                        CssDeclaration::new("--tw-gradient-via", color.clone())
                            .with_important(important),
                        CssDeclaration::new(
                            "--tw-gradient-via-stops",
                            format!(
                                "var(--tw-gradient-from, transparent) var(--tw-gradient-from-position, 0%), var(--tw-gradient-via) var(--tw-gradient-via-position, 50%), var(--tw-gradient-to, {transparent}) var(--tw-gradient-to-position, 100%)"
                            ),
                        )
                        .with_important(important),
                        CssDeclaration::new(
                            "--tw-gradient-stops",
                            "var(--tw-gradient-via-stops)",
                        )
                        .with_important(important),
                    ],
                    "to" => vec![CssDeclaration::new("--tw-gradient-to", color.clone())
                        .with_important(important)],
                    _ => unreachable!("caller only dispatches gradient stop families"),
                };
                resolved_value = Some(ResolvedValue::Color(color));
                return Ok(ResolvedUtility {
                    selector: escape_class_selector(candidate.raw()),
                    declarations,
                    order: definition.order(),
                    value: resolved_value,
                    modifier: resolved_modifier,
                });
            }
            if family == "inset-shadow" && property == "box-shadow" {
                if let Some(value) = effective_value {
                    if let Some(color) =
                        box_shadow_color_value(value, theme, family, "inset-shadow")?
                    {
                        let mut color = color;
                        resolved_value = Some(ResolvedValue::Color(color.clone()));
                        if let Some(modifier) = utility.modifier() {
                            let (css_modifier, typed_modifier) = color_modifier(modifier, family)?;
                            resolved_modifier = Some(typed_modifier);
                            color =
                                format!("color-mix(in srgb, {color} {css_modifier}, transparent)");
                        }
                        return Ok(ResolvedUtility {
                            selector: escape_class_selector(candidate.raw()),
                            declarations: vec![
                                CssDeclaration::new("--tw-inset-shadow-color", color)
                                    .with_important(important),
                                CssDeclaration::new(
                                    "--tw-inset-shadow",
                                    "var(--tw-inset-shadow-colored)",
                                )
                                .with_important(important),
                            ],
                            order: 182,
                            value: resolved_value,
                            modifier: resolved_modifier,
                        });
                    }
                }
                let mut rendered_value = match effective_value {
                    Some(value) => shadow_value_in_namespace(value, theme, family, "inset-shadow")?,
                    None => validated_theme_value(
                        theme.token("inset-shadow", "DEFAULT").ok_or_else(|| {
                            UtilityError::new(UtilityErrorKind::MissingValue, family, None)
                        })?,
                        family,
                    )?,
                };
                rendered_value = inset_shadow_layers(&rendered_value);
                if unsafe_css_fragment(&rendered_value) {
                    return Err(UtilityError::new(
                        UtilityErrorKind::InvalidDeclaration,
                        family,
                        Some(&rendered_value),
                    ));
                }
                if let Some(modifier) = utility.modifier() {
                    let (shadow, typed_modifier) =
                        shadow_modifier(&rendered_value, modifier, family)?;
                    rendered_value = shadow;
                    resolved_modifier = Some(typed_modifier);
                }
                resolved_value = Some(ResolvedValue::RawCss(rendered_value.clone()));
                let shadow = if is_none_shadow(&rendered_value) {
                    "0 0 #0000".to_owned()
                } else {
                    rendered_value
                };
                let (fallback_shadow, colored_shadow) =
                    shadow_color_custom_properties(&shadow, "--tw-inset-shadow-color")
                        .unwrap_or_else(|| (shadow.clone(), shadow.clone()));
                let shadow = if candidate.variants().is_empty() { shadow } else { fallback_shadow };
                return Ok(ResolvedUtility {
                    selector: escape_class_selector(candidate.raw()),
                    declarations: vec![
                        CssDeclaration::new("--tw-inset-shadow", shadow).with_important(important),
                        CssDeclaration::new("--tw-inset-shadow-colored", colored_shadow)
                            .with_important(important),
                        declaration_with_dependencies("box-shadow", ring_composition(), important),
                    ],
                    order: definition.order(),
                    value: resolved_value,
                    modifier: resolved_modifier,
                });
            }
            if family == "text-shadow" && property == "text-shadow" {
                if let Some(value) = effective_value {
                    let color = match value {
                        ValueAst::Named(key) if theme.token("text-shadow", key).is_none() => theme
                            .color(key)
                            .or_else(|| theme.color(&format!("shadow-{key}")))
                            .map(|color| validated_theme_value(color, family))
                            .transpose()?,
                        ValueAst::TypedArbitrary { hint: "color", content, .. } => {
                            Some(safe_arbitrary(content, family)?)
                        }
                        ValueAst::CustomProperty { hint: Some("color"), name, .. } => {
                            Some(custom_property_reference(name))
                        }
                        _ => None,
                    };
                    if let Some(color) = color {
                        let mut color = color;
                        resolved_value = Some(ResolvedValue::Color(color.clone()));
                        if let Some(modifier) = utility.modifier() {
                            let (css_modifier, typed_modifier) = color_modifier(modifier, family)?;
                            resolved_modifier = Some(typed_modifier);
                            color =
                                format!("color-mix(in srgb, {color} {css_modifier}, transparent)");
                        }
                        return Ok(ResolvedUtility {
                            selector: escape_class_selector(candidate.raw()),
                            declarations: vec![
                                CssDeclaration::new("--tw-text-shadow-color", color)
                                    .with_important(important),
                                CssDeclaration::new(
                                    "--tw-text-shadow",
                                    "var(--tw-text-shadow-colored)",
                                )
                                .with_important(important),
                            ],
                            order: 189,
                            value: resolved_value,
                            modifier: resolved_modifier,
                        });
                    }
                }
                let mut rendered_value = match effective_value {
                    Some(value) => shadow_value_in_namespace(value, theme, family, "text-shadow")?,
                    None => validated_theme_value(
                        theme.token("text-shadow", "DEFAULT").ok_or_else(|| {
                            UtilityError::new(UtilityErrorKind::MissingValue, family, None)
                        })?,
                        family,
                    )?,
                };
                if unsafe_css_fragment(&rendered_value) {
                    return Err(UtilityError::new(
                        UtilityErrorKind::InvalidDeclaration,
                        family,
                        Some(&rendered_value),
                    ));
                }
                if let Some(modifier) = utility.modifier() {
                    let (shadow, typed_modifier) =
                        shadow_modifier(&rendered_value, modifier, family)?;
                    rendered_value = shadow;
                    resolved_modifier = Some(typed_modifier);
                }
                resolved_value = Some(ResolvedValue::RawCss(rendered_value.clone()));
                let shadow = if is_none_shadow(&rendered_value) {
                    "0 0 #0000".to_owned()
                } else {
                    rendered_value
                };
                let (fallback_shadow, colored_shadow) =
                    shadow_color_custom_properties(&shadow, "--tw-text-shadow-color")
                        .unwrap_or_else(|| (shadow.clone(), shadow.clone()));
                let shadow = if candidate.variants().is_empty() { shadow } else { fallback_shadow };
                return Ok(ResolvedUtility {
                    selector: escape_class_selector(candidate.raw()),
                    declarations: vec![
                        CssDeclaration::new("--tw-text-shadow", shadow).with_important(important),
                        CssDeclaration::new("--tw-text-shadow-colored", colored_shadow)
                            .with_important(important),
                        CssDeclaration::new("text-shadow", "var(--tw-text-shadow,0 0 #0000)")
                            .with_important(important),
                    ],
                    order: definition.order(),
                    value: resolved_value,
                    modifier: resolved_modifier,
                });
            }
            ensure_no_modifier(utility.modifier(), family)?;
            let has_explicit_value = effective_value.is_some();
            let value = if *required {
                required_value(effective_value, family)?
            } else if let Some(value) = effective_value {
                value
            } else if namespace_has_theme_defaults(namespace) {
                ValueAst::Named("DEFAULT")
            } else if family == "mask-repeat" {
                ValueAst::Named("repeat")
            } else if family == "text-wrap" {
                ValueAst::Named("wrap")
            } else if matches!(family, "grow" | "shrink") {
                ValueAst::Named("1")
            } else if family == "content" {
                return Err(UtilityError::new(UtilityErrorKind::UnknownUtility, family, None));
            } else {
                return Err(UtilityError::new(UtilityErrorKind::MissingValue, family, None));
            };
            if property == "mask-image" {
                if let ValueAst::Named(key) = value {
                    if key != "none" && !is_css_wide_keyword(key) {
                        return Err(UtilityError::new(
                            UtilityErrorKind::InvalidValue,
                            family,
                            Some(key),
                        ));
                    }
                }
            }
            let zoom_bare_numeric = family == "zoom"
                && matches!(value, ValueAst::Named(key) if key.parse::<f64>().is_ok());
            let mut value = match resolve_namespace_value(value, theme, namespace, family) {
                Ok(value) => value,
                Err(_) if !has_explicit_value => {
                    return Err(UtilityError::new(UtilityErrorKind::MissingValue, family, None));
                }
                Err(error) => return Err(error),
            };
            if zoom_bare_numeric {
                value = format!("{value}%");
            }
            if family == "zoom"
                && !zoom_bare_numeric
                && !value.ends_with('%')
                && value.parse::<f64>().is_err()
                && !is_css_function_value(&value)
            {
                return Err(UtilityError::new(
                    UtilityErrorKind::InvalidValue,
                    family,
                    Some(&value),
                ));
            }
            if utility.is_negative() {
                value = negate(value);
            }
            if property == "perspective" && !valid_perspective_value(&value) {
                return Err(UtilityError::new(
                    UtilityErrorKind::InvalidValue,
                    family,
                    Some(&value),
                ));
            }
            if property == "container-name" && !valid_container_name(&value) {
                return Err(UtilityError::new(
                    UtilityErrorKind::InvalidValue,
                    family,
                    Some(&value),
                ));
            }
            resolved_value = Some(resolved_value_for_namespace(value.clone(), namespace));
            let mask_image_css_wide_value =
                (property == "mask-image" && is_css_wide_keyword(&value)).then(|| value.clone());
            let mask_image_overrides_composition =
                property == "mask-image" && mask_image_css_wide_value.is_none();
            let declaration =
                CssDeclaration::new(property.clone(), value).with_important(important);
            if let Some(css_wide_value) = mask_image_css_wide_value {
                vec![
                    declaration,
                    CssDeclaration::new("mask-composite", css_wide_value).with_important(important),
                ]
            } else if mask_image_overrides_composition {
                vec![
                    declaration,
                    CssDeclaration::new(
                        "--tw-mask-composite-layers",
                        "var(--tw-mask-composite,add)",
                    )
                    .with_important(important),
                ]
            } else {
                vec![declaration]
            }
        }
    };

    let escaped_selector = escape_class_selector(candidate.raw());
    let selector = match definition {
        UtilityDefinition::Space { .. } => {
            format!("{escaped_selector} > :not(:last-child) ~ *")
        }
        UtilityDefinition::Divide { .. } | UtilityDefinition::DivideStyleColor { .. } => {
            format!("{escaped_selector} > :not(:last-child) ~ *")
        }
        UtilityDefinition::Reverse { .. } => {
            format!("{escaped_selector} > :not(:last-child) ~ *")
        }
        _ => escaped_selector,
    };
    Ok(ResolvedUtility {
        selector,
        declarations,
        order: resolved_order,
        value: resolved_value,
        modifier: resolved_modifier,
    })
}

fn mask_base_pairs() -> Vec<(String, String)> {
    vec![
        (
            "mask-image".to_owned(),
            "var(--tw-mask-linear,linear-gradient(transparent,transparent)), var(--tw-mask-radial,linear-gradient(transparent,transparent)), var(--tw-mask-conic,linear-gradient(transparent,transparent)), var(--tw-mask-left,linear-gradient(transparent,transparent)), var(--tw-mask-right,linear-gradient(transparent,transparent)), var(--tw-mask-bottom,linear-gradient(transparent,transparent)), var(--tw-mask-top,linear-gradient(transparent,transparent))".to_owned(),
        ),
        (
            "mask-composite".to_owned(),
            "var(--tw-mask-composite-layers)".to_owned(),
        ),
        (
            "--tw-mask-composite-layers".to_owned(),
            "var(--tw-mask-linear-composite,add), var(--tw-mask-radial-composite,add), var(--tw-mask-conic-composite,add), var(--tw-mask-left-composite,add), var(--tw-mask-right-composite,add), var(--tw-mask-bottom-composite,add), var(--tw-mask-top-composite,add)".to_owned(),
        ),
    ]
}

fn mask_activation_pair(name: &str) -> (String, String) {
    (format!("--tw-mask-{name}-composite"), "var(--tw-mask-composite,intersect)".to_owned())
}

fn mask_angle_value(
    value: ValueAst<'_>,
    negative: bool,
    family: &str,
) -> Result<String, UtilityError> {
    let value = match value {
        ValueAst::CustomProperty { name, .. } => custom_property_reference(name),
        ValueAst::Arbitrary { content, .. } | ValueAst::TypedArbitrary { content, .. } => {
            safe_arbitrary(content, family)?
        }
        ValueAst::Named(number) if number.parse::<f64>().is_ok() => {
            if number == "0" {
                "0deg".to_owned()
            } else if number == "1" {
                "1deg".to_owned()
            } else {
                format!("calc(1deg * {number})")
            }
        }
        ValueAst::Named(value) => {
            return Err(UtilityError::new(UtilityErrorKind::InvalidValue, family, Some(value)))
        }
        ValueAst::Fraction { numerator, .. } => {
            return Err(UtilityError::new(UtilityErrorKind::InvalidValue, family, Some(numerator)))
        }
    };
    Ok(if negative { negate(value) } else { value })
}

fn mask_position_value(
    value: ValueAst<'_>,
    theme: &Theme,
    family: &str,
) -> Result<String, UtilityError> {
    if let ValueAst::Named(key) = value {
        if key.strip_suffix('%').is_some_and(|number| number.parse::<f64>().is_ok()) {
            return Ok(key.to_owned());
        }
    }
    spacing_value(value, theme, family)
}

fn mask_stop_is_color(value: ValueAst<'_>, theme: &Theme) -> bool {
    if value.type_hint() == Some("color") {
        return true;
    }
    if matches!(value.type_hint(), Some("length" | "percentage" | "number")) {
        return false;
    }
    match value {
        ValueAst::Named(key) => {
            theme.color(key).is_some()
                || matches!(key, "current" | "currentcolor" | "transparent" | "inherit")
        }
        ValueAst::Arbitrary { content, .. } | ValueAst::TypedArbitrary { content, .. } => {
            let lower = content.to_ascii_lowercase();
            lower.starts_with('#')
                || lower.starts_with("rgb")
                || lower.starts_with("hsl")
                || lower.starts_with("oklch")
                || lower.starts_with("oklab")
                || lower.starts_with("color-mix")
                || lower.starts_with("light-dark")
                || lower
                    .bytes()
                    .all(|byte| byte.is_ascii_alphabetic() || matches!(byte, b'-' | b' '))
        }
        ValueAst::CustomProperty { .. } | ValueAst::Fraction { .. } => false,
    }
}

fn mask_stop_value(
    value: ValueAst<'_>,
    modifier: Option<ValueAst<'_>>,
    theme: &Theme,
    family: &str,
) -> Result<(String, bool), UtilityError> {
    if mask_stop_is_color(value, theme) {
        let mut color = match value {
            ValueAst::Named(key)
                if matches!(key, "current" | "currentcolor" | "transparent" | "inherit")
                    && theme.color(key).is_none() =>
            {
                if key == "currentcolor" {
                    "currentcolor".to_owned()
                } else {
                    key.to_owned()
                }
            }
            _ => color_value(value, theme, family, ColorKind::Background)?,
        };
        if let Some(modifier) = modifier {
            let (alpha, _) = color_modifier(modifier, family)?;
            color = format!("color-mix(in srgb, {color} {alpha}, transparent)");
        }
        Ok((color, true))
    } else {
        ensure_no_modifier(modifier, family)?;
        Ok((mask_position_value(value, theme, family)?, false))
    }
}

fn mask_radial_raw_value(value: ValueAst<'_>, family: &str) -> Result<String, UtilityError> {
    match value {
        ValueAst::CustomProperty { name, .. } => Ok(custom_property_reference(name)),
        ValueAst::Arbitrary { content, .. } | ValueAst::TypedArbitrary { content, .. } => {
            safe_arbitrary(content, family)
        }
        ValueAst::Named(key) => validated_theme_value(key, family),
        ValueAst::Fraction { numerator, .. } => {
            Err(UtilityError::new(UtilityErrorKind::InvalidValue, family, Some(numerator)))
        }
    }
}

fn mask_stop_declarations(
    gradient: MaskGradient,
    stop: MaskStop,
    value: String,
    color: bool,
) -> Vec<(String, String)> {
    let name = gradient.name();
    let component = if color { "color" } else { "position" };
    let stops = match gradient {
        MaskGradient::Linear => {
            "var(--tw-mask-linear-position,0deg), var(--tw-mask-linear-from-color,black) var(--tw-mask-linear-from-position,0%), var(--tw-mask-linear-to-color,transparent) var(--tw-mask-linear-to-position,100%)"
        }
        MaskGradient::Radial => {
            "var(--tw-mask-radial-shape, ) var(--tw-mask-radial-size,farthest-corner) at var(--tw-mask-radial-position,center), var(--tw-mask-radial-from-color,black) var(--tw-mask-radial-from-position,0%), var(--tw-mask-radial-to-color,transparent) var(--tw-mask-radial-to-position,100%)"
        }
        MaskGradient::Conic => {
            "from var(--tw-mask-conic-position,0deg), var(--tw-mask-conic-from-color,black) var(--tw-mask-conic-from-position,0%), var(--tw-mask-conic-to-color,transparent) var(--tw-mask-conic-to-position,100%)"
        }
    };
    let mut pairs = mask_base_pairs();
    pairs.push((format!("--tw-mask-{name}-stops"), stops.to_owned()));
    pairs.push((
        format!("--tw-mask-{name}"),
        format!("{name}-gradient(var(--tw-mask-{name}-stops))"),
    ));
    pairs.push(mask_activation_pair(name));
    pairs.push((format!("--tw-mask-{name}-{}-{component}", stop.name()), value));
    pairs
}

fn mask_value_pairs(
    kind: MaskKind,
    value: ValueAst<'_>,
    modifier: Option<ValueAst<'_>>,
    negative: bool,
    theme: &Theme,
    family: &str,
) -> Result<Vec<(String, String)>, UtilityError> {
    match kind {
        MaskKind::LinearPosition => {
            ensure_no_modifier(modifier, family)?;
            let angle = mask_angle_value(value, negative, family)?;
            let mut pairs = mask_base_pairs();
            pairs.push((
                "--tw-mask-linear".to_owned(),
                "linear-gradient(var(--tw-mask-linear-stops,var(--tw-mask-linear-position,0deg), black 0%, transparent 100%))"
                    .to_owned(),
            ));
            pairs.push(mask_activation_pair("linear"));
            pairs.push(("--tw-mask-linear-position".to_owned(), angle));
            Ok(pairs)
        }
        MaskKind::RadialSize => {
            ensure_no_modifier(modifier, family)?;
            let size = mask_radial_raw_value(value, family)?;
            let mut pairs = mask_base_pairs();
            pairs.push((
                "--tw-mask-radial".to_owned(),
                "radial-gradient(var(--tw-mask-radial-stops,var(--tw-mask-radial-size,farthest-corner), black 0%, transparent 100%))".to_owned(),
            ));
            pairs.push(mask_activation_pair("radial"));
            pairs.push(("--tw-mask-radial-size".to_owned(), size));
            Ok(pairs)
        }
        MaskKind::RadialPosition => {
            ensure_no_modifier(modifier, family)?;
            Ok(vec![(
                "--tw-mask-radial-position".to_owned(),
                mask_radial_raw_value(value, family)?,
            )])
        }
        MaskKind::ConicPosition => {
            ensure_no_modifier(modifier, family)?;
            let angle = mask_angle_value(value, negative, family)?;
            let mut pairs = mask_base_pairs();
            pairs.push((
                "--tw-mask-conic".to_owned(),
                "conic-gradient(var(--tw-mask-conic-stops,from var(--tw-mask-conic-position,0deg), black 0%, transparent 100%))"
                    .to_owned(),
            ));
            pairs.push(mask_activation_pair("conic"));
            pairs.push(("--tw-mask-conic-position".to_owned(), angle));
            Ok(pairs)
        }
        MaskKind::GradientStop { gradient, stop } => {
            let (stop_value, color) = mask_stop_value(value, modifier, theme, family)?;
            Ok(mask_stop_declarations(gradient, stop, stop_value, color))
        }
        MaskKind::EdgeStop { edges, stop } => {
            let (stop_value, color) = mask_stop_value(value, modifier, theme, family)?;
            let component = if color { "color" } else { "position" };
            let mut pairs = mask_base_pairs();
            for edge in edges {
                pairs.push(mask_activation_pair(edge));
                pairs.push((
                    format!("--tw-mask-{edge}"),
                    format!(
                        "linear-gradient(to {edge}, var(--tw-mask-{edge}-from-color,black) var(--tw-mask-{edge}-from-position,0%), var(--tw-mask-{edge}-to-color,transparent) var(--tw-mask-{edge}-to-position,100%))"
                    ),
                ));
                pairs.push((
                    format!("--tw-mask-{edge}-{}-{component}", stop.name()),
                    stop_value.clone(),
                ));
            }
            Ok(pairs)
        }
    }
}

fn is_css_wide_keyword(value: &str) -> bool {
    ["inherit", "initial", "revert", "revert-layer", "unset"]
        .into_iter()
        .any(|keyword| value.trim().eq_ignore_ascii_case(keyword))
}

fn is_reverting_keyword(value: &str) -> bool {
    value.trim().eq_ignore_ascii_case("revert") || value.trim().eq_ignore_ascii_case("revert-layer")
}

fn is_blend_mode(value: &str) -> bool {
    matches!(
        value.to_ascii_lowercase().as_str(),
        "normal"
            | "multiply"
            | "screen"
            | "overlay"
            | "darken"
            | "lighten"
            | "color-dodge"
            | "color-burn"
            | "hard-light"
            | "soft-light"
            | "difference"
            | "exclusion"
            | "hue"
            | "saturation"
            | "color"
            | "luminosity"
    )
}

fn is_none_shadow(value: &str) -> bool {
    value.trim().eq_ignore_ascii_case("none")
}

fn ring_composition() -> &'static str {
    "var(--tw-ring-inset,) 0 0 0 var(--tw-ring-offset-width,0px) var(--tw-ring-offset-color,#fff), var(--tw-ring-inset,) 0 0 0 calc(var(--tw-ring-offset-width,0px) + var(--tw-ring-width,0px)) var(--tw-ring-color,rgb(59 130 246 / 0.5)), inset 0 0 0 var(--tw-inset-ring-width,0px) var(--tw-inset-ring-color,currentColor), var(--tw-inset-shadow,0 0 #0000), var(--tw-shadow,0 0 #0000)"
}

fn ring_declarations(property: &str, value: &str, important: bool) -> Vec<CssDeclaration> {
    vec![
        CssDeclaration::new(property, value).with_important(important),
        declaration_with_dependencies("box-shadow", ring_composition(), important),
    ]
}

fn ring_value_is_width(value: ValueAst<'_>, theme: &Theme) -> bool {
    match value {
        ValueAst::Named(key) => key.parse::<f64>().is_ok() && theme.color(key).is_none(),
        ValueAst::Arbitrary { content, .. } => {
            safe_arbitrary(content, "ring").is_ok_and(|value| valid_length_value(&value, true))
        }
        ValueAst::TypedArbitrary { hint, .. } => hint == "length",
        ValueAst::CustomProperty { hint, .. } => hint != Some("color"),
        ValueAst::Fraction { .. } => false,
    }
}

fn ring_width_value(value: ValueAst<'_>, family: &str) -> Result<String, UtilityError> {
    match value {
        ValueAst::Named(key) => {
            let numeric = key
                .parse::<f64>()
                .ok()
                .filter(|value| value.is_finite() && *value >= 0.0)
                .ok_or_else(|| {
                    UtilityError::new(UtilityErrorKind::InvalidValue, family, Some(key))
                })?;
            Ok(format!("{}px", css_number(numeric)))
        }
        ValueAst::Arbitrary { content, .. } | ValueAst::TypedArbitrary { content, .. } => {
            let value = safe_arbitrary(content, family)?;
            if valid_length_value(&value, true) {
                Ok(if value == "0" { "0px".to_owned() } else { value })
            } else {
                Err(UtilityError::new(UtilityErrorKind::InvalidValue, family, Some(content)))
            }
        }
        ValueAst::CustomProperty { name, .. } => Ok(custom_property_reference(name)),
        ValueAst::Fraction { numerator, .. } => {
            Err(UtilityError::new(UtilityErrorKind::InvalidValue, family, Some(numerator)))
        }
    }
}

fn contain_composition() -> &'static str {
    "var(--tw-contain-size, ) var(--tw-contain-layout, ) var(--tw-contain-paint, ) var(--tw-contain-style, )"
}

fn transform_composition() -> &'static str {
    "translate3d(var(--tw-translate-x,0), var(--tw-translate-y,0), var(--tw-translate-z,0)) rotateX(var(--tw-rotate-x,0deg)) rotateY(var(--tw-rotate-y,0deg)) rotateZ(var(--tw-rotate-z,0deg)) skewX(var(--tw-skew-x,0deg)) skewY(var(--tw-skew-y,0deg)) scale3d(var(--tw-scale-x,1), var(--tw-scale-y,1), var(--tw-scale-z,1))"
}

fn transform_operation_value(
    operation: TransformOperation,
    value: ValueAst<'_>,
    theme: &Theme,
    family: &str,
) -> Result<String, UtilityError> {
    if operation.is_angle() {
        transform_angle_value(value, family)
    } else if operation.is_scale() {
        transform_scale_value(value, family)
    } else {
        if operation == TransformOperation::TranslateZ && matches!(value, ValueAst::Fraction { .. })
        {
            return Err(UtilityError::new(
                UtilityErrorKind::InvalidValue,
                family,
                value_text(value),
            ));
        }
        if matches!(
            operation,
            TransformOperation::Translate
                | TransformOperation::TranslateX
                | TransformOperation::TranslateY
        ) && matches!(value, ValueAst::Named("full"))
        {
            return Ok("100%".to_owned());
        }
        let resolved = spacing_value(value, theme, family)?;
        if operation == TransformOperation::TranslateZ && contains_percentage_outside_var(&resolved)
        {
            return Err(UtilityError::new(UtilityErrorKind::InvalidValue, family, Some(&resolved)));
        }
        Ok(resolved)
    }
}

fn contains_percentage_outside_var(value: &str) -> bool {
    let bytes = value.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' {
            return true;
        }
        if index + 4 <= bytes.len() && bytes[index..index + 4].eq_ignore_ascii_case(b"var(") {
            index = skip_balanced_css_block(bytes, index + 3);
        } else {
            index += 1;
        }
    }
    false
}

fn skip_balanced_css_block(bytes: &[u8], open: usize) -> usize {
    let mut depth = 0_i32;
    let mut quote = None;
    let mut escaped = false;
    let mut index = open;
    while index < bytes.len() {
        let byte = bytes[index];
        if escaped {
            escaped = false;
        } else if byte == b'\\' {
            escaped = true;
        } else if let Some(active_quote) = quote {
            if byte == active_quote {
                quote = None;
            }
        } else {
            match byte {
                b'\'' | b'"' => quote = Some(byte),
                b'(' | b'[' => depth += 1,
                b')' | b']' => {
                    depth -= 1;
                    if depth == 0 {
                        return index + 1;
                    }
                }
                _ => {}
            }
        }
        index += 1;
    }
    bytes.len()
}

fn transform_component_values(
    operation: TransformOperation,
    value: &str,
    family: &str,
) -> Result<Vec<String>, UtilityError> {
    let components = split_css_components(value);
    let variable_count = operation.variables().len();
    if components.len() == 1 {
        return Ok(vec![components[0].to_owned(); variable_count]);
    }
    if components.len() == 2
        && variable_count == 2
        && matches!(operation, TransformOperation::Translate | TransformOperation::Scale)
    {
        return Ok(components.iter().map(|component| (*component).to_owned()).collect());
    }
    Err(UtilityError::new(UtilityErrorKind::InvalidValue, family, Some(value)))
}

fn split_css_components(value: &str) -> Vec<&str> {
    let mut components = Vec::new();
    let mut start = None;
    let mut depth = 0_i32;
    let mut quote = None;
    let mut escaped = false;
    for (index, character) in value.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if character == '\\' {
            escaped = true;
            continue;
        }
        if let Some(active_quote) = quote {
            if character == active_quote {
                quote = None;
            }
            continue;
        }
        match character {
            '\'' | '"' => quote = Some(character),
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.saturating_sub(1),
            _ if character.is_whitespace() && depth == 0 => {
                if let Some(start_index) = start.take() {
                    components.push(&value[start_index..index]);
                }
                continue;
            }
            _ => {}
        }
        if start.is_none() && !character.is_whitespace() {
            start = Some(index);
        }
    }
    if let Some(start_index) = start {
        components.push(&value[start_index..]);
    }
    components
}

fn box_shadow_color_value(
    value: ValueAst<'_>,
    theme: &Theme,
    family: &str,
    namespace: &str,
) -> Result<Option<String>, UtilityError> {
    match value {
        ValueAst::Named(key) if theme.token(namespace, key).is_none() => {
            theme.color(key).map(|color| validated_theme_value(color, family)).transpose()
        }
        ValueAst::TypedArbitrary { hint: "color", content, .. } => {
            safe_arbitrary(content, family).map(Some)
        }
        ValueAst::CustomProperty { hint: Some("color"), name, .. } => {
            Ok(Some(custom_property_reference(name)))
        }
        _ => Ok(None),
    }
}

fn shadow_color_custom_properties(shadow: &str, color_variable: &str) -> Option<(String, String)> {
    let layers = top_level_comma_parts(shadow);
    let mut fallback_layers = Vec::with_capacity(layers.len());
    let mut colored_layers = Vec::with_capacity(layers.len());
    let mut replaced = false;
    for layer in layers {
        let trimmed = layer.trim();
        let mut fallback = String::with_capacity(trimmed.len() + 32);
        let mut colored = String::with_capacity(trimmed.len() + 24);
        let mut cursor = 0;
        let mut layer_replaced = false;
        while let Some((start, end)) = next_shadow_color(trimmed, cursor) {
            fallback.push_str(&trimmed[cursor..start]);
            fallback.push_str("var(");
            fallback.push_str(color_variable);
            fallback.push_str(", ");
            fallback.push_str(&trimmed[start..end]);
            fallback.push(')');
            colored.push_str(&trimmed[cursor..start]);
            colored.push_str("var(");
            colored.push_str(color_variable);
            colored.push(')');
            cursor = end;
            layer_replaced = true;
            replaced = true;
        }
        fallback.push_str(&trimmed[cursor..]);
        colored.push_str(&trimmed[cursor..]);
        let whole_custom_property = trimmed.starts_with("var(")
            && matching_parenthesis(trimmed, 4).is_some_and(|close| close + 1 == trimmed.len());
        if !layer_replaced
            && !trimmed.is_empty()
            && !is_none_shadow(trimmed)
            && !whole_custom_property
        {
            fallback.push_str(" var(");
            fallback.push_str(color_variable);
            fallback.push_str(", currentColor)");
            colored.push_str(" var(");
            colored.push_str(color_variable);
            colored.push(')');
            replaced = true;
        }
        fallback_layers.push(fallback);
        colored_layers.push(colored);
    }
    if !replaced {
        return None;
    }
    Some((fallback_layers.join(","), colored_layers.join(",")))
}

fn next_shadow_color(shadow: &str, cursor: usize) -> Option<(usize, usize)> {
    let bytes = shadow.as_bytes();
    let mut index = cursor;
    let mut parentheses = 0_u32;
    let mut quote = None;
    while index < bytes.len() {
        if let Some(active_quote) = quote {
            if bytes[index] == b'\\' {
                index += 2;
                continue;
            }
            if bytes[index] == active_quote {
                quote = None;
            }
            index += 1;
            continue;
        }
        match bytes[index] {
            b'\'' | b'"' => {
                quote = Some(bytes[index]);
                index += 1;
                continue;
            }
            b'\\' => {
                index += 2;
                continue;
            }
            b'(' => parentheses = parentheses.saturating_add(1),
            b')' => parentheses = parentheses.saturating_sub(1),
            b'#' if parentheses == 0 && shadow_color_boundary(shadow, index) => {
                if let Some(end) = hex_shadow_color_end(shadow, index) {
                    return Some((index, end));
                }
            }
            _ if parentheses == 0 => {
                if let Some(end) = rgb_shadow_color_end(shadow, index) {
                    return Some((index, end));
                }
                if bytes[index].is_ascii_alphabetic() && shadow_color_boundary(shadow, index) {
                    let mut end = index + 1;
                    while end < bytes.len()
                        && (bytes[end].is_ascii_alphanumeric() || bytes[end] == b'-')
                    {
                        end += 1;
                    }
                    let ident = &shadow[index..end];
                    if cssparser::color::parse_named_color(ident).is_ok()
                        || ident.eq_ignore_ascii_case("currentcolor")
                    {
                        return Some((index, end));
                    }
                }
            }
            _ => {}
        }
        index += 1;
    }
    None
}

fn shadow_color_boundary(shadow: &str, index: usize) -> bool {
    shadow[..index]
        .chars()
        .next_back()
        .is_none_or(|character| character.is_whitespace() || character == ',')
}

fn hex_shadow_color_end(shadow: &str, start: usize) -> Option<usize> {
    let bytes = shadow.as_bytes();
    let mut end = start + 1;
    while end < bytes.len() && bytes[end].is_ascii_hexdigit() {
        end += 1;
    }
    let digits = end - start - 1;
    if !matches!(digits, 3 | 4 | 6 | 8) {
        return None;
    }
    if end < bytes.len()
        && (bytes[end].is_ascii_alphanumeric() || matches!(bytes[end], b'-' | b'_'))
    {
        return None;
    }
    Some(end)
}

fn rgb_shadow_color_end(shadow: &str, start: usize) -> Option<usize> {
    let tail = shadow.get(start..)?;
    let function_len = if tail.get(..5).is_some_and(|prefix| prefix.eq_ignore_ascii_case("rgba(")) {
        5
    } else if tail.get(..4).is_some_and(|prefix| prefix.eq_ignore_ascii_case("rgb(")) {
        4
    } else {
        return None;
    };
    if start > 0
        && shadow[..start].chars().next_back().is_some_and(|character| {
            character.is_ascii_alphanumeric() || matches!(character, '-' | '_')
        })
    {
        return None;
    }
    matching_parenthesis(shadow, start + function_len).map(|close| close + 1)
}

fn inset_shadow_layers(shadow: &str) -> String {
    let trimmed = shadow.trim();
    if is_none_shadow(trimmed) || is_css_wide_keyword(trimmed) {
        return trimmed.to_owned();
    }
    top_level_comma_parts(trimmed)
        .iter()
        .map(|layer| {
            let layer = layer.trim();
            let lower = layer.to_ascii_lowercase();
            if layer.is_empty()
                || lower.starts_with("inset ")
                || lower == "inset"
                || lower.split_whitespace().last() == Some("inset")
                || (lower.starts_with("var(")
                    && matching_parenthesis(layer, 4).is_some_and(|close| close + 1 == layer.len()))
            {
                layer.to_owned()
            } else {
                format!("inset {layer}")
            }
        })
        .collect::<Vec<_>>()
        .join(",")
}

fn shadow_value(value: ValueAst<'_>, theme: &Theme, family: &str) -> Result<String, UtilityError> {
    shadow_value_in_namespace(value, theme, family, "shadow")
}

fn shadow_value_in_namespace(
    value: ValueAst<'_>,
    theme: &Theme,
    family: &str,
    namespace: &str,
) -> Result<String, UtilityError> {
    match value {
        ValueAst::Named(key) => {
            let value = theme.token(namespace, key).ok_or_else(|| {
                UtilityError::new(UtilityErrorKind::UnknownThemeValue, family, Some(key))
            })?;
            validated_theme_value(value, family)
        }
        ValueAst::Arbitrary { content, .. } | ValueAst::TypedArbitrary { content, .. } => {
            safe_arbitrary(content, family)
        }
        ValueAst::CustomProperty { name, .. } => Ok(custom_property_reference(name)),
        ValueAst::Fraction { numerator, .. } => {
            Err(UtilityError::new(UtilityErrorKind::InvalidValue, family, Some(numerator)))
        }
    }
}

fn is_background_image_value(value: &str) -> bool {
    top_level_comma_parts(value).iter().any(|part| {
        let part = part.trim_start().to_ascii_lowercase();
        part == "none"
            || [
                "url(",
                "image-set(",
                "-webkit-image-set(",
                "linear-gradient(",
                "radial-gradient(",
                "conic-gradient(",
                "repeating-linear-gradient(",
                "repeating-radial-gradient(",
                "repeating-conic-gradient(",
                "cross-fade(",
                "element(",
                "paint(",
            ]
            .iter()
            .any(|prefix| part.starts_with(prefix))
    })
}

fn top_level_comma_parts(value: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut start = 0;
    let mut depth = 0_u32;
    let mut quote = None;
    let mut escaped = false;
    for (index, character) in value.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if character == '\\' {
            escaped = true;
            continue;
        }
        if let Some(active_quote) = quote {
            if character == active_quote {
                quote = None;
            }
            continue;
        }
        match character {
            '\'' | '"' => quote = Some(character),
            '(' | '[' => depth = depth.saturating_add(1),
            ')' | ']' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                parts.push(&value[start..index]);
                start = index + 1;
            }
            _ => {}
        }
    }
    parts.push(&value[start..]);
    parts
}

fn custom_property_reference(name: &str) -> String {
    format!("var({name})")
}

fn value_text(value: ValueAst<'_>) -> Option<&str> {
    match value {
        ValueAst::Named(value) => Some(value),
        ValueAst::Arbitrary { content, .. } | ValueAst::TypedArbitrary { content, .. } => {
            Some(content)
        }
        ValueAst::CustomProperty { raw, .. } => Some(raw),
        ValueAst::Fraction { numerator, .. } => Some(numerator),
    }
}

fn transform_angle_value(value: ValueAst<'_>, family: &str) -> Result<String, UtilityError> {
    match value {
        ValueAst::Named(key) => {
            let numeric =
                key.parse::<f64>().ok().filter(|value| value.is_finite()).ok_or_else(|| {
                    UtilityError::new(UtilityErrorKind::InvalidValue, family, Some(key))
                })?;
            Ok(format!("{}deg", css_number(numeric)))
        }
        ValueAst::Arbitrary { content, .. } | ValueAst::TypedArbitrary { content, .. } => {
            let value = safe_arbitrary(content, family)?;
            if valid_angle_value(&value) {
                Ok(value)
            } else {
                Err(UtilityError::new(UtilityErrorKind::InvalidValue, family, Some(content)))
            }
        }
        ValueAst::CustomProperty { name, .. } => Ok(custom_property_reference(name)),
        ValueAst::Fraction { numerator, .. } => {
            Err(UtilityError::new(UtilityErrorKind::InvalidValue, family, Some(numerator)))
        }
    }
}

fn transform_scale_value(value: ValueAst<'_>, family: &str) -> Result<String, UtilityError> {
    let invalid =
        |content: &str| UtilityError::new(UtilityErrorKind::InvalidValue, family, Some(content));
    match value {
        ValueAst::Named(key) => {
            let numeric = key
                .parse::<f64>()
                .ok()
                .filter(|value| value.is_finite())
                .ok_or_else(|| invalid(key))?;
            Ok(css_number(numeric / 100.0))
        }
        ValueAst::Arbitrary { content, .. } | ValueAst::TypedArbitrary { content, .. } => {
            let value = safe_arbitrary(content, family)?;
            if is_css_function_value(&value) {
                return Ok(value);
            }
            let components = split_css_components(&value);
            if components.is_empty() || components.len() > 2 {
                return Err(invalid(content));
            }
            components
                .iter()
                .map(|component| {
                    if is_css_function_value(component) {
                        return Ok((*component).to_owned());
                    }
                    let numeric = component
                        .strip_suffix('%')
                        .unwrap_or(component)
                        .parse::<f64>()
                        .ok()
                        .filter(|value| value.is_finite())
                        .ok_or_else(|| invalid(content))?;
                    let factor = if component.ends_with('%') { numeric / 100.0 } else { numeric };
                    Ok(css_number(factor))
                })
                .collect::<Result<Vec<_>, _>>()
                .map(|components| components.join(" "))
        }
        ValueAst::CustomProperty { name, .. } => Ok(custom_property_reference(name)),
        ValueAst::Fraction { numerator, denominator } => {
            let percentage = fraction_percentage(numerator, denominator, family)?;
            let numeric = percentage
                .strip_suffix('%')
                .and_then(|value| value.parse::<f64>().ok())
                .filter(|value| value.is_finite())
                .ok_or_else(|| invalid(numerator))?;
            Ok(css_number(numeric / 100.0))
        }
    }
}

fn filter_composition(backdrop: bool) -> &'static str {
    if backdrop {
        "var(--tw-backdrop-blur,) var(--tw-backdrop-brightness,) var(--tw-backdrop-contrast,) var(--tw-backdrop-grayscale,) var(--tw-backdrop-hue-rotate,) var(--tw-backdrop-invert,) var(--tw-backdrop-opacity,) var(--tw-backdrop-saturate,) var(--tw-backdrop-sepia,)"
    } else {
        "var(--tw-blur,) var(--tw-brightness,) var(--tw-contrast,) var(--tw-drop-shadow,) var(--tw-grayscale,) var(--tw-hue-rotate,) var(--tw-invert,) var(--tw-saturate,) var(--tw-sepia,)"
    }
}

fn filter_function_value(
    value: Option<ValueAst<'_>>,
    kind: FilterKind,
    family: &str,
) -> Result<String, UtilityError> {
    let Some(value) = value else {
        return match kind {
            FilterKind::Blur => Ok("8px".to_owned()),
            FilterKind::Grayscale | FilterKind::Invert | FilterKind::Sepia => Ok("100%".to_owned()),
            _ => Err(UtilityError::new(UtilityErrorKind::MissingValue, family, None)),
        };
    };
    match value {
        ValueAst::Named(key) => filter_named_value(kind, key, family),
        ValueAst::Arbitrary { content, .. } | ValueAst::TypedArbitrary { content, .. } => {
            let value = safe_arbitrary(content, family)?;
            if valid_filter_arbitrary_value(kind, &value) {
                Ok(value)
            } else {
                Err(UtilityError::new(UtilityErrorKind::InvalidValue, family, Some(content)))
            }
        }
        ValueAst::CustomProperty { name, .. } => Ok(custom_property_reference(name)),
        ValueAst::Fraction { numerator, .. } => {
            Err(UtilityError::new(UtilityErrorKind::InvalidValue, family, Some(numerator)))
        }
    }
}

fn valid_filter_arbitrary_value(kind: FilterKind, value: &str) -> bool {
    match kind {
        FilterKind::Blur => valid_length_value(value, true),
        FilterKind::HueRotate => valid_angle_value(value),
        _ => valid_number_or_percentage_value(value),
    }
}

fn valid_length_value(value: &str, non_negative: bool) -> bool {
    const UNITS: &[&str] = &[
        "cap", "ch", "em", "ex", "ic", "lh", "rem", "rlh", "vb", "vi", "vh", "vw", "vmin", "vmax",
        "svb", "svi", "svh", "svw", "svmin", "svmax", "lvb", "lvi", "lvh", "lvw", "lvmin", "lvmax",
        "dvb", "dvi", "dvh", "dvw", "dvmin", "dvmax", "px", "cm", "mm", "q", "in", "pc", "pt",
        "cqw", "cqh", "cqi", "cqb", "cqmin", "cqmax",
    ];
    if value == "0" {
        return true;
    }
    numeric_with_unit(&value.to_ascii_lowercase(), UNITS)
        .is_some_and(|numeric| !non_negative || numeric >= 0.0)
        || is_css_function_value(value)
}

fn valid_angle_value(value: &str) -> bool {
    numeric_with_unit(&value.to_ascii_lowercase(), &["deg", "grad", "rad", "turn"]).is_some()
        || is_css_function_value(value)
}

fn valid_number_or_percentage_value(value: &str) -> bool {
    let numeric = value
        .strip_suffix('%')
        .unwrap_or(value)
        .parse::<f64>()
        .ok()
        .filter(|numeric| numeric.is_finite() && *numeric >= 0.0);
    numeric.is_some() || is_css_function_value(value)
}

fn valid_container_name(value: &str) -> bool {
    value == "none"
        || value.split_whitespace().all(|name| {
            !name.is_empty()
                && !matches!(
                    name,
                    "initial" | "inherit" | "unset" | "revert" | "revert-layer" | "default"
                )
                && !name.bytes().next().is_some_and(|byte| byte.is_ascii_digit())
                && name
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
        })
}

fn valid_perspective_value(value: &str) -> bool {
    value == "none" || valid_length_value(value, true)
}

fn numeric_with_unit(value: &str, units: &[&str]) -> Option<f64> {
    units.iter().find_map(|unit| {
        value.strip_suffix(unit).and_then(|numeric| {
            if numeric.is_empty() {
                None
            } else {
                numeric.parse::<f64>().ok().filter(|numeric| numeric.is_finite())
            }
        })
    })
}

fn is_css_function_value(value: &str) -> bool {
    let value = value.to_ascii_lowercase();
    (value.starts_with("var(")
        || value.starts_with("calc(")
        || value.starts_with("min(")
        || value.starts_with("max(")
        || value.starts_with("clamp("))
        && value.ends_with(')')
}

fn filter_named_value(kind: FilterKind, key: &str, family: &str) -> Result<String, UtilityError> {
    let invalid = || UtilityError::new(UtilityErrorKind::InvalidValue, family, Some(key));
    match kind {
        FilterKind::Blur => match key {
            "none" => Ok("0".to_owned()),
            "sm" => Ok("4px".to_owned()),
            "md" => Ok("12px".to_owned()),
            "lg" => Ok("16px".to_owned()),
            "xl" => Ok("24px".to_owned()),
            "2xl" => Ok("40px".to_owned()),
            "3xl" => Ok("64px".to_owned()),
            _ => Err(invalid()),
        },
        FilterKind::Brightness
        | FilterKind::Contrast
        | FilterKind::Opacity
        | FilterKind::Saturate => filter_factor_value(key).ok_or_else(invalid),
        FilterKind::Grayscale | FilterKind::Invert | FilterKind::Sepia => {
            let numeric = key.parse::<f64>().ok().filter(|value| (0.0..=100.0).contains(value));
            numeric.map(|value| format!("{}%", css_number(value))).ok_or_else(invalid)
        }
        FilterKind::HueRotate => key
            .parse::<f64>()
            .ok()
            .filter(|value| value.is_finite())
            .map(|value| format!("{}deg", css_number(value)))
            .ok_or_else(invalid),
    }
}

fn filter_factor_value(key: &str) -> Option<String> {
    let value = key.parse::<f64>().ok().filter(|value| value.is_finite() && *value >= 0.0)?;
    Some(css_number(value / 100.0))
}

fn css_number(value: f64) -> String {
    if value.fract() == 0.0 {
        format!("{value:.0}")
    } else {
        format!("{value}")
    }
}

fn required_value<'source>(
    value: Option<ValueAst<'source>>,
    family: &str,
) -> Result<ValueAst<'source>, UtilityError> {
    value.ok_or_else(|| UtilityError::new(UtilityErrorKind::MissingValue, family, None))
}

fn validate_typed_value(
    value: Option<ValueAst<'_>>,
    definition: &UtilityDefinition,
    family: &str,
) -> Result<(), UtilityError> {
    let Some(hint) = value.and_then(ValueAst::type_hint) else {
        return Ok(());
    };
    let valid = match definition {
        UtilityDefinition::Color { kind: ColorKind::Background, .. } => {
            matches!(hint, "color" | "image")
        }
        UtilityDefinition::Color { kind: ColorKind::Text, .. } => {
            matches!(hint, "color" | "length" | "number")
        }
        UtilityDefinition::Color { kind: ColorKind::Border, .. } => {
            matches!(hint, "color" | "length")
        }
        UtilityDefinition::Spacing { .. }
        | UtilityDefinition::Gap { .. }
        | UtilityDefinition::Space { .. } => matches!(hint, "length" | "percentage"),
        UtilityDefinition::Size { .. } | UtilityDefinition::SizeBoth { .. } => {
            matches!(hint, "length" | "percentage" | "number")
        }
        UtilityDefinition::Radius { .. } | UtilityDefinition::RadiusEdge { .. } => {
            matches!(hint, "length" | "percentage")
        }
        UtilityDefinition::BorderWidth { .. } => matches!(hint, "length" | "number" | "color"),
        UtilityDefinition::Divide { .. } => matches!(hint, "length" | "number"),
        UtilityDefinition::DivideStyleColor { .. } => hint == "color",
        UtilityDefinition::LineClamp { .. } => hint == "number",
        UtilityDefinition::Filter { kind, .. } => match kind {
            FilterKind::Blur => hint == "length",
            FilterKind::HueRotate => hint == "angle",
            _ => matches!(hint, "number" | "percentage"),
        },
        UtilityDefinition::DropShadow { .. } | UtilityDefinition::Flex { .. } => true,
        UtilityDefinition::Transform { operation, .. } => {
            if operation.is_angle() {
                hint == "angle"
            } else if operation.is_scale() {
                matches!(hint, "number" | "percentage")
            } else {
                matches!(hint, "length" | "percentage")
            }
        }
        UtilityDefinition::Ring { .. } => matches!(hint, "length" | "color"),
        UtilityDefinition::ObjectPosition { .. } | UtilityDefinition::Reverse { .. } => true,
        UtilityDefinition::Mask { kind, .. } => match kind {
            MaskKind::LinearPosition | MaskKind::ConicPosition => hint == "angle",
            MaskKind::RadialSize | MaskKind::RadialPosition => true,
            MaskKind::GradientStop { .. } | MaskKind::EdgeStop { .. } => {
                matches!(hint, "color" | "length" | "percentage" | "number")
            }
        },
        UtilityDefinition::Match { namespace, .. } => typed_namespace_accepts(namespace, hint),
        UtilityDefinition::Functional { namespace, .. } => {
            (matches!(family, "from" | "via" | "to") && matches!(hint, "length" | "percentage"))
                || typed_namespace_accepts(namespace, hint)
        }
        UtilityDefinition::Static { .. }
        | UtilityDefinition::Composite { .. }
        | UtilityDefinition::AlignItems { .. }
        | UtilityDefinition::JustifyContent { .. }
        | UtilityDefinition::GridColumns { .. }
        | UtilityDefinition::GridSpan { .. }
        | UtilityDefinition::GridLine { .. } => true,
    };
    if valid {
        Ok(())
    } else {
        Err(UtilityError::new(UtilityErrorKind::InvalidValue, family, Some(hint)))
    }
}

fn typed_namespace_accepts(namespace: &ValueNamespace, hint: &str) -> bool {
    match namespace {
        ValueNamespace::Raw | ValueNamespace::Keyword => true,
        ValueNamespace::Spacing
        | ValueNamespace::Width
        | ValueNamespace::Height
        | ValueNamespace::Radius => matches!(hint, "length" | "percentage" | "number"),
        ValueNamespace::Color => hint == "color",
        ValueNamespace::FontFamily
        | ValueNamespace::Duration
        | ValueNamespace::Ease
        | ValueNamespace::ZIndex => false,
        ValueNamespace::Shadow | ValueNamespace::InsetShadow | ValueNamespace::TextShadow => {
            hint == "color"
        }
        ValueNamespace::FontSize | ValueNamespace::LineHeight => {
            matches!(hint, "length" | "number")
        }
        ValueNamespace::LetterSpacing => hint == "length",
        ValueNamespace::Number => hint == "number",
        ValueNamespace::Length => hint == "length",
        ValueNamespace::PixelLength => matches!(hint, "length" | "number"),
        ValueNamespace::Percentage => hint == "percentage",
        ValueNamespace::Integer => hint == "number",
    }
}

fn ensure_no_modifier(modifier: Option<ValueAst<'_>>, family: &str) -> Result<(), UtilityError> {
    modifier.map_or(Ok(()), |modifier| {
        Err(UtilityError::new(
            UtilityErrorKind::UnsupportedModifier,
            family,
            Some(modifier.content()),
        ))
    })
}

fn numeric_spacing_value(theme: &Theme, key: &str, family: &str) -> Result<String, UtilityError> {
    let base = validated_theme_value(theme.spacing("DEFAULT").unwrap_or("0.25rem"), family)?;
    Ok(format!("calc(var(--spacing, {base}) * {key})"))
}

fn spacing_value(value: ValueAst<'_>, theme: &Theme, family: &str) -> Result<String, UtilityError> {
    match value {
        ValueAst::Arbitrary { content, .. } | ValueAst::TypedArbitrary { content, .. } => {
            safe_arbitrary(content, family)
        }
        ValueAst::CustomProperty { name, .. } => Ok(custom_property_reference(name)),
        ValueAst::Fraction { numerator, denominator } => {
            fraction_percentage(numerator, denominator, family)
        }
        ValueAst::Named(key) => {
            if let Some(value) = theme.spacing(key) {
                validated_theme_value(value, family)
            } else if key.parse::<f64>().is_ok() {
                numeric_spacing_value(theme, key, family)
            } else {
                Err(UtilityError::new(UtilityErrorKind::UnknownThemeValue, family, Some(key)))
            }
        }
    }
}

fn size_value(
    value: ValueAst<'_>,
    theme: &Theme,
    dimension: Dimension,
    family: &str,
) -> Result<String, UtilityError> {
    match value {
        ValueAst::Arbitrary { content, .. } | ValueAst::TypedArbitrary { content, .. } => {
            safe_arbitrary(content, family)
        }
        ValueAst::CustomProperty { name, .. } => Ok(custom_property_reference(name)),
        ValueAst::Fraction { numerator, denominator } => {
            fraction_percentage(numerator, denominator, family)
        }
        ValueAst::Named(key) => {
            let token = match dimension {
                Dimension::Width | Dimension::MinWidth | Dimension::MaxWidth => theme
                    .spacing(key)
                    .or_else(|| {
                        (family == "max-w").then(|| theme.token("max-width", key)).flatten()
                    })
                    .or_else(|| theme.width(key))
                    .or_else(|| {
                        (family == "max-w")
                            .then(|| {
                                key.strip_prefix("screen-").and_then(|key| theme.breakpoint(key))
                            })
                            .flatten()
                    }),
                Dimension::Height | Dimension::MinHeight | Dimension::MaxHeight => {
                    theme.spacing(key).or_else(|| theme.height(key))
                }
            };
            if let Some(token) = token {
                validated_theme_value(token, family)
            } else if key.parse::<f64>().is_ok() {
                numeric_spacing_value(theme, key, family)
            } else {
                Err(UtilityError::new(UtilityErrorKind::UnknownThemeValue, family, Some(key)))
            }
        }
    }
}

fn color_value(
    value: ValueAst<'_>,
    theme: &Theme,
    family: &str,
    _kind: ColorKind,
) -> Result<String, UtilityError> {
    match value {
        ValueAst::Arbitrary { content, .. } | ValueAst::TypedArbitrary { content, .. } => {
            safe_arbitrary(content, family)
        }
        ValueAst::CustomProperty { name, .. } => Ok(custom_property_reference(name)),
        ValueAst::Fraction { numerator, denominator } => {
            fraction_percentage(numerator, denominator, family)
        }
        ValueAst::Named(key) => {
            let value = theme.color(key).ok_or_else(|| {
                UtilityError::new(UtilityErrorKind::UnknownThemeValue, family, Some(key))
            })?;
            validated_theme_value(value, family)
        }
    }
}

fn legacy_logical_radius_key(family: &str, value: Option<ValueAst<'_>>) -> Option<String> {
    let side = family.strip_prefix("rounded-")?;
    if !matches!(side, "s" | "e") {
        return None;
    }
    match value {
        None => Some(side.to_owned()),
        Some(ValueAst::Named(value)) => Some(format!("{side}-{value}")),
        Some(_) => None,
    }
}

fn directional_radius_value(
    value: Option<ValueAst<'_>>,
    theme: &Theme,
    family: &str,
    value_text: Option<&str>,
) -> Result<String, UtilityError> {
    match value {
        Some(value) => radius_value(value, theme, family),
        None => theme
            .radius("DEFAULT")
            .map(|value| validated_theme_value(value, family))
            .transpose()?
            .ok_or_else(|| {
                UtilityError::new(UtilityErrorKind::UnknownThemeValue, family, value_text)
            }),
    }
}

fn radius_value(value: ValueAst<'_>, theme: &Theme, family: &str) -> Result<String, UtilityError> {
    match value {
        ValueAst::Arbitrary { content, .. } | ValueAst::TypedArbitrary { content, .. } => {
            safe_arbitrary(content, family)
        }
        ValueAst::CustomProperty { name, .. } => Ok(custom_property_reference(name)),
        ValueAst::Fraction { numerator, denominator } => {
            fraction_percentage(numerator, denominator, family)
        }
        ValueAst::Named(key) => {
            let value = theme.radius(key).ok_or_else(|| {
                UtilityError::new(UtilityErrorKind::UnknownThemeValue, family, Some(key))
            })?;
            validated_theme_value(value, family)
        }
    }
}

fn named_choice(
    value: Option<ValueAst<'_>>,
    family: &str,
    choices: &[&str],
) -> Result<String, UtilityError> {
    let value = required_value(value, family)?;
    let ValueAst::Named(name) = value else {
        return Err(UtilityError::new(
            UtilityErrorKind::InvalidValue,
            family,
            Some(value.content()),
        ));
    };
    if choices.contains(&name) {
        Ok(name.to_owned())
    } else {
        Err(UtilityError::new(UtilityErrorKind::InvalidValue, family, Some(name)))
    }
}

fn grid_columns_value(value: ValueAst<'_>, family: &str) -> Result<String, UtilityError> {
    match value {
        ValueAst::Arbitrary { content, .. } | ValueAst::TypedArbitrary { content, .. } => {
            safe_arbitrary(content, family)
        }
        ValueAst::CustomProperty { name, .. } => Ok(custom_property_reference(name)),
        ValueAst::Fraction { numerator, denominator: _ } => {
            Err(UtilityError::new(UtilityErrorKind::InvalidValue, family, Some(numerator)))
        }
        ValueAst::Named(columns) if columns.parse::<u16>().is_ok() => {
            Ok(format!("repeat({columns}, minmax(0, 1fr))"))
        }
        ValueAst::Named(columns) => {
            Err(UtilityError::new(UtilityErrorKind::InvalidValue, family, Some(columns)))
        }
    }
}

fn safe_arbitrary(content: &str, family: &str) -> Result<String, UtilityError> {
    if unsafe_css_fragment(content) {
        return Err(UtilityError::new(
            UtilityErrorKind::InvalidArbitraryValue,
            family,
            Some(content),
        ));
    }
    let decoded = decode_arbitrary(content).map_err(|_| {
        UtilityError::new(UtilityErrorKind::InvalidArbitraryValue, family, Some(content))
    })?;
    if unsafe_css_fragment(&decoded) {
        return Err(UtilityError::new(
            UtilityErrorKind::InvalidArbitraryValue,
            family,
            Some(content),
        ));
    }
    Ok(decoded)
}

fn fraction_percentage(
    numerator: &str,
    denominator: &str,
    family: &str,
) -> Result<String, UtilityError> {
    let numerator = numerator.parse::<f64>().ok();
    let denominator = denominator.parse::<f64>().ok();
    let Some((numerator, denominator)) = numerator.zip(denominator) else {
        return Err(UtilityError::new(UtilityErrorKind::InvalidValue, family, Some("fraction")));
    };
    if denominator == 0.0 {
        return Err(UtilityError::new(
            UtilityErrorKind::InvalidValue,
            family,
            Some("fraction with zero denominator"),
        ));
    }
    let percentage = numerator / denominator * 100.0;
    let rendered_number = if percentage.fract() == 0.0 {
        format!("{percentage:.0}")
    } else {
        format!("{percentage:.4}").trim_end_matches('0').trim_end_matches('.').to_owned()
    };
    let rendered = format!("{rendered_number}%");
    Ok(rendered)
}

fn color_modifier(
    modifier: ValueAst<'_>,
    family: &str,
) -> Result<(String, ResolvedValue), UtilityError> {
    let content = match modifier {
        ValueAst::Named(value) => value.to_owned(),
        ValueAst::Arbitrary { content, .. } | ValueAst::TypedArbitrary { content, .. } => {
            decode_arbitrary(content).map_err(|_| {
                UtilityError::new(UtilityErrorKind::InvalidModifier, family, Some(content))
            })?
        }
        ValueAst::CustomProperty { name, .. } => custom_property_reference(name),
        ValueAst::Fraction { numerator, denominator: _ } => {
            return Err(UtilityError::new(
                UtilityErrorKind::InvalidModifier,
                family,
                Some(numerator),
            ))
        }
    };
    if is_css_function_value(&content) {
        if unsafe_css_fragment(&content) {
            return Err(UtilityError::new(
                UtilityErrorKind::InvalidModifier,
                family,
                Some(&content),
            ));
        }
        return Ok((content.clone(), ResolvedValue::RawCss(content)));
    }
    let numeric = content.strip_suffix('%').unwrap_or(&content).parse::<f64>().ok();
    let Some(numeric) = numeric.filter(|value| (0.0..=100.0).contains(value)) else {
        return Err(UtilityError::new(UtilityErrorKind::InvalidModifier, family, Some(&content)));
    };
    let css = if numeric.fract() == 0.0 { format!("{numeric:.0}%") } else { format!("{numeric}%") };
    Ok((css.clone(), ResolvedValue::Percentage(css)))
}

fn namespace_has_theme_defaults(namespace: &ValueNamespace) -> bool {
    matches!(
        namespace,
        ValueNamespace::Spacing
            | ValueNamespace::Color
            | ValueNamespace::Width
            | ValueNamespace::Height
            | ValueNamespace::Radius
            | ValueNamespace::FontFamily
            | ValueNamespace::FontSize
            | ValueNamespace::LineHeight
            | ValueNamespace::LetterSpacing
            | ValueNamespace::Shadow
            | ValueNamespace::TextShadow
            | ValueNamespace::Duration
            | ValueNamespace::Ease
            | ValueNamespace::ZIndex
    )
}

fn resolve_namespace_value(
    value: ValueAst<'_>,
    theme: &Theme,
    namespace: &ValueNamespace,
    family: &str,
) -> Result<String, UtilityError> {
    match namespace {
        ValueNamespace::Spacing => spacing_value(value, theme, family),
        ValueNamespace::Color => color_value(value, theme, family, ColorKind::Text),
        ValueNamespace::Width => size_value(value, theme, Dimension::Width, family),
        ValueNamespace::Height => size_value(value, theme, Dimension::Height, family),
        ValueNamespace::Radius => radius_value(value, theme, family),
        ValueNamespace::FontFamily => named_theme_value(value, theme, "font-family", family),
        ValueNamespace::FontSize => named_theme_value(value, theme, "font-size", family),
        ValueNamespace::LineHeight => line_height_value(value, theme, family),
        ValueNamespace::LetterSpacing => named_theme_value(value, theme, "letter-spacing", family),
        ValueNamespace::Shadow => named_theme_value(value, theme, "shadow", family),
        ValueNamespace::InsetShadow => named_theme_value(value, theme, "inset-shadow", family),
        ValueNamespace::TextShadow => named_theme_value(value, theme, "text-shadow", family),
        ValueNamespace::Duration => named_theme_value(value, theme, "duration", family),
        ValueNamespace::Ease => named_theme_value(value, theme, "ease", family),
        ValueNamespace::ZIndex => match value {
            ValueAst::Named(key) => {
                let value = theme
                    .token("z-index", key)
                    .map(str::to_owned)
                    .or_else(|| key.parse::<i32>().ok().map(|_| key.to_owned()))
                    .ok_or_else(|| {
                        UtilityError::new(UtilityErrorKind::UnknownThemeValue, family, Some(key))
                    })?;
                validated_theme_value(&value, family)
            }
            ValueAst::Arbitrary { content, .. } | ValueAst::TypedArbitrary { content, .. } => {
                safe_arbitrary(content, family)
            }
            ValueAst::CustomProperty { name, .. } => Ok(custom_property_reference(name)),
            ValueAst::Fraction { numerator, .. } => {
                Err(UtilityError::new(UtilityErrorKind::InvalidValue, family, Some(numerator)))
            }
        },
        ValueNamespace::PixelLength => pixel_length_value(value, family),
        ValueNamespace::Number
        | ValueNamespace::Percentage
        | ValueNamespace::Integer
        | ValueNamespace::Length => primitive_value(value, namespace, family),
        ValueNamespace::Raw | ValueNamespace::Keyword => raw_value(value, family),
    }
}

fn line_height_value(
    value: ValueAst<'_>,
    theme: &Theme,
    family: &str,
) -> Result<String, UtilityError> {
    if let ValueAst::Named(key) = value {
        if theme.token("line-height", key).is_none() {
            return spacing_value(value, theme, family);
        }
    }
    named_theme_value(value, theme, "line-height", family)
}

fn named_theme_value(
    value: ValueAst<'_>,
    theme: &Theme,
    namespace: &str,
    family: &str,
) -> Result<String, UtilityError> {
    match value {
        ValueAst::CustomProperty { name, .. } => Ok(custom_property_reference(name)),
        ValueAst::Named(key) => {
            let value = theme.token(namespace, key).map(str::to_owned).ok_or_else(|| {
                UtilityError::new(UtilityErrorKind::UnknownThemeValue, family, Some(key))
            })?;
            validated_theme_value(&value, family)
        }
        ValueAst::Arbitrary { content, .. } | ValueAst::TypedArbitrary { content, .. } => {
            safe_arbitrary(content, family)
        }
        ValueAst::Fraction { numerator, .. } => {
            Err(UtilityError::new(UtilityErrorKind::InvalidValue, family, Some(numerator)))
        }
    }
}

fn pixel_length_value(value: ValueAst<'_>, family: &str) -> Result<String, UtilityError> {
    match value {
        ValueAst::Named(value) if value.parse::<f64>().is_ok() => Ok(format!("{value}px")),
        ValueAst::TypedArbitrary { hint: "number", content, .. } => {
            let content = safe_arbitrary(content, family)?;
            if content.parse::<f64>().is_ok() {
                Ok(format!("{content}px"))
            } else {
                Err(UtilityError::new(UtilityErrorKind::InvalidValue, family, Some(&content)))
            }
        }
        ValueAst::Arbitrary { content, .. } | ValueAst::TypedArbitrary { content, .. } => {
            safe_arbitrary(content, family)
        }
        ValueAst::CustomProperty { hint: Some("number"), name, .. } => {
            Ok(format!("calc({} * 1px)", custom_property_reference(name)))
        }
        ValueAst::CustomProperty { name, .. } => Ok(custom_property_reference(name)),
        ValueAst::Fraction { numerator, .. } => {
            Err(UtilityError::new(UtilityErrorKind::InvalidValue, family, Some(numerator)))
        }
        ValueAst::Named(value) => {
            Err(UtilityError::new(UtilityErrorKind::InvalidValue, family, Some(value)))
        }
    }
}

fn primitive_value(
    value: ValueAst<'_>,
    namespace: &ValueNamespace,
    family: &str,
) -> Result<String, UtilityError> {
    let is_arbitrary = value.is_arbitrary();
    let content = match value {
        ValueAst::Named(value) => value.to_owned(),
        ValueAst::Arbitrary { content, .. } | ValueAst::TypedArbitrary { content, .. } => {
            safe_arbitrary(content, family)?
        }
        ValueAst::CustomProperty { name, .. } => custom_property_reference(name),
        ValueAst::Fraction { numerator, denominator } => format!("{numerator}/{denominator}"),
    };
    if unsafe_css_fragment(&content) {
        return Err(UtilityError::new(UtilityErrorKind::InvalidValue, family, Some(&content)));
    }
    let valid = match namespace {
        ValueNamespace::Integer => {
            content.parse::<i32>().is_ok() || is_css_function_value(&content)
        }
        ValueNamespace::Number => content.parse::<f64>().is_ok() || is_css_function_value(&content),
        ValueNamespace::Percentage => {
            is_css_function_value(&content)
                || content
                    .strip_suffix('%')
                    .unwrap_or(&content)
                    .parse::<f64>()
                    .is_ok_and(|value| (0.0..=100.0).contains(&value))
        }
        _ => true,
    };
    if valid {
        if *namespace == ValueNamespace::Percentage && !is_arbitrary && !content.ends_with('%') {
            Ok(format!("{content}%"))
        } else {
            Ok(content)
        }
    } else {
        Err(UtilityError::new(UtilityErrorKind::InvalidValue, family, Some(&content)))
    }
}

fn static_theme_value(raw: &str, property: &str, fallback: &str, theme: &Theme) -> String {
    let token = if property == "font-size" {
        raw.strip_prefix("text-").and_then(|key| theme.token("font-size", key))
    } else if property == "font-family" {
        raw.strip_prefix("font-").and_then(|key| theme.token("font-family", key))
    } else if property == "line-height" {
        raw.strip_prefix("leading-").and_then(|key| theme.token("line-height", key))
    } else if property == "box-shadow" {
        let key =
            if raw == "shadow" { "DEFAULT" } else { raw.strip_prefix("shadow-").unwrap_or(raw) };
        theme.token("shadow", key)
    } else {
        None
    };
    token.unwrap_or(fallback).to_owned()
}

fn drop_shadow_function_value(value: &str) -> String {
    let value = value.trim();
    if value.is_empty() {
        return " ".to_owned();
    }
    if value.get(..12).is_some_and(|prefix| prefix.eq_ignore_ascii_case("drop-shadow(")) {
        return value.to_owned();
    }

    split_top_level_commas(value)
        .into_iter()
        .map(|shadow| format!("drop-shadow({shadow})"))
        .collect::<Vec<_>>()
        .join(" ")
}

fn split_top_level_commas(value: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut start = 0;
    let mut depth = 0_u32;
    let mut quote = None;
    let mut escaped = false;

    for (index, character) in value.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if character == '\\' {
            escaped = true;
            continue;
        }
        if let Some(active_quote) = quote {
            if character == active_quote {
                quote = None;
            }
            continue;
        }
        match character {
            '\'' | '"' => quote = Some(character),
            '(' | '[' | '{' => depth = depth.saturating_add(1),
            ')' | ']' | '}' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                let part = value[start..index].trim();
                if !part.is_empty() {
                    parts.push(part);
                }
                start = index + 1;
            }
            _ => {}
        }
    }

    let part = value[start..].trim();
    if !part.is_empty() {
        parts.push(part);
    }
    parts
}

fn validated_theme_value(value: &str, family: &str) -> Result<String, UtilityError> {
    if unsafe_css_fragment(value) {
        return Err(UtilityError::new(UtilityErrorKind::InvalidDeclaration, family, Some(value)));
    }
    Ok(value.to_owned())
}

fn calc_multiplicable(value: &str) -> bool {
    let value = value.trim();
    if value.is_empty() {
        return false;
    }
    let lower = value.to_ascii_lowercase();
    if ["calc(", "var(", "min(", "max(", "clamp("].iter().any(|prefix| lower.starts_with(prefix)) {
        return true;
    }
    if value.parse::<f64>().is_ok() {
        return true;
    }
    const LENGTH_UNITS: &[&str] = &[
        "cap", "ch", "em", "ex", "ic", "lh", "rcap", "rch", "rem", "rex", "ric", "rlh", "vb", "vi",
        "vmax", "vmin", "vw", "vh", "svw", "svh", "lvw", "lvh", "dvw", "dvh", "cqw", "cqh", "cqi",
        "cqb", "cqmin", "cqmax", "px", "cm", "mm", "q", "in", "pc", "pt", "%",
    ];
    LENGTH_UNITS
        .iter()
        .any(|unit| lower.strip_suffix(unit).is_some_and(|numeric| numeric.parse::<f64>().is_ok()))
}

fn has_explicit_object_position_value(value: Option<ValueAst<'_>>) -> bool {
    matches!(
        value,
        Some(
            ValueAst::Arbitrary { .. }
                | ValueAst::TypedArbitrary { .. }
                | ValueAst::CustomProperty { .. }
        )
    )
}

fn raw_value(value: ValueAst<'_>, family: &str) -> Result<String, UtilityError> {
    match value {
        ValueAst::Named(value) => Ok(value.to_owned()),
        ValueAst::Arbitrary { content, .. } | ValueAst::TypedArbitrary { content, .. } => {
            safe_arbitrary(content, family)
        }
        ValueAst::CustomProperty { name, .. } => Ok(custom_property_reference(name)),
        ValueAst::Fraction { numerator, denominator } => Ok(format!("{numerator}/{denominator}")),
    }
}

fn shadow_modifier(
    shadow: &str,
    modifier: ValueAst<'_>,
    family: &str,
) -> Result<(String, ResolvedValue), UtilityError> {
    let (alpha, typed_modifier) = color_modifier(modifier, family)?;
    let layers = top_level_comma_parts(shadow);
    let mut output_layers = Vec::with_capacity(layers.len());
    let mut replaced = false;
    for layer in layers {
        let trimmed = layer.trim();
        let mut output = String::with_capacity(trimmed.len() + alpha.len() + 32);
        let mut cursor = 0;
        let mut layer_replaced = false;
        while let Some((start, end)) = next_shadow_color(trimmed, cursor) {
            output.push_str(&trimmed[cursor..start]);
            output.push_str("color-mix(in srgb, ");
            output.push_str(&trimmed[start..end]);
            output.push(' ');
            output.push_str(&alpha);
            output.push_str(", transparent)");
            cursor = end;
            layer_replaced = true;
            replaced = true;
        }
        output.push_str(&trimmed[cursor..]);
        if !layer_replaced && !trimmed.is_empty() && !is_none_shadow(trimmed) {
            output.push_str(" color-mix(in srgb, currentColor ");
            output.push_str(&alpha);
            output.push_str(", transparent)");
            replaced = true;
        }
        output_layers.push(output);
    }
    if !replaced {
        return Err(UtilityError::new(UtilityErrorKind::InvalidModifier, family, Some(shadow)));
    }
    Ok((output_layers.join(","), typed_modifier))
}

fn matching_parenthesis(input: &str, open_end: usize) -> Option<usize> {
    let mut depth = 1_u32;
    for (relative, character) in input.get(open_end..)?.char_indices() {
        match character {
            '(' => depth = depth.saturating_add(1),
            ')' => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(open_end + relative);
                }
            }
            _ => {}
        }
    }
    None
}

fn resolved_value_for_namespace(value: String, namespace: &ValueNamespace) -> ResolvedValue {
    match namespace {
        ValueNamespace::Spacing
        | ValueNamespace::Width
        | ValueNamespace::Height
        | ValueNamespace::Radius => ResolvedValue::Length(value),
        ValueNamespace::Color => ResolvedValue::Color(value),
        ValueNamespace::FontSize | ValueNamespace::LineHeight | ValueNamespace::LetterSpacing => {
            ResolvedValue::Length(value)
        }
        ValueNamespace::Duration => ResolvedValue::Time(value),
        ValueNamespace::Number => ResolvedValue::Number(value),
        ValueNamespace::Length | ValueNamespace::PixelLength => ResolvedValue::Length(value),
        ValueNamespace::Integer | ValueNamespace::ZIndex => ResolvedValue::Integer(value),
        ValueNamespace::Percentage => ResolvedValue::Percentage(value),
        ValueNamespace::FontFamily | ValueNamespace::Ease | ValueNamespace::Keyword => {
            ResolvedValue::Keyword(value)
        }
        ValueNamespace::Raw
        | ValueNamespace::Shadow
        | ValueNamespace::InsetShadow
        | ValueNamespace::TextShadow => ResolvedValue::RawCss(value),
    }
}

fn safe_property(property: &str) -> bool {
    let bytes = property.as_bytes();
    let start = if bytes.starts_with(b"--") {
        2
    } else if bytes.starts_with(b"-") {
        1
    } else {
        0
    };
    bytes.get(start).is_some_and(|byte| byte.is_ascii_alphabetic() || *byte == b'_')
        && bytes[start..]
            .iter()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(*byte, b'-' | b'_'))
}

fn unsafe_css_fragment(content: &str) -> bool {
    let contains_style_close = content
        .as_bytes()
        .windows(b"</style".len())
        .any(|window| window.eq_ignore_ascii_case(b"</style"));
    if contains_style_close {
        return true;
    }
    let mut quote = None;
    let mut escaped = false;
    let mut parentheses = 0_usize;
    for (offset, character) in content.char_indices() {
        if character.is_control() {
            return true;
        }
        if escaped {
            escaped = false;
            continue;
        }
        if character == '\\' {
            escaped = true;
            continue;
        }
        if let Some(active_quote) = quote {
            if character == active_quote {
                quote = None;
            }
            continue;
        }
        if content[offset..].starts_with("/*") || content[offset..].starts_with("*/") {
            return true;
        }
        if matches!(character, '\'' | '"') {
            quote = Some(character);
        } else if matches!(character, ';' | '{' | '}') {
            return true;
        } else if character == '(' {
            parentheses += 1;
        } else if character == ')' {
            if parentheses == 0 {
                return true;
            }
            parentheses -= 1;
        }
    }
    quote.is_some() || parentheses != 0
}

fn declaration_with_dependencies(
    property: impl Into<String>,
    value: impl Into<String>,
    important: bool,
) -> CssDeclaration {
    let value = value.into();
    let mut declaration = CssDeclaration::new(property, value.clone()).with_important(important);
    for name in css_dependencies(&value) {
        declaration = declaration.with_dependency(name);
    }
    declaration
}

fn css_dependencies(value: &str) -> Vec<String> {
    let mut dependencies = BTreeMap::new();
    let mut remaining = value;
    while let Some(start) = remaining.find("var(--") {
        let suffix = &remaining[start + 4..];
        let end = suffix
            .char_indices()
            .find(|(_, character)| {
                !character.is_ascii_alphanumeric() && !matches!(*character, '-' | '_')
            })
            .map_or(suffix.len(), |(offset, _)| offset);
        let name = &suffix[..end];
        if name.starts_with("--") {
            dependencies.insert(name.to_owned(), ());
        }
        remaining = suffix.get(end..).unwrap_or_default();
    }
    dependencies.into_keys().collect()
}

fn negate(value: String) -> String {
    if value == "0px" || value == "0" {
        value
    } else if value.starts_with("calc(") {
        format!("calc(-1 * {value})")
    } else if value.as_bytes().first().is_some_and(|byte| byte.is_ascii_digit() || *byte == b'.') {
        format!("-{value}")
    } else {
        format!("calc(-1 * {value})")
    }
}

fn spacing_declarations(
    margin: bool,
    edge: SpacingEdge,
    value: String,
    important: bool,
) -> Vec<CssDeclaration> {
    let property = if margin { "margin" } else { "padding" };
    let mut declarations = Vec::new();
    match edge {
        SpacingEdge::All => declarations.push(CssDeclaration::new(property, value.clone())),
        SpacingEdge::X => {
            declarations.push(CssDeclaration::new(format!("{property}-left"), value.clone()));
            declarations.push(CssDeclaration::new(format!("{property}-right"), value.clone()));
        }
        SpacingEdge::Y => {
            declarations.push(CssDeclaration::new(format!("{property}-top"), value.clone()));
            declarations.push(CssDeclaration::new(format!("{property}-bottom"), value.clone()));
        }
        SpacingEdge::Top => {
            declarations.push(CssDeclaration::new(format!("{property}-top"), value.clone()))
        }
        SpacingEdge::Right => {
            declarations.push(CssDeclaration::new(format!("{property}-right"), value.clone()))
        }
        SpacingEdge::Bottom => {
            declarations.push(CssDeclaration::new(format!("{property}-bottom"), value.clone()))
        }
        SpacingEdge::Left => {
            declarations.push(CssDeclaration::new(format!("{property}-left"), value.clone()))
        }
        SpacingEdge::Start => declarations
            .push(CssDeclaration::new(format!("{property}-inline-start"), value.clone())),
        SpacingEdge::End => {
            declarations.push(CssDeclaration::new(format!("{property}-inline-end"), value.clone()))
        }
    }
    declarations.into_iter().map(|declaration| declaration.with_important(important)).collect()
}

fn gap_declarations(edge: SpacingEdge, value: String, important: bool) -> Vec<CssDeclaration> {
    let property = match edge {
        SpacingEdge::All => "gap",
        SpacingEdge::X => "column-gap",
        SpacingEdge::Y => "row-gap",
        SpacingEdge::Top
        | SpacingEdge::Right
        | SpacingEdge::Bottom
        | SpacingEdge::Left
        | SpacingEdge::Start
        | SpacingEdge::End => "gap",
    };
    vec![CssDeclaration::new(property, value).with_important(important)]
}

fn border_width_value(value: ValueAst<'_>, family: &str) -> Result<String, UtilityError> {
    match value {
        ValueAst::Named("0") => Ok("0px".to_owned()),
        ValueAst::Named("DEFAULT") => Ok("1px".to_owned()),
        ValueAst::Named(value) if value.parse::<u16>().is_ok() => Ok(format!("{value}px")),
        ValueAst::Arbitrary { content, .. } | ValueAst::TypedArbitrary { content, .. } => {
            safe_arbitrary(content, family)
        }
        ValueAst::CustomProperty { name, .. } => Ok(custom_property_reference(name)),
        ValueAst::Fraction { numerator, .. } => {
            Err(UtilityError::new(UtilityErrorKind::InvalidValue, family, Some(numerator)))
        }
        ValueAst::Named(value) => {
            Err(UtilityError::new(UtilityErrorKind::InvalidValue, family, Some(value)))
        }
    }
}

fn gradient_image_value(
    family: &str,
    value: Option<ValueAst<'_>>,
    negative: bool,
    error_family: &str,
) -> Result<String, UtilityError> {
    let function = match family {
        "bg-linear" => "linear-gradient",
        "bg-radial" => "radial-gradient",
        "bg-conic" => "conic-gradient",
        _ => unreachable!("caller only dispatches gradient image families"),
    };
    let prelude = match value {
        None => None,
        Some(ValueAst::Named(name)) if family != "bg-radial" => {
            let angle = if name.parse::<f64>().is_ok() {
                format!("{name}deg")
            } else if valid_angle_value(name) {
                name.to_owned()
            } else {
                return Err(UtilityError::new(
                    UtilityErrorKind::InvalidValue,
                    error_family,
                    Some(name),
                ));
            };
            let angle = if negative { format!("calc(-1 * {angle})") } else { angle };
            Some(if family == "bg-conic" { format!("from {angle}") } else { angle })
        }
        Some(ValueAst::Named(name)) => {
            return Err(UtilityError::new(
                UtilityErrorKind::InvalidValue,
                error_family,
                Some(name),
            ));
        }
        Some(ValueAst::Arbitrary { content, .. })
        | Some(ValueAst::TypedArbitrary { content, .. }) => {
            if negative {
                return Err(UtilityError::new(
                    UtilityErrorKind::UnsupportedNegative,
                    error_family,
                    Some(content),
                ));
            }
            Some(safe_arbitrary(content, error_family)?)
        }
        Some(ValueAst::CustomProperty { name, .. }) => {
            if negative {
                return Err(UtilityError::new(
                    UtilityErrorKind::UnsupportedNegative,
                    error_family,
                    Some(name),
                ));
            }
            Some(custom_property_reference(name))
        }
        Some(ValueAst::Fraction { .. }) => {
            return Err(UtilityError::new(UtilityErrorKind::InvalidValue, error_family, None));
        }
    };
    if negative && prelude.is_none() {
        return Err(UtilityError::new(UtilityErrorKind::UnsupportedNegative, error_family, None));
    }
    let stops = "var(--tw-gradient-stops)";
    Ok(match prelude {
        Some(prelude) if !prelude.is_empty() => format!("{function}({prelude}, {stops})"),
        _ => format!("{function}({stops})"),
    })
}

fn gradient_stop_position(
    value: ValueAst<'_>,
    family: &str,
) -> Result<Option<String>, UtilityError> {
    let candidate = match value {
        ValueAst::Named(name) => Some(name.to_owned()),
        ValueAst::Arbitrary { content, .. } => Some(safe_arbitrary(content, family)?),
        ValueAst::TypedArbitrary { hint: "length" | "percentage", content, .. } => {
            Some(safe_arbitrary(content, family)?)
        }
        ValueAst::CustomProperty { hint: Some("length" | "percentage"), name, .. } => {
            Some(custom_property_reference(name))
        }
        _ => None,
    };
    let Some(candidate) = candidate else { return Ok(None) };
    let percentage = candidate
        .strip_suffix('%')
        .and_then(|numeric| numeric.parse::<f64>().ok())
        .is_some_and(|numeric| numeric.is_finite());
    Ok((percentage || valid_length_value(&candidate, true) || candidate.starts_with("var(--"))
        .then_some(candidate))
}

fn border_style_value(value: ValueAst<'_>) -> Option<&'static str> {
    let ValueAst::Named(name) = value else { return None };
    match name {
        "solid" | "dashed" | "dotted" | "double" | "hidden" | "none" => Some(match name {
            "solid" => "solid",
            "dashed" => "dashed",
            "dotted" => "dotted",
            "double" => "double",
            "hidden" => "hidden",
            "none" => "none",
            _ => unreachable!(),
        }),
        _ => None,
    }
}

fn border_value_is_width(value: ValueAst<'_>) -> bool {
    match value {
        ValueAst::Named(name) => name == "DEFAULT" || name.parse::<u16>().is_ok(),
        ValueAst::Arbitrary { content, .. } => {
            matches!(content, "thin" | "medium" | "thick") || valid_length_value(content, true)
        }
        ValueAst::TypedArbitrary { hint, content, .. } => match hint {
            "length" => true,
            "color" => false,
            _ => valid_length_value(content, true),
        },
        ValueAst::CustomProperty { hint, .. } => hint != Some("color"),
        ValueAst::Fraction { .. } => false,
    }
}

fn border_side_declarations(
    edge: SpacingEdge,
    component: &str,
    value: &str,
    important: bool,
) -> Vec<CssDeclaration> {
    let sides: &[&str] = match edge {
        SpacingEdge::All => &[""],
        SpacingEdge::X => &["left", "right"],
        SpacingEdge::Y => &["top", "bottom"],
        SpacingEdge::Top => &["top"],
        SpacingEdge::Right => &["right"],
        SpacingEdge::Bottom => &["bottom"],
        SpacingEdge::Left => &["left"],
        SpacingEdge::Start => &["inline-start"],
        SpacingEdge::End => &["inline-end"],
    };
    sides
        .iter()
        .map(|side| {
            let property = if side.is_empty() {
                format!("border-{component}")
            } else {
                format!("border-{side}-{component}")
            };
            CssDeclaration::new(property, value).with_important(important)
        })
        .collect()
}

fn radius_declarations(edge: SpacingEdge, value: String, important: bool) -> Vec<CssDeclaration> {
    let properties = match edge {
        SpacingEdge::All => vec!["border-radius"],
        SpacingEdge::X => vec![
            "border-top-left-radius",
            "border-top-right-radius",
            "border-bottom-left-radius",
            "border-bottom-right-radius",
        ],
        SpacingEdge::Y => vec![
            "border-top-left-radius",
            "border-top-right-radius",
            "border-bottom-left-radius",
            "border-bottom-right-radius",
        ],
        SpacingEdge::Top => vec!["border-top-left-radius", "border-top-right-radius"],
        SpacingEdge::Right => vec!["border-top-right-radius", "border-bottom-right-radius"],
        SpacingEdge::Bottom => vec!["border-bottom-left-radius", "border-bottom-right-radius"],
        SpacingEdge::Left => vec!["border-top-left-radius", "border-bottom-left-radius"],
        SpacingEdge::Start => vec!["border-start-start-radius", "border-end-start-radius"],
        SpacingEdge::End => vec!["border-start-end-radius", "border-end-end-radius"],
    };
    properties
        .into_iter()
        .map(|property| CssDeclaration::new(property, value.clone()).with_important(important))
        .collect()
}

/// Escapes a candidate as a CSS class selector.
///
/// Serialization follows the CSS Syntax identifier rules (the same algorithm
/// as `CSS.escape`): a leading digit becomes a hexadecimal code-point escape,
/// a lone leading `-` is backslash-escaped, a digit after a leading `-` is
/// code-point escaped, NULL becomes the replacement character, other control
/// characters become code-point escapes, ASCII punctuation is
/// backslash-escaped, and every other character (including non-ASCII) is
/// emitted literally.
#[must_use]
pub fn escape_class_selector(candidate: &str) -> String {
    let mut selector = String::from(".");
    let mut chars = candidate.chars().peekable();
    let mut index = 0usize;
    while let Some(character) = chars.next() {
        if character == '\0' {
            selector.push(char::REPLACEMENT_CHARACTER);
        } else if (index == 0 && character.is_ascii_digit())
            || (index == 1 && character.is_ascii_digit() && candidate.starts_with('-'))
        {
            push_code_point_escape(&mut selector, character);
        } else if index == 0 && character == '-' && chars.peek().is_none() {
            selector.push_str("\\-");
        } else if character.is_alphanumeric()
            || character == '-'
            || character == '_'
            || !character.is_ascii()
        {
            selector.push(character);
        } else if character.is_ascii_control() {
            push_code_point_escape(&mut selector, character);
        } else {
            selector.push('\\');
            selector.push(character);
        }
        index += 1;
    }
    selector
}

fn push_code_point_escape(selector: &mut String, character: char) {
    selector.push('\\');
    selector.push_str(&format!("{:x} ", character as u32));
}

#[cfg(test)]
mod tests {
    use utilitycss_syntax::parse;
    use utilitycss_theme::Theme;

    use super::{
        escape_class_selector, resolve, top_level_comma_parts, UtilityDefinition, UtilityErrorKind,
        UtilityRegistry, ValueNamespace,
    };

    #[test]
    fn resolves_match_utility_templates_with_typed_values() {
        let mut registry = UtilityRegistry::new();
        registry.register(
            "scroll-m",
            UtilityDefinition::match_utility(
                vec![
                    ("scroll-margin-top".to_owned(), "calc({{value}} + 1px)".to_owned()),
                    ("scroll-margin-bottom".to_owned(), "{{value}}".to_owned()),
                ],
                ValueNamespace::Length,
                true,
                true,
                240,
            ),
        );
        let theme = Theme::default();

        let resolved =
            resolve(&parse("-scroll-m-[2rem]").expect("valid candidate"), &theme, &registry)
                .expect("match utility resolves");
        assert_eq!(resolved.declarations()[0].value(), "calc(-2rem + 1px)");
        assert_eq!(resolved.declarations()[1].value(), "-2rem");

        let custom = resolve(
            &parse("scroll-m-(length:--scroll-offset)").expect("valid candidate"),
            &theme,
            &registry,
        )
        .expect("typed custom property resolves");
        assert_eq!(custom.declarations()[1].value(), "var(--scroll-offset)");
        assert!(resolve(&parse("scroll-m").expect("candidate syntax is valid"), &theme, &registry)
            .is_err());
    }

    #[test]
    fn custom_object_registrations_can_use_named_values() {
        let mut registry = UtilityRegistry::new();
        registry.register(
            "object",
            UtilityDefinition::functional(
                "object-position",
                ValueNamespace::Keyword,
                true,
                false,
                20,
            ),
        );
        let theme = Theme::default();

        let resolved = resolve(&parse("object-hero").expect("valid candidate"), &theme, &registry)
            .expect("custom object registration resolves");

        assert_eq!(resolved.declarations()[0].value(), "hero");
    }

    #[test]
    fn comma_splitting_ignores_escaped_quotes() {
        assert_eq!(top_level_comma_parts(r"var(--a,x\'),url(y)"), vec![r"var(--a,x\')", "url(y)"]);
    }

    #[test]
    fn resolves_reverse_space_and_divide_composition() {
        let registry = UtilityRegistry::default();
        let theme = Theme::default();

        let spacing = resolve(&parse("space-x-4").expect("valid candidate"), &theme, &registry)
            .expect("space utility resolves");
        assert!(!spacing
            .declarations()
            .iter()
            .any(|declaration| declaration.property() == "--tw-space-x-reverse"));
        assert!(spacing
            .declarations()
            .iter()
            .any(|declaration| declaration.property() == "margin-right"
                && declaration.value() == "calc(1rem * var(--tw-space-x-reverse, 0))"));
        assert!(spacing
            .declarations()
            .iter()
            .any(|declaration| declaration.property() == "margin-left"
                && declaration.value() == "calc(1rem * calc(1 - var(--tw-space-x-reverse, 0)))"));

        let reverse =
            resolve(&parse("space-y-reverse").expect("valid candidate"), &theme, &registry)
                .expect("reverse utility resolves");
        assert!(reverse.selector().contains("> :not(:last-child) ~ *"));
        assert_eq!(reverse.declarations()[0].property(), "--tw-space-y-reverse");

        let divide = resolve(&parse("divide-y-2").expect("valid candidate"), &theme, &registry)
            .expect("divide utility resolves");
        assert!(divide
            .declarations()
            .iter()
            .any(|declaration| declaration.property() == "border-bottom-width"
                && declaration.value() == "calc(2px * var(--tw-divide-y-reverse, 0))"));
    }

    #[test]
    fn keyword_space_and_divide_values_remain_outside_calc() {
        let registry = UtilityRegistry::default();
        let theme = Theme::default();

        let spacing =
            resolve(&parse("space-x-[auto]").expect("valid candidate"), &theme, &registry)
                .expect("auto spacing resolves");
        assert!(spacing
            .declarations()
            .iter()
            .any(|declaration| declaration.property() == "margin-left"
                && declaration.value() == "auto"));
        assert!(spacing
            .declarations()
            .iter()
            .any(|declaration| declaration.property() == "margin-right"
                && declaration.value() == "0"));
        assert!(!spacing
            .declarations()
            .iter()
            .any(|declaration| declaration.value().contains("calc(auto")));

        let divide =
            resolve(&parse("divide-x-[thick]").expect("valid candidate"), &theme, &registry)
                .expect("keyword divider resolves");
        assert!(divide
            .declarations()
            .iter()
            .any(|declaration| declaration.property() == "border-left-width"
                && declaration.value() == "thick"));
        assert!(divide
            .declarations()
            .iter()
            .any(|declaration| declaration.property() == "border-right-width"
                && declaration.value() == "0"));
        assert!(!divide
            .declarations()
            .iter()
            .any(|declaration| declaration.value().contains("calc(thick")));
    }

    #[test]
    fn css_math_sizes_use_reverse_composition() {
        let registry = UtilityRegistry::default();
        let theme = Theme::default();

        let spacing =
            resolve(&parse("space-x-[min(1rem,2vw)]").expect("valid candidate"), &theme, &registry)
                .expect("math spacing resolves");

        assert!(spacing.declarations().iter().any(|declaration| declaration.property()
            == "margin-right"
            && declaration.value().contains("calc(min(1rem,2vw) * var(--tw-space-x-reverse, 0))")));
    }

    #[test]
    fn custom_reverse_composites_use_their_own_selector() {
        let mut registry = UtilityRegistry::default();
        registry.register(
            "space-x-reverse",
            UtilityDefinition::composite(vec![("color".to_owned(), "red".to_owned())], 24),
        );
        let theme = Theme::default();

        let resolved =
            resolve(&parse("space-x-reverse").expect("valid candidate"), &theme, &registry)
                .expect("custom composite resolves");

        assert_eq!(resolved.selector(), ".space-x-reverse");
    }

    #[test]
    fn resolves_static_spacing_and_color_utilities() {
        let registry = UtilityRegistry::new();
        let theme = Theme::default();

        let padding = resolve(&parse("p-4").expect("valid candidate"), &theme, &registry)
            .expect("known spacing value");
        let color = resolve(&parse("bg-red-500").expect("valid candidate"), &theme, &registry)
            .expect("known color value");

        assert_eq!(padding.selector(), ".p-4");
        assert_eq!(padding.declarations()[0].value(), "1rem");
        assert_eq!(color.declarations()[0].value(), "#ef4444");
    }

    #[test]
    fn resolves_variants_ready_selectors_and_arbitrary_values() {
        let registry = UtilityRegistry::new();
        let theme = Theme::default();
        let candidate = parse("!hover:bg-[rgb(1_2_3)]").expect("valid candidate");
        let resolved = resolve(&candidate, &theme, &registry).expect("safe arbitrary color");

        assert_eq!(resolved.selector(), r".\!hover\:bg-\[rgb\(1_2_3\)\]");
        assert_eq!(resolved.declarations()[0].value(), "rgb(1 2 3)");
        assert!(resolved.declarations()[0].is_important());
    }

    #[test]
    fn resolves_text_wrap_snap_and_column_width_utilities() {
        let registry = UtilityRegistry::new();
        let theme = Theme::default();
        for (candidate, value) in [
            ("bg-linear-45", "linear-gradient(45deg, var(--tw-gradient-stops))"),
            ("-bg-linear-45", "linear-gradient(calc(-1 * 45deg), var(--tw-gradient-stops))"),
            ("bg-conic-45", "conic-gradient(from 45deg, var(--tw-gradient-stops))"),
            ("bg-radial", "radial-gradient(var(--tw-gradient-stops))"),
            (
                "bg-radial-[circle_at_center]",
                "radial-gradient(circle at center, var(--tw-gradient-stops))",
            ),
        ] {
            let resolved =
                resolve(&parse(candidate).expect("gradient image is valid"), &theme, &registry)
                    .expect("gradient image resolves");
            let image = resolved
                .declarations()
                .iter()
                .find(|declaration| declaration.property() == "background-image")
                .expect("gradient image declaration is present");
            assert_eq!(image.value(), value);
            assert!(resolved
                .declarations()
                .iter()
                .any(|declaration| declaration.property() == "--tw-gradient-via-stops"));
        }

        for (candidate, property, value) in [
            ("text-wrap", "text-wrap", "wrap"),
            ("text-nowrap", "text-wrap", "nowrap"),
            ("columns-xs", "columns", "20rem"),
            ("columns-7xl", "columns", "80rem"),
            ("snap-none", "scroll-snap-type", "none"),
            ("snap-mandatory", "--tw-scroll-snap-strictness", "mandatory"),
        ] {
            let resolved = resolve(&parse(candidate).expect("valid candidate"), &theme, &registry)
                .expect("utility resolves");
            assert_eq!(resolved.declarations()[0].property(), property);
            assert_eq!(resolved.declarations()[0].value(), value);
        }
        let snap_x = resolve(&parse("snap-x").expect("valid candidate"), &theme, &registry)
            .expect("snap axis resolves");
        assert_eq!(
            snap_x.declarations()[0].value(),
            "x var(--tw-scroll-snap-strictness, mandatory)"
        );
    }

    #[test]
    fn resolves_border_spacing_and_flex_defaults() {
        let registry = UtilityRegistry::new();
        let theme = Theme::default();

        let bare_border =
            resolve(&parse("border-t").expect("bare border is valid"), &theme, &registry)
                .expect("bare directional border resolves to the default width");
        assert_eq!(bare_border.declarations()[0].property(), "border-top-width");
        assert_eq!(bare_border.declarations()[0].value(), "1px");

        let horizontal_auto =
            resolve(&parse("mx-auto").expect("margin auto is valid"), &theme, &registry)
                .expect("horizontal margin auto resolves");
        assert_eq!(horizontal_auto.declarations()[0].property(), "margin-left");
        assert_eq!(horizontal_auto.declarations()[0].value(), "auto");
        assert_eq!(horizontal_auto.declarations()[1].property(), "margin-right");

        let vertical_auto =
            resolve(&parse("my-auto").expect("margin auto is valid"), &theme, &registry)
                .expect("vertical margin auto resolves");
        assert_eq!(vertical_auto.declarations()[0].property(), "margin-top");
        assert_eq!(vertical_auto.declarations()[1].property(), "margin-bottom");

        let bare_flex = resolve(&parse("flex").expect("bare flex is valid"), &theme, &registry)
            .expect("bare flex remains the display utility");
        assert_eq!(bare_flex.declarations()[0].property(), "display");
        assert_eq!(bare_flex.declarations()[0].value(), "flex");

        let arbitrary_flex =
            resolve(&parse("flex-[1_1_0%]").expect("arbitrary flex is valid"), &theme, &registry)
                .expect("arbitrary flex shorthand resolves");
        assert_eq!(arbitrary_flex.declarations()[0].property(), "flex");
        assert_eq!(arbitrary_flex.declarations()[0].value(), "1 1 0%");

        let static_flex =
            resolve(&parse("flex-1").expect("static flex preset is valid"), &theme, &registry)
                .expect("the exact static flex preset still wins");
        assert_eq!(static_flex.declarations()[0].property(), "flex");
        assert_eq!(static_flex.declarations()[0].value(), "1 1 0%");

        let themed_margin_theme = Theme::builder().spacing("auto", "1rem").build();
        let themed_margin = resolve(
            &parse("mx-auto").expect("margin auto is valid"),
            &themed_margin_theme,
            &registry,
        )
        .expect("theme-backed margin auto resolves");
        assert_eq!(themed_margin.declarations()[0].value(), "1rem");

        let mut custom_registry = UtilityRegistry::new();
        custom_registry.register(
            "flex",
            UtilityDefinition::functional("flex", ValueNamespace::Color, true, false, 99),
        );
        let custom = resolve(
            &parse("flex-brand-600").expect("custom flex candidate is valid"),
            &theme,
            &custom_registry,
        )
        .expect("custom flex registrations keep their namespace semantics");
        assert_eq!(custom.declarations()[0].value(), "oklch(55% 0.2 260)");
        let missing = resolve(&parse("flex").expect("bare flex parses"), &theme, &custom_registry)
            .expect_err("custom required registrations do not inherit the built-in bare form");
        assert_eq!(missing.kind(), UtilityErrorKind::MissingValue);
    }

    #[test]
    fn resolves_directional_border_width_style_and_color() {
        let registry = UtilityRegistry::new();
        let theme = Theme::default();

        let width = resolve(&parse("border-x-4").expect("valid candidate"), &theme, &registry)
            .expect("directional width resolves");
        assert_eq!(width.declarations()[0].property(), "border-left-width");
        assert_eq!(width.declarations()[0].value(), "4px");
        assert_eq!(width.declarations()[1].property(), "border-right-width");

        let style = resolve(&parse("border-y-dashed").expect("valid candidate"), &theme, &registry)
            .expect("directional style resolves");
        assert_eq!(style.declarations()[0].property(), "border-top-style");
        assert_eq!(style.declarations()[0].value(), "dashed");
        assert_eq!(style.declarations()[1].property(), "border-bottom-style");

        let color =
            resolve(&parse("border-r-red-500/50").expect("valid candidate"), &theme, &registry)
                .expect("directional color resolves");
        assert_eq!(color.declarations()[0].property(), "border-right-color");
        assert_eq!(color.declarations()[0].value(), "color-mix(in srgb, #ef4444 50%, transparent)");

        let arbitrary_width =
            resolve(&parse("border-t-[2px]").expect("valid candidate"), &theme, &registry)
                .expect("arbitrary width remains a width");
        assert_eq!(arbitrary_width.declarations()[0].property(), "border-top-width");
        let arbitrary_color =
            resolve(&parse("border-t-[red]").expect("valid candidate"), &theme, &registry)
                .expect("arbitrary non-length resolves as a color");
        assert_eq!(arbitrary_color.declarations()[0].property(), "border-top-color");
        for candidate in ["border-t-[thick]", "border-t-[2svmin]"] {
            let resolved = resolve(&parse(candidate).expect("valid candidate"), &theme, &registry)
                .expect("valid border width keyword or viewport unit resolves as width");
            assert_eq!(resolved.declarations()[0].property(), "border-top-width");
        }
        let typed_color =
            resolve(&parse("border-t-(color:--edge)").expect("valid candidate"), &theme, &registry)
                .expect("typed custom property color resolves");
        assert_eq!(typed_color.declarations()[0].property(), "border-top-color");
        assert_eq!(typed_color.declarations()[0].value(), "var(--edge)");

        let logical =
            resolve(&parse("border-s-dashed").expect("valid candidate"), &theme, &registry)
                .expect("logical inline-start style resolves");
        assert_eq!(logical.declarations()[0].property(), "border-inline-start-style");
        let logical_color =
            resolve(&parse("border-e-red-500").expect("valid candidate"), &theme, &registry)
                .expect("logical inline-end color resolves");
        assert_eq!(logical_color.declarations()[0].property(), "border-inline-end-color");
    }

    #[test]
    fn resolves_logical_and_default_directional_radius() {
        let registry = UtilityRegistry::new();
        let theme = Theme::default();

        let start = resolve(&parse("rounded-s-lg").expect("valid candidate"), &theme, &registry)
            .expect("logical radius resolves");
        assert_eq!(start.declarations()[0].property(), "border-start-start-radius");
        assert_eq!(start.declarations()[1].property(), "border-end-start-radius");
        let end = resolve(&parse("rounded-e-sm").expect("valid candidate"), &theme, &registry)
            .expect("logical end radius resolves");
        assert_eq!(end.declarations()[0].property(), "border-start-end-radius");
        assert_eq!(end.declarations()[1].property(), "border-end-end-radius");
        let default = resolve(&parse("rounded-t").expect("valid candidate"), &theme, &registry)
            .expect("bare directional radius uses the default radius");
        assert_eq!(
            default.declarations()[0].value(),
            theme.radius("DEFAULT").expect("default radius")
        );
        assert_eq!(start.order(), 51);
        assert!(
            !registry
                .descriptor("rounded-s")
                .expect("logical radius descriptor exists")
                .value_schema
                .required
        );
    }

    #[test]
    fn exact_legacy_logical_radius_theme_tokens_keep_all_corner_semantics() {
        let registry = UtilityRegistry::default();
        let theme = Theme::builder().radius("s", "7px").radius("e-lg", "9px").build();

        let bare = resolve(&parse("rounded-s").expect("valid candidate"), &theme, &registry)
            .expect("legacy bare token resolves");
        assert_eq!(bare.declarations()[0].property(), "border-radius");
        assert_eq!(bare.declarations()[0].value(), "7px");
        let nested = resolve(&parse("rounded-e-lg").expect("valid candidate"), &theme, &registry)
            .expect("legacy compound token resolves");
        assert_eq!(nested.declarations()[0].property(), "border-radius");
        assert_eq!(nested.declarations()[0].value(), "9px");
        assert_eq!(nested.order(), 50);
        assert!(registry
            .descriptor("rounded-e")
            .expect("logical radius descriptor exists")
            .emitted_properties
            .iter()
            .any(|property| property.0 == "border-radius"));
    }

    #[test]
    fn max_width_tokens_do_not_leak_into_width() {
        let registry = UtilityRegistry::default();
        let theme =
            Theme::builder().width("prose", "10rem").token("max-width", "prose", "65ch").build();

        let max_width = resolve(&parse("max-w-prose").expect("valid candidate"), &theme, &registry)
            .expect("max-width token resolves");
        assert_eq!(max_width.declarations()[0].value(), "65ch");
        let width = resolve(&parse("w-prose").expect("valid candidate"), &theme, &registry)
            .expect("width token resolves");
        assert_eq!(width.declarations()[0].value(), "10rem");
    }

    #[test]
    fn resolves_layout_coverage_gap_utilities() {
        let registry = UtilityRegistry::default();
        let theme = Theme::default();
        for (candidate, property, value) in [
            ("float-start", "float", "inline-start"),
            ("clear-end", "clear", "inline-end"),
            ("ms-4", "margin-inline-start", "1rem"),
            ("pe-4", "padding-inline-end", "1rem"),
            ("col-span-full", "grid-column", "1 / -1"),
            ("row-span-full", "grid-row", "1 / -1"),
            ("w-dvw", "width", "100dvw"),
            ("h-svh", "height", "100svh"),
            ("w-fit", "width", "fit-content"),
            ("max-w-prose", "max-width", "65ch"),
            ("max-w-screen-sm", "max-width", "640px"),
            ("align-sub", "vertical-align", "sub"),
            ("hyphens-auto", "hyphens", "auto"),
            ("bg-repeat-space", "background-repeat", "space"),
            ("outline-2", "outline-width", "2px"),
            ("outline-dashed", "outline-style", "dashed"),
            ("transition-colors", "transition-property", "color, background-color, border-color, outline-color, text-decoration-color, fill, stroke"),
            ("wrap-break-word", "overflow-wrap", "break-word"),
            ("overflow-wrap-anywhere", "overflow-wrap", "anywhere"),
            ("backface-hidden", "backface-visibility", "hidden"),
        ] {
            let resolved = resolve(&parse(candidate).expect("candidate is valid"), &theme, &registry)
                .expect("coverage utility resolves");
            assert_eq!(resolved.declarations()[0].property(), property, "{candidate}");
            assert_eq!(resolved.declarations()[0].value(), value, "{candidate}");
        }
    }

    #[test]
    fn outline_hidden_preserves_forced_color_focus_visibility() {
        let registry = UtilityRegistry::default();
        let resolved = resolve(
            &parse("outline-hidden").expect("outline-hidden is valid"),
            &Theme::default(),
            &registry,
        )
        .expect("outline-hidden resolves");
        assert_eq!(resolved.declarations()[0].property(), "outline");
        assert_eq!(resolved.declarations()[0].value(), "2px solid transparent");
        assert_eq!(resolved.declarations()[1].property(), "outline-offset");
        assert_eq!(resolved.declarations()[1].value(), "2px");
    }

    #[test]
    fn custom_spacing_wins_over_new_default_size_scale_collisions() {
        let registry = UtilityRegistry::default();
        let theme = Theme::builder().spacing("sm", "18rem").build();
        for candidate in ["w-sm", "h-sm"] {
            let resolved = resolve(&parse(candidate).expect("size is valid"), &theme, &registry)
                .expect("size resolves");
            assert_eq!(resolved.declarations()[0].value(), "18rem");
        }
    }

    #[test]
    fn composes_gradient_directions_and_color_stops() {
        let registry = UtilityRegistry::default();
        let theme = Theme::default();
        let from = resolve(&parse("from-red-500").expect("from stop is valid"), &theme, &registry)
            .expect("from stop resolves");
        assert_eq!(from.declarations()[0].property(), "--tw-gradient-from");
        assert_eq!(from.declarations()[0].value(), "#ef4444");
        assert!(from.declarations()[1].value().contains("var(--tw-gradient-from)"));
        assert!(from.declarations()[1].value().contains("var(--tw-gradient-to,"));

        let via = resolve(&parse("via-blue-500").expect("via stop is valid"), &theme, &registry)
            .expect("via stop resolves");
        assert_eq!(via.declarations()[0].property(), "--tw-gradient-via");
        assert_eq!(via.declarations()[0].value(), "#3b82f6");
        assert_eq!(via.declarations()[1].property(), "--tw-gradient-via-stops");
        assert!(via.declarations()[1].value().contains("var(--tw-gradient-via)"));
        assert_eq!(via.declarations()[2].property(), "--tw-gradient-stops");

        let alpha = resolve(
            &parse("from-red-500/50").expect("alpha from stop is valid"),
            &theme,
            &registry,
        )
        .expect("alpha from stop resolves");
        assert!(alpha.declarations()[0].value().contains("color-mix(in srgb, #ef4444 50%"));

        for (candidate, property, value) in [
            ("from-10%", "--tw-gradient-from-position", "10%"),
            ("via-30%", "--tw-gradient-via-position", "30%"),
            ("to-90%", "--tw-gradient-to-position", "90%"),
            ("from-[2rem]", "--tw-gradient-from-position", "2rem"),
            ("from-[percentage:20%]", "--tw-gradient-from-position", "20%"),
            ("to-[percentage:120%]", "--tw-gradient-to-position", "120%"),
            ("from-(length:--start)", "--tw-gradient-from-position", "var(--start)"),
            ("to-(percentage:--end)", "--tw-gradient-to-position", "var(--end)"),
        ] {
            let resolved =
                resolve(&parse(candidate).expect("gradient position is valid"), &theme, &registry)
                    .expect("gradient position resolves");
            assert_eq!(resolved.declarations()[0].property(), property);
            assert_eq!(resolved.declarations()[0].value(), value);
        }

        for candidate in [
            "bg-gradient-to-t",
            "bg-gradient-to-tr",
            "bg-gradient-to-br",
            "bg-gradient-to-bl",
            "bg-gradient-to-l",
            "bg-gradient-to-tl",
            "bg-linear-to-r",
            "bg-radial",
            "bg-conic",
        ] {
            resolve(&parse(candidate).expect("gradient direction is valid"), &theme, &registry)
                .expect("gradient direction resolves");
        }
    }

    #[test]
    fn rejects_unsafe_arbitrary_values() {
        let registry = UtilityRegistry::new();
        let error = resolve(
            &parse("w-[1rem;display:block]").expect("brackets are structurally valid"),
            &Theme::default(),
            &registry,
        )
        .expect_err("declaration delimiters are unsafe");

        assert_eq!(error.kind(), UtilityErrorKind::InvalidArbitraryValue);
    }

    #[test]
    fn rejects_control_comment_and_style_termination_sequences() {
        for candidate in
            ["w-[1rem\u{0000}]", "w-[1rem\u{0009}]", "w-[1rem/*comment*/]", "w-[1rem</STYLE>]"]
        {
            let error = resolve(
                &parse(candidate).expect("candidate structure is valid"),
                &Theme::default(),
                &UtilityRegistry::default(),
            )
            .expect_err("unsafe CSS value is rejected");
            assert_eq!(error.kind(), UtilityErrorKind::InvalidArbitraryValue);
        }
    }

    #[test]
    fn custom_static_definitions_extend_the_registry() {
        let mut registry = UtilityRegistry::new();
        registry.register(
            "content-center",
            UtilityDefinition::static_declaration("place-content", "center", 63),
        );
        let resolved = resolve(
            &parse("content-center").expect("valid candidate"),
            &Theme::default(),
            &registry,
        )
        .expect("custom utility is registered");

        assert_eq!(resolved.declarations()[0].property(), "place-content");
    }

    #[test]
    fn rejects_unsafe_custom_static_declarations() {
        let mut registry = UtilityRegistry::new();
        registry.register(
            "unsafe",
            UtilityDefinition::static_declaration("display; color", "block", 99),
        );

        let error =
            resolve(&parse("unsafe").expect("candidate is valid"), &Theme::default(), &registry)
                .expect_err("unsafe custom declaration is rejected");

        assert_eq!(error.kind(), UtilityErrorKind::InvalidDeclaration);
        assert!(registry.validate().is_err());
    }

    #[test]
    fn utility_fingerprints_include_utility_kind_and_fields() {
        assert_ne!(
            UtilityDefinition::static_declaration("display", "block", 1).fingerprint(),
            UtilityDefinition::static_declaration("display", "flex", 1).fingerprint()
        );
        assert_ne!(
            UtilityDefinition::static_declaration("display", "block", 1).fingerprint(),
            UtilityDefinition::functional("display", ValueNamespace::Keyword, false, false, 1,)
                .fingerprint()
        );
    }

    #[test]
    fn rejects_unsafe_theme_values_and_property_identifiers() {
        let theme = Theme::builder().color("unsafe", "red; display:block").build();
        let error = resolve(
            &parse("bg-unsafe").expect("candidate is syntactically valid"),
            &theme,
            &UtilityRegistry::default(),
        )
        .expect_err("theme values cannot terminate declarations");
        assert_eq!(error.kind(), UtilityErrorKind::InvalidDeclaration);

        let error = resolve(
            &parse("rounded").expect("default radius candidate is valid"),
            &Theme::builder().radius("DEFAULT", "0px;display:block").build(),
            &UtilityRegistry::default(),
        )
        .expect_err("the default radius token is validated at its sink");
        assert_eq!(error.kind(), UtilityErrorKind::InvalidDeclaration);

        let error = resolve(
            &parse("[1color:red]").expect("arbitrary property structure is valid"),
            &Theme::default(),
            &UtilityRegistry::default(),
        )
        .expect_err("property names must start with a CSS identifier character");
        assert_eq!(error.kind(), UtilityErrorKind::InvalidDeclaration);
    }

    #[test]
    fn escapes_css_punctuation() {
        assert_eq!(escape_class_selector("md:hover:bg-red-500/50"), r".md\:hover\:bg-red-500\/50");
    }

    #[test]
    fn escapes_leading_digit_breakpoints() {
        assert_eq!(escape_class_selector("2xl:p-4"), r".\32 xl\:p-4");
        assert_eq!(escape_class_selector("2xl:grid"), r".\32 xl\:grid");
        assert_eq!(escape_class_selector("2xl"), r".\32 xl");
    }

    #[test]
    fn escapes_lone_dash_and_dash_digit_starts() {
        assert_eq!(escape_class_selector("-"), r".\-");
        assert_eq!(escape_class_selector("-2x"), r".-\32 x");
        assert_eq!(escape_class_selector("-md:p-4"), r".-md\:p-4");
    }

    #[test]
    fn escapes_control_and_null_characters() {
        assert_eq!(escape_class_selector("a\x01b"), ".a\\1 b");
        let nul_escaped = escape_class_selector("a\0b");
        assert!(nul_escaped.starts_with(".a"));
        assert_eq!(nul_escaped.chars().nth(2), Some(char::REPLACEMENT_CHARACTER));
        assert!(nul_escaped.ends_with("b"));
        assert_eq!(escape_class_selector("a\x7fb"), ".a\\7f b");
    }

    #[test]
    fn preserves_non_ascii_identifier_characters() {
        assert_eq!(escape_class_selector("café"), ".café");
        assert_eq!(escape_class_selector("日本語"), ".日本語");
    }

    #[test]
    fn resolves_vnext_layout_typography_and_grid_families() {
        let registry = UtilityRegistry::default();
        let theme = Theme::default();
        for (candidate, property, expected) in [
            ("aspect-square", "aspect-ratio", "1 / 1"),
            ("overflow-hidden", "overflow", "hidden"),
            ("font-bold", "font-weight", "700"),
            ("text-center", "text-align", "center"),
            ("size-4", "width", "1rem"),
            ("col-span-2", "grid-column", "span 2 / span 2"),
            ("opacity-50", "opacity", "50%"),
        ] {
            let resolved =
                resolve(&parse(candidate).expect("candidate is valid"), &theme, &registry)
                    .expect("extended utility is registered");
            assert!(resolved
                .declarations()
                .iter()
                .any(|declaration| declaration.property() == property
                    && declaration.value() == expected));
        }
    }

    #[test]
    fn resolves_interactivity_and_directional_scroll_utilities() {
        let registry = UtilityRegistry::default();
        let theme = Theme::default();
        for (candidate, property, expected) in [
            ("cursor-pointer", "cursor", "pointer"),
            ("touch-pinch-zoom", "touch-action", "pinch-zoom"),
            ("snap-center", "scroll-snap-align", "center"),
            ("scroll-mx-4", "scroll-margin-inline", "1rem"),
            ("-scroll-mt-4", "scroll-margin-top", "-1rem"),
            ("scroll-py-8", "scroll-padding-block", "2rem"),
            ("scroll-pl-2", "scroll-padding-left", "0.5rem"),
        ] {
            let resolved =
                resolve(&parse(candidate).expect("candidate is valid"), &theme, &registry)
                    .expect("interactivity utility is registered");
            assert!(resolved
                .declarations()
                .iter()
                .any(|declaration| declaration.property() == property
                    && declaration.value() == expected));
        }
    }

    #[test]
    fn escaped_parentheses_do_not_unbalance_css_fragments() {
        assert!(!crate::unsafe_css_fragment(r"url(image\)foo)"));
        assert!(crate::unsafe_css_fragment("calc(0.25rem"));
    }

    #[test]
    fn rejects_unbalanced_spacing_fallbacks() {
        let registry = UtilityRegistry::default();
        let theme = Theme::builder().spacing("DEFAULT", "calc(0.25rem").build();
        let error = resolve(&parse("p-5").expect("candidate is valid"), &theme, &registry)
            .expect_err("unbalanced spacing base is rejected");
        assert_eq!(error.kind(), UtilityErrorKind::InvalidDeclaration);
    }

    #[test]
    fn resolves_complete_screen_reader_composites() {
        let registry = UtilityRegistry::default();
        let theme = Theme::default();
        let hidden = resolve(&parse("sr-only").expect("candidate is valid"), &theme, &registry)
            .expect("sr-only is registered");
        for (property, expected) in [
            ("position", "absolute"),
            ("width", "1px"),
            ("height", "1px"),
            ("padding", "0"),
            ("margin", "-1px"),
            ("overflow", "hidden"),
            ("clip-path", "inset(50%)"),
            ("white-space", "nowrap"),
            ("border-width", "0"),
        ] {
            assert!(hidden
                .declarations()
                .iter()
                .any(|declaration| declaration.property() == property
                    && declaration.value() == expected));
        }

        let visible =
            resolve(&parse("not-sr-only").expect("candidate is valid"), &theme, &registry)
                .expect("not-sr-only is registered");
        for (property, expected) in [
            ("position", "static"),
            ("width", "auto"),
            ("height", "auto"),
            ("overflow", "visible"),
            ("clip-path", "none"),
            ("white-space", "normal"),
        ] {
            assert!(visible
                .declarations()
                .iter()
                .any(|declaration| declaration.property() == property
                    && declaration.value() == expected));
        }
    }

    #[test]
    fn resolves_composable_filter_functions() {
        let registry = UtilityRegistry::default();
        let theme = Theme::default();
        let blur = resolve(&parse("blur-md").expect("candidate is valid"), &theme, &registry)
            .expect("blur is registered");
        assert!(blur
            .declarations()
            .iter()
            .any(|declaration| declaration.property() == "--tw-blur"
                && declaration.value() == "blur(12px)"));
        let filter = blur
            .declarations()
            .iter()
            .find(|declaration| declaration.property() == "filter")
            .expect("filter composition is emitted");
        assert!(filter.value().contains("var(--tw-blur,)"));
        assert!(filter.value().contains("var(--tw-brightness,)"));

        for (candidate, variable, function) in [
            ("brightness-50", "--tw-brightness", "brightness(0.5)"),
            ("contrast-125", "--tw-contrast", "contrast(1.25)"),
            ("grayscale", "--tw-grayscale", "grayscale(100%)"),
            ("-hue-rotate-15", "--tw-hue-rotate", "hue-rotate(-15deg)"),
            ("invert-0", "--tw-invert", "invert(0%)"),
            ("saturate-150", "--tw-saturate", "saturate(1.5)"),
            ("sepia", "--tw-sepia", "sepia(100%)"),
        ] {
            let resolved =
                resolve(&parse(candidate).expect("candidate is valid"), &theme, &registry)
                    .expect("filter utility is registered");
            assert!(resolved
                .declarations()
                .iter()
                .any(|declaration| declaration.property() == variable
                    && declaration.value() == function));
        }

        let backdrop =
            resolve(&parse("backdrop-opacity-50").expect("candidate is valid"), &theme, &registry)
                .expect("backdrop filter is registered");
        assert!(backdrop
            .declarations()
            .iter()
            .any(|declaration| declaration.property() == "--tw-backdrop-opacity"
                && declaration.value() == "opacity(0.5)"));
        assert!(backdrop
            .declarations()
            .iter()
            .any(|declaration| declaration.property() == "backdrop-filter"
                && declaration.value().contains("var(--tw-backdrop-opacity,)")));
    }

    #[test]
    fn resolves_composable_drop_shadows() {
        let registry = UtilityRegistry::default();
        let theme = Theme::default();
        for (candidate, expected) in [
            ("drop-shadow", "drop-shadow(0 1px 2px rgb(0 0 0 / 0.1))"),
            ("drop-shadow-md", "drop-shadow(0 4px 3px rgb(0 0 0 / 0.07))"),
            ("drop-shadow-none", " "),
        ] {
            let resolved =
                resolve(&parse(candidate).expect("candidate is valid"), &theme, &registry)
                    .expect("drop-shadow utility is registered");
            assert!(resolved
                .declarations()
                .iter()
                .any(|declaration| declaration.property() == "--tw-drop-shadow"
                    && declaration.value() == expected));
            assert!(resolved
                .declarations()
                .iter()
                .any(|declaration| declaration.property() == "filter"
                    && declaration.value().contains("var(--tw-drop-shadow,)")));
        }
    }

    #[test]
    fn comma_separated_drop_shadows_become_separate_filter_functions() {
        let registry = UtilityRegistry::default();
        let theme = Theme::builder()
            .token("drop-shadow", "md", "0 4px 3px rgb(0 0 0 / 0.07), 0 2px 2px rgb(0 0 0 / 0.06)")
            .build();
        let resolved =
            resolve(&parse("drop-shadow-md").expect("candidate is valid"), &theme, &registry)
                .expect("drop-shadow utility is registered");

        assert!(resolved.declarations().iter().any(|declaration| {
            declaration.property() == "--tw-drop-shadow"
                && declaration.value()
                    == "drop-shadow(0 4px 3px rgb(0 0 0 / 0.07)) drop-shadow(0 2px 2px rgb(0 0 0 / 0.06))"
        }));
    }

    #[test]
    fn wraps_arbitrary_drop_shadow_arguments() {
        let registry = UtilityRegistry::default();
        let theme = Theme::default();
        let resolved = resolve(
            &parse("drop-shadow-[0_4px_8px_#000]").expect("candidate is valid"),
            &theme,
            &registry,
        )
        .expect("arbitrary drop-shadow is valid");

        assert!(resolved.declarations().iter().any(|declaration| {
            declaration.property() == "--tw-drop-shadow"
                && declaration.value() == "drop-shadow(0 4px 8px #000)"
        }));
    }

    #[test]
    fn multibyte_drop_shadow_values_do_not_panic() {
        let registry = UtilityRegistry::default();
        let theme = Theme::default();
        let _ = resolve(
            &parse("drop-shadow-[0_0_var(--aé)]").expect("candidate is valid"),
            &theme,
            &registry,
        );
    }

    #[test]
    fn resolves_composable_inset_shadow_sizes_and_colors() {
        let registry = UtilityRegistry::default();
        let theme = Theme::default();

        let bare = resolve(&parse("inset-shadow").expect("candidate is valid"), &theme, &registry)
            .expect("bare inset shadow resolves");
        assert_eq!(bare.declarations()[0].property(), "--tw-inset-shadow");
        assert!(bare.declarations()[0].value().starts_with("inset 0 2px 4px"));
        assert_eq!(bare.declarations()[2].property(), "box-shadow");
        assert!(bare.declarations()[2].value().contains("var(--tw-inset-shadow,0 0 #0000)"));

        let color =
            resolve(&parse("inset-shadow-red-500").expect("candidate is valid"), &theme, &registry)
                .expect("inset shadow color resolves");
        assert_eq!(color.declarations()[0].property(), "--tw-inset-shadow-color");
        assert_eq!(color.declarations()[0].value(), "#ef4444");
        assert_eq!(color.declarations()[1].value(), "var(--tw-inset-shadow-colored)");

        let modified =
            resolve(&parse("inset-shadow/50").expect("candidate is valid"), &theme, &registry)
                .expect("bare inset shadow accepts opacity modifiers");
        assert_eq!(modified.declarations()[0].property(), "--tw-inset-shadow");
        assert!(modified.declarations()[0].value().contains("color-mix"));

        let arbitrary = resolve(
            &parse("inset-shadow-[0_2px_4px_#000]").expect("candidate is valid"),
            &theme,
            &registry,
        )
        .expect("arbitrary inset shadow resolves");
        assert!(arbitrary.declarations()[0].value().starts_with("inset 0 2px 4px"));

        let custom = resolve(
            &parse("inset-shadow-(--depth)").expect("candidate is valid"),
            &theme,
            &registry,
        )
        .expect("custom-property inset shadow resolves");
        assert_eq!(custom.declarations()[0].value(), "var(--depth)");
        assert_eq!(custom.declarations()[1].value(), "var(--depth)");

        let variable_offset = resolve(
            &parse("inset-shadow-[var(--x)_2px_4px_#000]").expect("candidate is valid"),
            &theme,
            &registry,
        )
        .expect("variable-offset inset shadow resolves");
        assert!(variable_offset.declarations()[0].value().starts_with("inset var(--x)"));

        let trailing_inset = resolve(
            &parse("inset-shadow-[var(--x)_2px_4px_#000_inset]").expect("candidate is valid"),
            &theme,
            &registry,
        )
        .expect("trailing inset keyword is preserved");
        assert!(!trailing_inset.declarations()[0].value().starts_with("inset inset"));
    }

    #[test]
    fn resolves_text_shadow_scale_and_arbitrary_values() {
        let registry = UtilityRegistry::default();
        let theme = Theme::default();
        for (candidate, expected) in [
            ("text-shadow", "0 2px 4px rgb(0 0 0 / 0.2)"),
            ("text-shadow-sm", "0 1px 2px rgb(0 0 0 / 0.2)"),
            ("text-shadow-none", "none"),
            ("text-shadow-[0_1px_2px_red]", "0 1px 2px red"),
        ] {
            let resolved =
                resolve(&parse(candidate).expect("candidate is valid"), &theme, &registry)
                    .expect("text-shadow utility is registered");
            assert_eq!(resolved.declarations()[0].property(), "--tw-text-shadow");
            let expected_variable = if expected == "none" { "0 0 #0000" } else { expected };
            assert_eq!(resolved.declarations()[0].value(), expected_variable);
            assert!(resolved
                .declarations()
                .iter()
                .any(|declaration| declaration.property() == "text-shadow"
                    && declaration.value() == "var(--tw-text-shadow,0 0 #0000)"));
        }
    }

    #[test]
    fn text_shadow_colors_compose_through_custom_properties() {
        let theme = Theme::builder().color("shadow-500", "#123456").build();
        let registry = UtilityRegistry::default();
        let resolved =
            resolve(&parse("text-shadow-500").expect("candidate is valid"), &theme, &registry)
                .expect("legacy shadow color token remains a text-shadow color");
        assert_eq!(resolved.declarations()[0].property(), "--tw-text-shadow-color");
        assert_eq!(resolved.declarations()[0].value(), "#123456");
        assert_eq!(resolved.declarations()[1].value(), "var(--tw-text-shadow-colored)");

        let resolved = resolve(
            &parse("text-shadow-red-500").expect("candidate is valid"),
            &Theme::default(),
            &registry,
        )
        .expect("theme color composes with text shadows");
        assert_eq!(resolved.declarations()[0].value(), "#ef4444");

        let typed = resolve(
            &parse("text-shadow-[color:red]").expect("candidate is valid"),
            &Theme::default(),
            &registry,
        )
        .expect("typed text-shadow color resolves");
        assert_eq!(typed.declarations()[0].property(), "--tw-text-shadow-color");

        let arbitrary = resolve(
            &parse("text-shadow-[0_1px_2px_red]").expect("candidate is valid"),
            &Theme::default(),
            &registry,
        )
        .expect("arbitrary named-color shadow resolves");
        assert!(arbitrary.declarations()[1].value().contains("var(--tw-text-shadow-color)"));

        let modified = resolve(
            &parse("text-shadow-[0_1px_2px_#000]/50").expect("candidate is valid"),
            &Theme::default(),
            &registry,
        )
        .expect("hex shadow accepts alpha modifiers");
        assert!(modified.declarations()[0].value().contains("color-mix"));
    }

    #[test]
    fn resolves_composable_box_shadow_colors() {
        let registry = UtilityRegistry::default();
        let theme = Theme::default();

        let size = resolve(&parse("shadow-md").expect("shadow size is valid"), &theme, &registry)
            .expect("shadow size resolves");
        assert_eq!(size.declarations()[0].value(), "0 4px 6px -1px rgb(0 0 0 / 0.1)");
        let variant_size = resolve(
            &parse("hover:shadow-md").expect("variant shadow size is valid"),
            &theme,
            &registry,
        )
        .expect("variant shadow size resolves");
        assert_eq!(
            variant_size.declarations()[0].value(),
            "0 4px 6px -1px var(--tw-shadow-color, rgb(0 0 0 / 0.1))"
        );
        assert_eq!(size.declarations()[1].property(), "--tw-shadow-colored");
        assert_eq!(size.declarations()[1].value(), "0 4px 6px -1px var(--tw-shadow-color)");
        let uppercase_theme = Theme::builder().shadow("md", "0 1px 2px RGB(0 0 0 / 0.2)").build();
        let uppercase = resolve(
            &parse("shadow-md").expect("shadow size is valid"),
            &uppercase_theme,
            &registry,
        )
        .expect("uppercase rgb shadow resolves");
        assert!(uppercase.declarations()[0].value().contains("RGB(0 0 0 / 0.2)"));
        assert!(uppercase.declarations()[1].value().contains("var(--tw-shadow-color)"));

        let color =
            resolve(&parse("shadow-red-500").expect("shadow color is valid"), &theme, &registry)
                .expect("named shadow color resolves");
        assert_eq!(color.order(), 182);
        assert_eq!(color.declarations()[0].property(), "--tw-shadow-color");
        assert_eq!(color.declarations()[0].value(), "#ef4444");
        assert_eq!(color.declarations()[1].value(), "var(--tw-shadow-colored)");

        let alpha = resolve(
            &parse("shadow-red-500/50").expect("alpha shadow color is valid"),
            &theme,
            &registry,
        )
        .expect("alpha modifier resolves");
        assert_eq!(alpha.declarations()[0].value(), "color-mix(in srgb, #ef4444 50%, transparent)");

        let typed = resolve(
            &parse("shadow-(color:--edge)").expect("typed shadow color is valid"),
            &theme,
            &registry,
        )
        .expect("typed custom-property shadow color resolves");
        assert_eq!(typed.declarations()[0].value(), "var(--edge)");

        let hex = resolve(
            &parse("shadow-[0_1px_4px_#000]").expect("hex shadow is valid"),
            &theme,
            &registry,
        )
        .expect("hex shadow resolves");
        assert_eq!(hex.declarations()[0].value(), "0 1px 4px #000");
        assert_eq!(hex.declarations()[1].value(), "0 1px 4px var(--tw-shadow-color)");
    }

    #[test]
    fn optional_raw_functional_values_do_not_use_literal_defaults() {
        let mut registry = UtilityRegistry::new();
        registry.register(
            "optionalraw",
            UtilityDefinition::functional("display", ValueNamespace::Raw, false, false, 1),
        );

        let error = resolve(
            &parse("optionalraw").expect("candidate is valid"),
            &Theme::default(),
            &registry,
        )
        .expect_err("raw values have no theme DEFAULT token");
        assert_eq!(error.kind(), UtilityErrorKind::MissingValue);
    }

    #[test]
    fn text_shadow_descriptor_marks_value_optional() {
        assert!(
            !UtilityRegistry::default()
                .descriptor("text-shadow")
                .expect("text-shadow descriptor exists")
                .value_schema
                .required
        );
    }

    #[test]
    fn custom_text_shadow_properties_do_not_use_builtin_color_fallback() {
        let theme = Theme::builder().color("shadow-500", "#123456").build();
        let mut registry = UtilityRegistry::new();
        registry.register(
            "customshadow",
            UtilityDefinition::functional("text-shadow", ValueNamespace::Raw, true, false, 1),
        );
        let resolved = resolve(
            &parse("customshadow-[0_1px_2px_red]").expect("candidate is valid"),
            &theme,
            &registry,
        )
        .expect("custom text-shadow utility resolves independently");

        assert_eq!(resolved.declarations()[0].property(), "text-shadow");
    }

    #[test]
    fn raw_functional_descriptor_reports_effective_required_value() {
        let mut registry = UtilityRegistry::new();
        registry.register(
            "optionalraw",
            UtilityDefinition::functional("display", ValueNamespace::Raw, false, false, 1),
        );

        assert!(
            registry.descriptor("optionalraw").expect("descriptor exists").value_schema.required
        );
    }

    #[test]
    fn resolves_composable_transform_operations() {
        let registry = UtilityRegistry::default();
        let theme = Theme::default();
        for (candidate, property, expected) in [
            ("translate-x-4", "--tw-translate-x", "1rem"),
            ("-translate-y-1/2", "--tw-translate-y", "-50%"),
            ("translate-z-8", "--tw-translate-z", "2rem"),
            ("translate-z-[var(--depth,50%)]", "--tw-translate-z", "var(--depth,50%)"),
            ("rotate-x-45", "--tw-rotate-x", "45deg"),
            ("rotate-z-[0.25turn]", "--tw-rotate-z", "0.25turn"),
            ("scale-50", "--tw-scale-x", "0.5"),
            ("-scale-50", "--tw-scale-x", "-0.5"),
            ("translate-full", "--tw-translate-x", "100%"),
            ("-translate-full", "--tw-translate-x", "-100%"),
            ("scale-x-[150%]", "--tw-scale-x", "1.5"),
            ("scale-z-110", "--tw-scale-z", "1.1"),
            ("translate-[10px_20px]", "--tw-translate-x", "10px"),
            ("scale-[1.2_1.5]", "--tw-scale-x", "1.2"),
            ("scale-[1.2_var(--scale-y)]", "--tw-scale-x", "1.2"),
            ("-translate-[10px_20px]", "--tw-translate-x", "-10px"),
            ("-skew-y-6", "--tw-skew-y", "-6deg"),
        ] {
            let resolved =
                resolve(&parse(candidate).expect("candidate is valid"), &theme, &registry)
                    .expect("transform utility is registered");
            assert!(resolved
                .declarations()
                .iter()
                .any(|declaration| declaration.property() == property
                    && declaration.value() == expected));
            assert!(resolved
                .declarations()
                .iter()
                .any(|declaration| declaration.property() == "transform"
                    && declaration.value().contains("translate3d(")
                    && declaration.value().contains("scale3d(")));
        }

        for (candidate, property, expected) in [
            ("translate-x-[length:2rem]", "--tw-translate-x", "2rem"),
            ("rotate-x-[angle:0.5turn]", "--tw-rotate-x", "0.5turn"),
            ("scale-x-[number:1.5]", "--tw-scale-x", "1.5"),
        ] {
            let resolved =
                resolve(&parse(candidate).expect("candidate is valid"), &theme, &registry)
                    .expect("typed transform value resolves");
            assert!(resolved
                .declarations()
                .iter()
                .any(|declaration| declaration.property() == property
                    && declaration.value() == expected));
        }

        assert_eq!(
            resolve(&parse("transform-3d").expect("candidate is valid"), &theme, &registry)
                .expect("transform style resolves")
                .declarations()[0]
                .value(),
            "preserve-3d"
        );
        assert_eq!(
            resolve(&parse("transform-flat").expect("candidate is valid"), &theme, &registry)
                .expect("transform style resolves")
                .declarations()[0]
                .value(),
            "flat"
        );

        let uniform = resolve(&parse("scale-50").expect("candidate is valid"), &theme, &registry)
            .expect("scale resolves");
        assert!(uniform
            .declarations()
            .iter()
            .any(|declaration| declaration.property() == "--tw-scale-y"
                && declaration.value() == "0.5"));

        let translate = resolve(
            &parse("translate-[10px_20px]").expect("candidate is valid"),
            &theme,
            &registry,
        )
        .expect("two-axis translate resolves");
        assert!(translate
            .declarations()
            .iter()
            .any(|declaration| declaration.property() == "--tw-translate-y"
                && declaration.value() == "20px"));
        let scale =
            resolve(&parse("scale-[1.2_1.5]").expect("candidate is valid"), &theme, &registry)
                .expect("two-axis scale resolves");
        assert!(scale
            .declarations()
            .iter()
            .any(|declaration| declaration.property() == "--tw-scale-y"
                && declaration.value() == "1.5"));
        let mixed_scale = resolve(
            &parse("scale-[1.2_var(--scale-y)]").expect("candidate is valid"),
            &theme,
            &registry,
        )
        .expect("mixed function scale resolves");
        assert!(mixed_scale
            .declarations()
            .iter()
            .any(|declaration| declaration.property() == "--tw-scale-y"
                && declaration.value() == "var(--scale-y)"));
    }

    #[test]
    fn rejects_invalid_transform_values() {
        for candidate in [
            "rotate-[10px]",
            "skew-x-1/2",
            "translate-z-1/2",
            "translate-z-[50%]",
            "translate-z-[calc(50%_-_1rem)]",
            "translate-x-[10px_20px]",
            "scale-x-[1.2_1.5]",
        ] {
            assert!(resolve(
                &parse(candidate).expect("candidate is valid"),
                &Theme::default(),
                &UtilityRegistry::default(),
            )
            .is_err());
        }
    }

    #[test]
    fn resolves_perspective_keywords_and_arbitrary_lengths() {
        let registry = UtilityRegistry::default();
        let theme = Theme::default();
        for (candidate, expected) in [
            ("perspective-none", "none"),
            ("perspective-normal", "500px"),
            ("perspective-[20rem]", "20rem"),
            ("perspective-[50vmin]", "50vmin"),
            ("perspective-[10cm]", "10cm"),
            ("perspective-[30cqw]", "30cqw"),
        ] {
            let resolved =
                resolve(&parse(candidate).expect("candidate is valid"), &theme, &registry)
                    .expect("perspective utility is registered");
            assert!(resolved
                .declarations()
                .iter()
                .any(|declaration| declaration.property() == "perspective"
                    && declaration.value() == expected));
        }
    }

    #[test]
    fn rejects_invalid_perspective_lengths() {
        for candidate in ["perspective-[50%]", "perspective-[-20px]"] {
            assert!(resolve(
                &parse(candidate).expect("candidate is valid"),
                &Theme::default(),
                &UtilityRegistry::default(),
            )
            .is_err());
        }
    }

    #[test]
    fn rejects_negative_non_angle_filters() {
        let registry = UtilityRegistry::default();
        let theme = Theme::default();
        let error =
            resolve(&parse("-brightness-50").expect("candidate is valid"), &theme, &registry)
                .expect_err("negative brightness is unsupported");
        assert_eq!(error.kind(), UtilityErrorKind::UnsupportedNegative);
    }

    #[test]
    fn rejects_unitless_arbitrary_filter_lengths() {
        let registry = UtilityRegistry::default();
        let theme = Theme::default();
        let error = resolve(&parse("blur-[2]").expect("candidate is valid"), &theme, &registry)
            .expect_err("unitless nonzero blur radius is invalid");
        assert_eq!(error.kind(), UtilityErrorKind::InvalidValue);
        for valid in ["blur-[2px]", "blur-[2cqw]", "blur-[2PX]"] {
            assert!(resolve(&parse(valid).expect("candidate is valid"), &theme, &registry).is_ok());
        }
    }

    #[test]
    fn resolves_typography_layout_and_composite_coverage() {
        let registry = UtilityRegistry::default();
        let theme = Theme::default();
        for (candidate, property, expected) in [
            ("gap-x-4", "column-gap", "1rem"),
            ("leading-4", "line-height", "1rem"),
            ("indent-4", "text-indent", "1rem"),
            ("outline-width-2", "outline-width", "2px"),
            ("outline-offset-2", "outline-offset", "2px"),
            ("stroke-width-2", "stroke-width", "2px"),
            ("box-decoration-clone", "box-decoration-break", "clone"),
        ] {
            let resolved =
                resolve(&parse(candidate).expect("candidate is valid"), &theme, &registry)
                    .expect("utility coverage is registered");
            assert!(resolved
                .declarations()
                .iter()
                .any(|declaration| declaration.property() == property
                    && declaration.value() == expected));
        }

        let negative_offset = resolve(
            &parse("-outline-offset-[var(--offset)]").expect("candidate is valid"),
            &theme,
            &registry,
        )
        .expect("negative arbitrary outline offset is registered");
        assert_eq!(negative_offset.declarations()[0].value(), "calc(-1 * var(--offset))");

        let gap = resolve(&parse("gap-4").expect("candidate is valid"), &theme, &registry)
            .expect("gap is registered");
        let gap_x = resolve(&parse("gap-x-4").expect("candidate is valid"), &theme, &registry)
            .expect("directional gap is registered");
        assert!(gap.order() < gap_x.order());

        let clamped =
            resolve(&parse("line-clamp-3").expect("candidate is valid"), &theme, &registry)
                .expect("line-clamp is registered");
        for (property, expected) in [
            ("overflow", "hidden"),
            ("display", "-webkit-box"),
            ("-webkit-box-orient", "vertical"),
            ("-webkit-line-clamp", "3"),
        ] {
            assert!(clamped
                .declarations()
                .iter()
                .any(|declaration| declaration.property() == property
                    && declaration.value() == expected));
        }

        let truncate = resolve(&parse("truncate").expect("candidate is valid"), &theme, &registry)
            .expect("truncate is registered");
        for (property, expected) in
            [("overflow", "hidden"), ("text-overflow", "ellipsis"), ("white-space", "nowrap")]
        {
            assert!(truncate
                .declarations()
                .iter()
                .any(|declaration| declaration.property() == property
                    && declaration.value() == expected));
        }
    }

    #[test]
    fn resolves_custom_property_value_references() {
        let registry = UtilityRegistry::default();
        let theme = Theme::default();
        for (candidate, property, expected) in [
            ("bg-(--brand)", "background-color", "var(--brand)"),
            ("p-(--gap)", "padding", "var(--gap)"),
            ("w-(--width)", "width", "var(--width)"),
            ("text-(length:--size)", "font-size", "var(--size)"),
            ("rounded-(--radius)", "border-radius", "var(--radius)"),
            ("opacity-(--alpha)", "opacity", "var(--alpha)"),
            ("bg-(image:--hero)", "background-image", "var(--hero)"),
            ("border-(length:--border-width)", "border-width", "var(--border-width)"),
        ] {
            let resolved =
                resolve(&parse(candidate).expect("candidate is valid"), &theme, &registry)
                    .expect("custom property reference resolves");
            assert!(resolved
                .declarations()
                .iter()
                .any(|declaration| declaration.property() == property
                    && declaration.value() == expected));
        }

        let shadow = resolve(
            &parse("shadow-(--shadow)").expect("shadow custom property is valid"),
            &theme,
            &registry,
        )
        .expect("shadow custom property resolves");
        assert!(shadow
            .declarations()
            .iter()
            .any(|declaration| declaration.property() == "--tw-shadow"
                && declaration.value() == "var(--shadow)"));

        let ease = resolve(
            &parse("ease-(--ease)").expect("ease custom property is valid"),
            &theme,
            &registry,
        )
        .expect("ease custom property resolves");
        assert_eq!(ease.declarations()[0].property(), "transition-timing-function");
        assert_eq!(ease.declarations()[0].value(), "var(--ease)");

        let ring = resolve(
            &parse("ring-(color:--ring-color)").expect("ring color is valid"),
            &theme,
            &registry,
        )
        .expect("typed ring custom property resolves");
        assert!(ring
            .declarations()
            .iter()
            .any(|declaration| declaration.property() == "--tw-ring-color"
                && declaration.value() == "var(--ring-color)"));

        let alpha = resolve(
            &parse("bg-(--brand)/(--alpha)").expect("alpha custom property is valid"),
            &theme,
            &registry,
        )
        .expect("custom property alpha modifier resolves");
        assert!(alpha.declarations()[0].value().contains("var(--alpha)"));
    }

    #[test]
    fn converts_number_hinted_custom_properties_to_pixel_lengths() {
        let registry = UtilityRegistry::default();
        let theme = Theme::default();
        let width = resolve(
            &parse("outline-width-(number:--width)").expect("candidate is valid"),
            &theme,
            &registry,
        )
        .expect("number-hinted custom property resolves");
        assert_eq!(width.declarations()[0].value(), "calc(var(--width) * 1px)");

        let offset = resolve(
            &parse("-outline-offset-(number:--offset)").expect("candidate is valid"),
            &theme,
            &registry,
        )
        .expect("negative number-hinted custom property resolves");
        assert_eq!(offset.declarations()[0].value(), "calc(-1 * calc(var(--offset) * 1px))");
    }

    #[test]
    fn prefers_theme_colors_for_non_blend_bg_blend_names() {
        let registry = UtilityRegistry::default();
        let theme = Theme::builder().color("blend-blue", "rgb(0 0 255)").build();
        let color =
            resolve(&parse("bg-blend-blue").expect("candidate is valid"), &theme, &registry)
                .expect("blend-prefixed theme color resolves");
        assert_eq!(color.declarations()[0].property(), "background-color");
        assert_eq!(color.declarations()[0].value(), "rgb(0 0 255)");
    }

    #[test]
    fn resolves_compound_family_custom_property_values() {
        let theme = Theme::default();
        let registry = UtilityRegistry::default();
        let blend =
            resolve(&parse("bg-blend-(--blend)").expect("candidate is valid"), &theme, &registry)
                .expect("background blend custom property resolves");
        assert_eq!(blend.declarations()[0].property(), "background-blend-mode");
        assert_eq!(blend.declarations()[0].value(), "var(--blend)");

        let named =
            resolve(&parse("bg-blend-multiply").expect("candidate is valid"), &theme, &registry)
                .expect("named compound blend resolves");
        assert_eq!(named.declarations()[0].value(), "multiply");

        let mut custom_registry = UtilityRegistry::default();
        custom_registry.register(
            "example-compound",
            UtilityDefinition::functional(
                "example-property",
                ValueNamespace::Raw,
                true,
                false,
                900,
            ),
        );
        let custom = resolve(
            &parse("example-compound-(--value)").expect("candidate is valid"),
            &theme,
            &custom_registry,
        )
        .expect("user-registered compound custom property resolves");
        assert_eq!(custom.declarations()[0].value(), "var(--value)");
    }

    #[test]
    fn composes_gradient_and_edge_mask_utilities() {
        let registry = UtilityRegistry::default();
        let theme = Theme::default();

        let linear =
            resolve(&parse("mask-linear-45").expect("candidate is valid"), &theme, &registry)
                .expect("linear mask resolves");
        assert!(linear.declarations().iter().any(|declaration| {
            declaration.property() == "--tw-mask-linear-position"
                && declaration.value() == "calc(1deg * 45)"
        }));

        let stop = resolve(
            &parse("mask-linear-from-red-500").expect("candidate is valid"),
            &theme,
            &registry,
        )
        .expect("color stop resolves");
        assert!(stop.declarations().iter().any(|declaration| {
            declaration.property() == "--tw-mask-linear-from-color"
                && declaration.value() == "#ef4444"
        }));

        let radial =
            resolve(&parse("mask-radial-from-50%").expect("candidate is valid"), &theme, &registry)
                .expect("radial stop resolves");
        assert!(radial.declarations().iter().any(|declaration| {
            declaration.property() == "--tw-mask-radial-from-position"
                && declaration.value() == "50%"
        }));

        let edge = resolve(&parse("mask-x-to-20%").expect("candidate is valid"), &theme, &registry)
            .expect("edge stop resolves");
        for property in ["--tw-mask-right-to-position", "--tw-mask-left-to-position"] {
            assert!(edge.declarations().iter().any(|declaration| {
                declaration.property() == property && declaration.value() == "20%"
            }));
        }

        let named_color = resolve(
            &parse("mask-linear-from-[red]/50").expect("candidate is valid"),
            &theme,
            &registry,
        )
        .expect("arbitrary named color resolves as a color");
        assert!(named_color.declarations().iter().any(|declaration| {
            declaration.property() == "--tw-mask-linear-from-color"
                && declaration.value().contains("color-mix")
        }));

        let edge =
            resolve(&parse("mask-t-from-10%").expect("candidate is valid"), &theme, &registry)
                .expect("single-edge mask resolves");
        assert!(edge.declarations().iter().any(|declaration| {
            declaration.property() == "--tw-mask-top-composite"
                && declaration.value() == "var(--tw-mask-composite,intersect)"
        }));
        let linear_only =
            resolve(&parse("mask-linear-from-25%").expect("candidate is valid"), &theme, &registry)
                .expect("linear mask resolves");
        let edge_image = edge
            .declarations()
            .iter()
            .find(|declaration| declaration.property() == "mask-image")
            .expect("edge mask image exists");
        let linear_image = linear_only
            .declarations()
            .iter()
            .find(|declaration| declaration.property() == "mask-image")
            .expect("linear mask image exists");
        assert_eq!(edge_image.value(), linear_image.value());
        assert!(linear_image.value().contains("--tw-mask-top"));

        let radial_stops =
            resolve(&parse("mask-radial-from-50%").expect("candidate is valid"), &theme, &registry)
                .expect("radial mask stop resolves");
        assert!(radial_stops.declarations().iter().any(|declaration| {
            declaration.property() == "--tw-mask-radial-stops"
                && declaration.value().contains("var(--tw-mask-radial-shape, )")
        }));

        let standalone =
            resolve(&parse("mask-linear-45").expect("candidate is valid"), &theme, &registry)
                .expect("standalone linear mask resolves");
        assert!(standalone.declarations().iter().any(|declaration| {
            declaration.property() == "--tw-mask-linear"
                && declaration.value().contains("black 0%, transparent 100%")
        }));

        let custom = resolve(
            &parse("mask-conic-to-(color:--edge-color)").expect("candidate is valid"),
            &theme,
            &registry,
        )
        .expect("typed custom-property color resolves");
        assert!(custom.declarations().iter().any(|declaration| {
            declaration.property() == "--tw-mask-conic-to-color"
                && declaration.value() == "var(--edge-color)"
        }));
    }

    #[test]
    fn mask_regressions_preserve_repeat_images_and_decoding() {
        let registry = UtilityRegistry::default();
        let theme = Theme::default();
        for candidate in ["mask-repeat", "mask-repeat-(--repeat)", "mask-repeat-[no-repeat,repeat]"]
        {
            assert!(resolve(&parse(candidate).unwrap(), &theme, &registry).is_ok(), "{candidate}");
        }
        let circle = resolve(&parse("mask-circle").unwrap(), &theme, &registry).unwrap();
        assert_eq!(circle.declarations()[0].value(), "circle");
        let image = resolve(
            &parse("mask-[image-set(url(mask.png)_1x,url(mask@2x.png)_2x)]").unwrap(),
            &theme,
            &registry,
        )
        .unwrap();
        assert!(image.declarations()[0].value().contains("url(mask.png) 1x"));
    }

    #[test]
    fn accepts_escaped_semicolons_inside_mask_urls() {
        let resolved = resolve(
            &parse(r"mask-[url(mask\;small.png)]").unwrap(),
            &Theme::default(),
            &UtilityRegistry::default(),
        )
        .unwrap();
        assert!(resolved.declarations()[0].value().contains(r"mask\;small.png"));
    }

    #[test]
    fn resolves_mask_image_and_clip_utilities() {
        let registry = UtilityRegistry::default();
        let theme = Theme::default();
        for (candidate, property, expected) in [
            ("mask-none", "mask-image", "none"),
            ("mask-alpha", "mask-mode", "alpha"),
            ("mask-cover", "mask-size", "cover"),
            ("mask-top-left", "mask-position", "left top"),
            ("mask-no-repeat", "mask-repeat", "no-repeat"),
            ("mask-no-clip", "mask-clip", "no-clip"),
            ("mask-[url(mask.png)]", "mask-image", "url(mask.png)"),
            ("mask-(--image)", "mask-image", "var(--image)"),
            ("mask-clip-border", "mask-clip", "border-box"),
            ("mask-clip-(--clip)", "mask-clip", "var(--clip)"),
        ] {
            let resolved =
                resolve(&parse(candidate).expect("candidate is valid"), &theme, &registry)
                    .expect("mask utility resolves");
            assert_eq!(resolved.declarations()[0].property(), property);
            assert_eq!(resolved.declarations()[0].value(), expected);
        }

        let custom = resolve(
            &parse("mask-[url(a.png),url(b.png)]").expect("candidate is valid"),
            &theme,
            &registry,
        )
        .expect("custom mask resolves");
        assert!(!custom
            .declarations()
            .iter()
            .any(|declaration| declaration.property() == "mask-composite"));
        assert!(custom.declarations().iter().any(|declaration| {
            declaration.property() == "--tw-mask-composite-layers"
                && declaration.value() == "var(--tw-mask-composite,add)"
        }));
        let reverted =
            resolve(&parse("mask-[revert-layer]").expect("candidate is valid"), &theme, &registry)
                .expect("reverting mask resolves");
        assert!(!reverted
            .declarations()
            .iter()
            .any(|declaration| declaration.property() == "--tw-mask-composite-layers"));
        assert!(reverted.declarations().iter().any(|declaration| {
            declaration.property() == "mask-composite" && declaration.value() == "revert-layer"
        }));

        let add = resolve(&parse("mask-add").expect("candidate is valid"), &theme, &registry)
            .expect("mask composite utility resolves");
        assert_eq!(add.declarations()[0].property(), "mask-composite");
        assert_eq!(add.declarations()[0].value(), "var(--tw-mask-composite-layers,add)");
        assert_eq!(add.declarations()[1].property(), "--tw-mask-composite");
        assert_eq!(add.declarations()[1].value(), "add");
    }

    #[test]
    fn rejects_function_like_css_smuggling_in_runtime_values() {
        let registry = UtilityRegistry::default();
        let theme = Theme::default();
        for candidate in [
            "bg-red-500/[calc(1);color:red;calc(2)]",
            "order-[calc(1);color:red;calc(2)]",
            "line-clamp-[calc(1);color:red;calc(2)]",
        ] {
            let parsed = parse(candidate).expect("smuggling candidate parses structurally");
            assert!(resolve(&parsed, &theme, &registry).is_err(), "{candidate} must be rejected");
        }
    }

    #[test]
    fn preserves_raw_blend_values_and_rejects_negative_blend_colors() {
        let registry = UtilityRegistry::default();
        let theme = Theme::builder().color("blend-blue", "rgb(0 0 255)").build();
        let uppercase =
            resolve(&parse("bg-blend-MULTIPLY").expect("candidate is valid"), &theme, &registry)
                .expect("case-insensitive blend mode resolves");
        assert_eq!(uppercase.declarations()[0].property(), "background-blend-mode");
        assert_eq!(uppercase.declarations()[0].value(), "MULTIPLY");

        let arbitrary = resolve(
            &parse("bg-blend-[var(--mode)]").expect("candidate is valid"),
            &theme,
            &registry,
        )
        .expect("arbitrary blend mode resolves");
        assert_eq!(arbitrary.declarations()[0].value(), "var(--mode)");

        let negative = parse("-bg-blend-blue").expect("candidate is valid");
        assert!(resolve(&negative, &theme, &registry).is_err());
    }

    #[test]
    fn consumes_color_modifiers_and_decodes_arbitrary_properties() {
        let registry = UtilityRegistry::default();
        let color = resolve(
            &parse("bg-red-500/50").expect("candidate is valid"),
            &Theme::default(),
            &registry,
        )
        .expect("alpha modifier is supported");
        assert_eq!(color.modifier().map(|value| value.css()), Some("50%"));
        assert!(color.declarations()[0].value().contains("50%"));

        let property = resolve(
            &parse("[color:light-dark(#000,_#fff)]").expect("arbitrary property is valid"),
            &Theme::default(),
            &registry,
        )
        .expect("arbitrary property is safe");
        assert_eq!(property.declarations()[0].property(), "color");
        assert_eq!(property.declarations()[0].value(), "light-dark(#000, #fff)");
    }

    #[test]
    fn typed_color_values_select_semantic_background_image_lowering() {
        let resolved = resolve(
            &parse("bg-[image:url('/hero_art.png')]").expect("candidate is valid"),
            &Theme::default(),
            &UtilityRegistry::default(),
        )
        .expect("typed background image is supported");

        assert_eq!(resolved.declarations()[0].property(), "background-image");
        assert_eq!(resolved.declarations()[0].value(), "url('/hero_art.png')");
        assert!(resolve(
            &parse("bg-[length:2rem]").expect("candidate is valid"),
            &Theme::default(),
            &UtilityRegistry::default(),
        )
        .is_err());
        assert!(resolve(
            &parse("w-[color:red]").expect("candidate is valid"),
            &Theme::default(),
            &UtilityRegistry::default(),
        )
        .is_err());
    }

    #[test]
    fn consumes_shadow_alpha_modifiers_and_exposes_modifier_metadata() {
        let registry = UtilityRegistry::new();
        let resolved = resolve(
            &parse("shadow-xl/30").expect("shadow modifier is syntactically valid"),
            &Theme::default(),
            &registry,
        )
        .expect("shadow alpha modifier is supported");

        assert!(resolved.declarations()[0]
            .value()
            .contains("color-mix(in srgb, rgb(0 0 0 / 0.1) 30%, transparent)"));
        assert_eq!(
            registry
                .descriptor("shadow-xl")
                .expect("shadow descriptor exists")
                .modifier_schema
                .kind,
            super::ModifierKind::UtilitySpecific
        );
    }

    #[test]
    fn theme_overrides_backed_static_families() {
        let theme = Theme::builder()
            .font_size("lg", "2rem")
            .font_family("sans", "Custom Sans")
            .line_height("tight", "1.1")
            .shadow("xl", "0 0 4px #000")
            .build();
        let registry = UtilityRegistry::default();

        assert_eq!(
            resolve(&parse("text-lg").expect("text size is valid"), &theme, &registry)
                .expect("text size resolves")
                .declarations()[0]
                .value(),
            "2rem"
        );
        assert_eq!(
            resolve(&parse("font-sans").expect("font family is valid"), &theme, &registry)
                .expect("font family resolves")
                .declarations()[0]
                .value(),
            "Custom Sans"
        );
        assert_eq!(
            resolve(&parse("leading-tight").expect("line height is valid"), &theme, &registry)
                .expect("line height resolves")
                .declarations()[0]
                .value(),
            "1.1"
        );
    }

    #[test]
    fn composite_utilities_expose_variable_dependencies() {
        assert!(UtilityRegistry::default().contains("bg-gradient-to-r"));
        let parsed = parse("bg-gradient-to-r").expect("composite candidate is valid");
        assert_eq!(parsed.utility().raw(), "bg-gradient-to-r");
        assert_eq!(parsed.utility().family(), "bg");
        assert!(matches!(
            UtilityRegistry::default().get(parsed.utility().raw()),
            Some(UtilityDefinition::Composite { .. })
        ));
        let resolved = resolve(&parsed, &Theme::default(), &UtilityRegistry::default())
            .expect("gradient utility is registered");
        let image = resolved
            .declarations()
            .iter()
            .find(|declaration| declaration.property() == "background-image")
            .expect("gradient image declaration is present");
        assert_eq!(image.dependencies()[0].name, "--tw-gradient-stops");
        let descriptor = UtilityRegistry::default()
            .descriptor("bg-gradient-to-r")
            .expect("descriptor is registered");
        assert_eq!(
            descriptor.dependencies,
            vec![
                "--tw-gradient-from",
                "--tw-gradient-from-position",
                "--tw-gradient-stops",
                "--tw-gradient-to",
                "--tw-gradient-to-position",
                "--tw-gradient-via-stops",
            ]
        );
    }

    #[test]
    fn unsupported_modifiers_are_reported_instead_of_dropped() {
        let error = resolve(
            &parse("p-4/2").expect("candidate is syntactically valid"),
            &Theme::default(),
            &UtilityRegistry::default(),
        )
        .expect_err("padding does not define a modifier");
        assert_eq!(error.kind(), UtilityErrorKind::UnsupportedModifier);
    }
    #[test]
    fn resolves_composable_ring_utilities() {
        let registry = UtilityRegistry::default();
        let theme = Theme::default();

        let ring = resolve(&parse("ring").expect("ring is valid"), &theme, &registry)
            .expect("bare ring resolves");
        assert_eq!(ring.declarations()[0].property(), "--tw-ring-width");
        assert_eq!(ring.declarations()[0].value(), "3px");
        assert_eq!(ring.declarations()[1].property(), "box-shadow");
        let descriptor = registry.descriptor("ring").expect("ring descriptor exists");
        assert!(descriptor
            .emitted_properties
            .iter()
            .any(|property| property.as_str() == "--tw-ring-color"));
        assert!(!descriptor.modifier_schema.required);

        let ring_4 = resolve(&parse("ring-4").expect("ring width is valid"), &theme, &registry)
            .expect("numeric ring width resolves");
        assert_eq!(ring_4.declarations()[0].value(), "4px");

        let arbitrary = resolve(
            &parse("ring-[0.5rem]").expect("arbitrary ring width is valid"),
            &theme,
            &registry,
        )
        .expect("arbitrary ring width resolves");
        assert_eq!(arbitrary.declarations()[0].value(), "0.5rem");

        let color =
            resolve(&parse("ring-red-500/50").expect("ring color is valid"), &theme, &registry)
                .expect("ring color resolves");
        assert_eq!(color.declarations()[0].property(), "--tw-ring-color");
        assert!(color.declarations()[0].value().contains("color-mix"));
        assert_eq!(color.modifier().map(|value| value.css()), Some("50%"));

        let offset_width = resolve(
            &parse("ring-offset-2").expect("ring offset width is valid"),
            &theme,
            &registry,
        )
        .expect("ring offset width resolves");
        assert_eq!(offset_width.declarations()[0].property(), "--tw-ring-offset-width");
        assert_eq!(offset_width.declarations()[0].value(), "2px");

        let offset_color = resolve(
            &parse("ring-offset-red-500").expect("ring offset color is valid"),
            &theme,
            &registry,
        )
        .expect("ring offset color resolves");
        assert_eq!(offset_color.declarations()[0].property(), "--tw-ring-offset-color");

        let inset = resolve(&parse("ring-inset").expect("ring inset is valid"), &theme, &registry)
            .expect("ring inset resolves");
        assert_eq!(inset.declarations()[0].property(), "--tw-ring-inset");
        assert_eq!(inset.declarations()[0].value(), "inset");
        assert_eq!(inset.declarations()[1].property(), "box-shadow");

        let typed_width = resolve(
            &parse("ring-[length:var(--ring-size)]").expect("typed ring width is valid"),
            &theme,
            &registry,
        )
        .expect("typed ring width resolves");
        assert_eq!(typed_width.declarations()[0].property(), "--tw-ring-width");

        let typed_color = resolve(
            &parse("ring-[color:var(--brand)]").expect("typed ring color is valid"),
            &theme,
            &registry,
        )
        .expect("typed ring color resolves");
        assert_eq!(typed_color.declarations()[0].property(), "--tw-ring-color");
        assert_eq!(typed_color.declarations()[0].value(), "var(--brand)");

        let zero = resolve(&parse("ring-[0]").expect("zero ring is valid"), &theme, &registry)
            .expect("zero ring width resolves");
        assert_eq!(zero.declarations()[0].value(), "0px");
        let zero_offset = resolve(
            &parse("ring-offset-[0]").expect("zero ring offset is valid"),
            &theme,
            &registry,
        )
        .expect("zero ring offset width resolves");
        assert_eq!(zero_offset.declarations()[0].value(), "0px");

        assert!(resolve(&parse("ring-1/2").expect("candidate parses"), &theme, &registry).is_err());
        assert!(
            resolve(&parse("ring-offset").expect("candidate parses"), &theme, &registry).is_err()
        );
    }

    #[test]
    fn static_preset_names_do_not_capture_longer_theme_keys() {
        let theme = Theme::builder().shadow("sm-raised", "0 2px 8px #000").build();
        let registry = UtilityRegistry::default();

        let resolved =
            resolve(&parse("shadow-sm-raised").expect("candidate is valid"), &theme, &registry)
                .expect("extended shadow token resolves");

        assert_eq!(resolved.declarations()[0].value(), "0 2px 8px #000");
    }

    #[test]
    fn resolves_compound_inset_ring_utilities() {
        let registry = UtilityRegistry::default();
        let theme = Theme::default();

        let bare = resolve(&parse("inset-ring").expect("candidate is valid"), &theme, &registry)
            .expect("bare inset ring resolves");
        assert_eq!(bare.declarations()[0].property(), "--tw-inset-ring-width");
        assert_eq!(bare.declarations()[0].value(), "1px");
        assert_eq!(bare.value(), Some(&super::ResolvedValue::Length("1px".to_owned())));

        let width = resolve(&parse("inset-ring-2").expect("candidate is valid"), &theme, &registry)
            .expect("inset ring width resolves");
        assert_eq!(width.declarations()[0].value(), "2px");

        let color =
            resolve(&parse("inset-ring-red-500").expect("candidate is valid"), &theme, &registry)
                .expect("inset ring color resolves");
        assert_eq!(color.declarations()[0].property(), "--tw-inset-ring-color");
        assert_eq!(color.declarations()[0].value(), "#ef4444");
        assert!(color.declarations()[1].value().contains("--tw-inset-ring-width"));
    }

    #[test]
    fn shadow_utilities_compose_with_ring_variables() {
        let resolved = resolve(
            &parse("shadow-md").expect("shadow is valid"),
            &Theme::default(),
            &UtilityRegistry::default(),
        )
        .expect("shadow resolves");
        assert_eq!(resolved.declarations()[0].property(), "--tw-shadow");
        assert_eq!(resolved.declarations()[1].property(), "--tw-shadow-colored");
        assert_eq!(resolved.declarations()[2].property(), "box-shadow");
        assert!(resolved.declarations()[2].value().contains("--tw-ring-width"));
        assert!(resolved.declarations()[2]
            .dependencies()
            .iter()
            .any(|dependency| dependency.name == "--tw-shadow"));

        let none = resolve(
            &parse("shadow-none").expect("shadow none is valid"),
            &Theme::default(),
            &UtilityRegistry::default(),
        )
        .expect("shadow none resolves");
        assert_eq!(none.declarations().len(), 3);
        assert_eq!(none.declarations()[0].property(), "--tw-shadow");
        assert_eq!(none.declarations()[0].value(), "0 0 #0000");
        assert_eq!(none.declarations()[1].property(), "--tw-shadow-colored");
        assert_eq!(none.declarations()[2].property(), "box-shadow");
        assert!(none.declarations()[2].value().contains("--tw-ring-width"));

        let theme = Theme::builder().shadow("md", "inherit").build();
        let inherited = resolve(
            &parse("shadow-md").expect("shadow is valid"),
            &theme,
            &UtilityRegistry::default(),
        )
        .expect("inheriting shadow resolves");
        assert_eq!(inherited.declarations().len(), 2);
        assert_eq!(inherited.declarations()[0].property(), "--tw-shadow");
        assert_eq!(inherited.declarations()[0].value(), "0 0 #0000");
        assert_eq!(inherited.declarations()[1].property(), "box-shadow");
        assert_eq!(inherited.declarations()[1].value(), "inherit");

        let uppercase_theme = Theme::builder().shadow("md", " INHERIT ").build();
        let uppercase = resolve(
            &parse("shadow-md").expect("shadow is valid"),
            &uppercase_theme,
            &UtilityRegistry::default(),
        )
        .expect("case-insensitive CSS-wide shadow resolves");
        assert_eq!(uppercase.declarations()[1].value(), " INHERIT ");

        let reverting_theme = Theme::builder().shadow("md", "revert-layer").build();
        let reverting = resolve(
            &parse("shadow-md").expect("shadow is valid"),
            &reverting_theme,
            &UtilityRegistry::default(),
        )
        .expect("reverting shadow resolves");
        assert_eq!(reverting.declarations()[0].value(), "revert-layer");
        assert_eq!(reverting.declarations()[1].value(), "revert-layer");
    }

    #[test]
    fn divide_color_and_style_apply_to_sibling_selector() {
        let theme = Theme::default();
        let registry = UtilityRegistry::default();
        let color =
            resolve(&parse("divide-red-500/50").expect("candidate parses"), &theme, &registry)
                .expect("divide color resolves");
        assert_eq!(color.selector(), ".divide-red-500\\/50 > :not(:last-child) ~ *");
        assert_eq!(color.declarations()[0].property(), "border-color");
        assert_eq!(color.declarations()[0].value(), "color-mix(in srgb, #ef4444 50%, transparent)");

        let style = resolve(&parse("divide-dashed").expect("candidate parses"), &theme, &registry)
            .expect("divide style resolves");
        assert_eq!(style.selector(), ".divide-dashed > :not(:last-child) ~ *");
        assert_eq!(style.declarations()[0].property(), "border-style");
        assert_eq!(style.declarations()[0].value(), "dashed");

        let current =
            resolve(&parse("divide-current").expect("candidate parses"), &theme, &registry)
                .expect("current divide color resolves");
        assert_eq!(current.declarations()[0].value(), "currentColor");
        assert!(resolve(&parse("-divide-red-500").expect("candidate parses"), &theme, &registry)
            .is_err());

        let width = resolve(&parse("divide-y").expect("candidate parses"), &theme, &registry)
            .expect("divide width resolves");
        assert_eq!(width.selector(), ".divide-y > :not(:last-child) ~ *");
    }
}
