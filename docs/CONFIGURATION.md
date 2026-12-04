# Configuration Specification

## Goals

Configuration should be:

- deterministic,
- runtime-independent,
- cacheable,
- serializable where practical,
- usable from CSS-first workflows,
- extensible without arbitrary code execution in core.

## Configuration layers

Suggested precedence:

1. built-in defaults,
2. preset(s),
3. project configuration,
4. inline compiler options,
5. command-specific overrides.

Later layers override earlier layers according to field-specific rules.

## CSS-first configuration

A CSS-based configuration format is attractive because it works across runtimes.

Conceptual example:

```css
@theme {
  --color-brand-500: oklch(62% 0.2 260);
  --spacing: 0.25rem;
  --breakpoint-md: 48rem;
}
```

The parser should lower this into a typed compiled theme. Numeric spacing values outside the
explicit scale use `var(--spacing, fallback)`, so a project-defined `--spacing` still wins while the
compiled fallback (`0.25rem` or the configured base token) keeps the declaration effective.

The implemented CSS-first subset also accepts `@utility` blocks with one or more deterministic
declarations, plus selector or at-rule `@variant` statements:

```css
@utility content-auto { content-visibility: auto; }
@utility card-composite {
  overflow: hidden;
  border-radius: 0.5rem;
}
@variant theme-midnight (&:where([data-theme="midnight"] *));
```

A single-declaration utility compiles as a static utility; multiple declarations compile as a
composite utility bundle. Neither form evaluates host code.

The same parser validates custom-property names, balanced blocks, comments, and UTF-8 without
executing host code.

Authored stylesheets also support deterministic build-time discovery directives:

```css
@plugin "./utilitycss.plugin.json";
@source "../src";
@source inline("flex items-center");
```

`@plugin` references another declarative JSON or CSS configuration file. Plugin utilities and
variants are merged in stylesheet then directive order, with later entries replacing same-named
entries. Only theme tokens explicitly authored by the plugin are overlaid; a plugin MUST NOT change
the project's preset, browser target, output mode, or execute host code. `@source` paths are resolved
relative to the stylesheet by the CLI and scanned recursively for candidates. `inline(...)` content
is scanned as an additional in-memory source. Negated `@source` forms are intentionally rejected by
the deterministic extractor. Build directives are compile-time input and are removed from emitted
authored CSS. N-API and WASM stylesheet results expose the parsed plugin/source metadata so host
adapters can apply the same runtime-independent policy without reimplementing directive parsing.

## Structured configuration

A serializable JSON/TOML configuration MAY also exist.

Example:

```json
{
  "preset": "utilitycss",
  "browserTarget": "modern",
  "theme": {
    "spacing": { "4": "1rem" }
  },
  "utilities": {
    "content-center": {
      "type": "static",
      "property": "place-content",
      "value": "center",
      "order": 63
    },
    "scroll-m": {
      "type": "match",
      "declarations": {
        "scroll-margin-top": "calc({{value}} + 1px)",
        "scroll-margin-bottom": "{{value}}"
      },
      "namespace": "length",
      "required": true,
      "negative": true,
      "order": 240
    }
  },
  "variants": {
    "motion-safe": {
      "type": "media",
      "name": "media",
      "prelude": "(prefers-reduced-motion: no-preference)",
      "order": 170
    }
  }
}
```

The accepted preset names are `utilitycss` and the explicitly limited
`tailwind-v4-subset` and `tailwind-v3-subset`. The Tailwind-inspired profiles load versioned theme
baselines before project overrides; they do not alter native grammar, resolver semantics, ordering,
or compositional CSS output. They MUST NOT be treated as full Tailwind compatibility. Utility and
variant plugin entries are declarative, deterministic, and validated before compilation. The active
preset is included in compiler provenance and capability manifests.

Structured utilities with `"type": "match"` are the declarative equivalent of dynamic utility
registration. Every declaration template MUST contain `{{value}}` in at least one declaration;
the compiler resolves the candidate value through the configured typed namespace, applies the
family's negative-value policy, substitutes the resulting CSS into every template, and validates the
rendered declarations. Supported namespaces are the same typed namespaces accepted by functional
utilities, including `length`, `color`, `number`, `percentage`, `angle`, `duration`, and `raw`.
Arbitrary typed values such as `scroll-m-(length:--offset)` resolve to custom-property references
without evaluating host code.

`browserTarget` accepts `modern`, `evergreen`, `safari-15`, or `legacy`. The compiler keeps the
generated CSS deterministic and reports unsupported modern features as structured warnings. The
target participates in configuration fingerprints so changing browser policy invalidates cached
semantic results. `safari-15` pins Safari 15.0 (September 2021) as the 15.x series floor; see
`COMPATIBILITY.md` for the per-feature support table.

Configuration file loads are bounded to 1 MiB and MUST reference regular files. This prevents
host adapters from consuming unbounded memory or blocking on device-like filesystem entries while
loading project-controlled configuration.

The CLI `watch` command watches the file supplied through `--config` and reloads a valid change
without restarting. If a changed configuration is invalid, the watcher reports the diagnostic and
retains the last valid configuration until the file is fixed.

## JavaScript configuration

Core MUST NOT require executing JavaScript.

A Node adapter may offer an optional JS configuration bridge later, but it must resolve JS objects into a plain serialized config before entering core.

## Compiled config

Hot paths should use immutable compiled config.

Example conceptual type:

```rust
pub struct CompiledConfig {
    pub theme: CompiledTheme,
    pub utilities: UtilityRegistry,
    pub variants: VariantRegistry,
    pub features: FeatureSet,
    pub fingerprint: ConfigFingerprint,
}
```

## Fingerprinting

The fingerprint should change when semantic output can change.

It should not depend on unstable memory addresses or unordered serialization.

## Validation

Configuration errors should be detected before compiling many candidates.

Examples:

- duplicate variant name,
- invalid breakpoint,
- invalid token syntax,
- conflicting registry entry,
- unsupported feature combination.

## Extension policy

Extension points should prefer declarative descriptions.

Native Rust extension APIs may be added for embedding use cases.

Cross-runtime plugin APIs should use a versioned protocol if introduced.
