# vNext migration notes

This release keeps the initial utilitycss behavior while making the candidate language explicit.

- Native important output is normalized to trailing `!`. Leading `!` remains accepted.
- Arbitrary selectors and arbitrary at-rules now have separate AST kinds.
- Arbitrary properties such as `[content-visibility:auto]` are parsed structurally and validated
  before emission.
- Unescaped underscores in arbitrary CSS become token whitespace; quoted strings, URL contents,
  and escaped underscores are preserved.
- Numeric slash values such as `w-1/2` are represented as fractions.
- Parenthesized custom-property values such as `bg-(--brand)` and typed forms such as
  `text-(length:--size)` resolve to runtime `var(...)` references.
- Mask utilities now cover `mask-image` through `mask-*` values, including `mask-none`,
  arbitrary/custom-property images, and standard `mask-clip-*`/`mask-origin-*` box mappings.
- Composable mask gradients cover `mask-linear-*`, `mask-radial-*`, `mask-conic-*`,
  their `from`/`to` stops, and `mask-x/y/t/r/b/l` edge stops using deterministic custom-property composition.
- Modifiers are either consumed by a utility or reported as unsupported; they are never ignored.
- Native variants cover relational `has`/`not`/`in`, width-limited `min`/`max`, `starting`,
  `noscript`, `inert`, user-validation states, and `details-content` pseudo-element behavior.
- Interactivity utilities cover cursors, directional scroll margins/padding, scroll-snap alignment,
  and the remaining standard `touch-action` keywords; these are native coverage additions, not a
  byte-for-byte Tailwind compatibility claim.
- Native overflow-wrap coverage includes the property-named `overflow-wrap-anywhere` alias
  alongside the standard `wrap-anywhere` spelling.
- Transform utilities compose through axis-aware translate, rotate, skew, and scale variables;
  `transform-3d`/`transform-flat` control transform-style behavior. These are capability-parity
  additions with native semantics, not a byte-for-byte Tailwind compatibility claim.
- Ring utilities compose widths, colors, offsets, inset behavior, and box shadows through CSS
  custom properties. `ring` uses a 3px default width; numeric ring and ring-offset widths are
  pixel lengths, while color modifiers use `color-mix`. This is capability parity with native
  deterministic output, not byte-for-byte Tailwind compatibility.
- The composite `container` utility emits `width: 100%` plus deterministic ascending breakpoint
  `max-width` media rules from the active theme. Centering and padding remain explicit utilities.
- Authored stylesheets support declarative `@plugin "path"` configuration imports plus
  `@source "path"` and `@source inline("...")` discovery directives. These directives are
  deterministic, host-resolved, and removed from emitted CSS.
- Container-query variants use the native `cq-*` grammar: `cq-md` and `cq-[30rem]` emit minimum-width
  `@container` rules, while `cq-max-md` and `cq-max-[30rem]` emit modern maximum-width range rules.
  Appending `/name` emits a named container query, with `@md/name`, `@max-md/name`, `@[30rem]/name`,
  and `@max-[30rem]/name` accepted as compact aliases. `container-name-*` assigns names and
  `container-type-inline-size`, `container-type-size`, and `container-type-normal` define query containers.
- Generated `@apply` at-rules are hoisted rather than preserving exact directive source position.
  Unvarianted generated rules precede the authored rule so direct authored declarations can override them;
  variant-generated rules follow it to retain responsive utility ordering.
  Container lengths are element-dependent, so container constraints are ordered as an independent
  specificity dimension rather than being reduced to viewport pixels.
- `tailwind-v3-subset` and `tailwind-v4-subset` now supply distinct versioned baseline themes
  (including their palettes and breakpoints) before project overrides. They remain explicit scoped
  compatibility labels with executable fixtures, not full compatibility promises or changes to
  native resolver semantics.

Consumers that persist parsed candidates SHOULD persist the grammar version alongside the raw
candidate. Consumers that persist generated capability data SHOULD regenerate it from the active
compiler rather than hand-editing the artifact.
