# @reference slice design (in progress, branch TBD)

## Goal
Cross-file custom-class composition: `@reference "path"` in a stylesheet makes the referenced
file's custom classes available for `@apply` WITHOUT emitting their CSS (Tailwind v4 semantics).

## Design decisions (runtime-agnostic core)
- Parse `@reference "..."` in `extract_build_directives` alongside `@plugin`/`@source`
  (infrastructure already exists: root_statements, directive_body, parse_string_argument).
- Core: `StylesheetInput` gains `references: Vec<ReferenceStylesheet>` where
  ReferenceStylesheet = { source: SourceId, content: String } — adapters resolve paths to
  contents (recursive flattening + cycle detection is the adapter's job).
- transform_stylesheet: ONE Transformer; parse reference contents FIRST with output discarded
  (nodes dropped, custom_classes registry accumulates), then main content emitted normally.
  Registration-only parsing reuses parse_nodes; diagnostics from references are kept.
- Budget shared across the compilation; ordering = reference order.

## Implementation steps
1. extract_build_directives: add `references: Vec<String>` + tests
2. StylesheetInput.references field + transform loop processing references registration-only
3. CLI: resolve relative paths, load, detect cycles, pass contents
4. Tests: core cross-file composition test + CLI integration
5. Docs: APPLY.md section
6. Validate fmt/clippy/workspace tests, commit, PR chain

## Status
- Design written; implementation not started yet.
- Pin PRs in flight: TikTools #127, WebDeck #28 (pin fccfecf0, byte-identical, reviews running).
