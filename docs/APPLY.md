# `@apply`-compatible composition

`utilitycss` supports an `@apply`-compatible composition directive backed by its own utility
grammar and semantic registry. Exact Tailwind CSS compatibility is not guaranteed unless covered by
an explicit compatibility preset and conformance tests.

## Syntax

Use `@apply` directly inside a CSS style rule:

```css
.button {
  @apply flex items-center gap-2 rounded bg-brand-600 p-4 text-white;
}
```

Multiple directives and ordinary declarations may be mixed. Expanded declarations occupy the
directive's author-order position:

```css
.button {
  color: red;
  @apply p-4;
  display: block;
}
```

Candidates are parsed by the normal utility candidate parser. Arbitrary values and registered
utility definitions therefore work without a second set of utility semantics:

```css
.card {
  @apply w-[42rem] bg-[#123456] custom-surface;
}
```

Unknown utilities are errors in explicit `@apply` directives. Normal source scanning may still
ignore unknown candidate-looking text because scanning is intentionally conservative.

## Variants

Variants use the normal `utilitycss-variants` registry:

```css
.button {
  @apply hover:bg-red-500 focus:bg-white dark:bg-black md:p-8;
}
```

Pseudo, ancestor, attribute, arbitrary, dark, and registered responsive variants are supported
when they are valid normal candidates. Variant rules are emitted with the caller's selector; the
transformer does not generate a utility selector and perform string replacement.

Applied utilities within one directive use the compiler's deterministic utility ordering. Repeated
declarations are retained so normal CSS cascade behavior remains visible. Identical input,
configuration, theme, utility registry, and variant registry produce byte-identical output.

`!important` is supported at the end of a directive and is applied to every declaration expanded
from that directive:

```css
.button {
  @apply p-4 text-white !important;
}
```

`!important` is not a utility candidate.

## Diagnostics and limitations

Diagnostics include source IDs, byte spans, stable codes, severity, and help where useful. Common
codes include `apply.invalid-syntax`, `apply.unknown-utility`, `apply.invalid-context`,
`apply.invalid-selector`, `apply.variant-error`, and `apply.unsupported`.

`@apply` at stylesheet root, inside declaration-only at-rules such as `@font-face`, and inside
CSS-nested style rules is rejected or reported as unsupported. The surrounding CSS is preserved.

## Custom class composition

A custom class defined earlier in the same stylesheet can be applied by its bare name:

```css
.base {
  @apply p-4 flex;
}
.button {
  @apply base bg-blue-500;
}
```

The resolved declarations of `.base` are inlined in candidate order, so `.button` receives the
padding and display declarations before the composed utility declarations. Composition is
transitive: if `.base` itself applied utilities or other eligible custom classes, the already
expanded declarations are what gets copied.

A custom class is eligible only when all of the following hold:

- it is defined before the rule that applies it (single-pass document order; cycles are therefore
  impossible and self-references are unknown utilities);
- its selector is exactly one simple class selector (`.base` — no selector lists, combinators,
  pseudo-classes, or attribute selectors);
- it is not inside a conditional group rule (`@media`, `@supports`, `@container`, `@scope`);
  rules inside `@layer` remain eligible;
- its body contains no nested rule blocks. Classes whose own expansion produced generated rules
  (variant utilities such as `hover:bg-red-500`) ARE composable: applying the class re-composes
  its original candidates against the applying selector, so `@apply btn` in `.x` compiles
  `.x:hover` through the same pipeline as a direct utility — arbitrary variants, selector lists,
  and ancestor references behave exactly as if the utilities had been written in the applying
  rule. Keyframes are not re-emitted at application sites: they are keyed on the animation name
  and the class definition already emitted them in the same stylesheet. Variant-prefixed
  references to composite classes (`focus:btn` where `btn` itself uses `hover:`) compose with
  chained variant semantics: each stored candidate is prefixed with the outer variants and
  recompiled, so `focus:btn` behaves as if `focus:flex focus:hover:bg-red-500` had been written.

`!important` cannot be combined with custom classes (`apply.unsupported-important-custom`).

Custom classes MAY be referenced through variant prefixes (`@apply hover:btn`, `dark:hover:btn`): the class candidates compose through the same variant machinery as utility candidates, so chained variants produce identical selector hierarchy and at-rule wrapping, including functional and arbitrary variants. Re-composed candidates carry the natural ordering keys of their utilities: within one rule they interleave exactly as if the recipe's utilities had been written inline at that position, rather than ordering after same-variant utilities.

Two composability limits remain, both diagnosed rather than silent: applying a class whose styles exist only as variant-application output (`apply.unsupported-transitive-generated` — nothing re-composable survives in its body), and mixing authored declarations with utilities for the same property inside one recipe applied through a variant prefix, whose relative order is not guaranteed.

Because inlining copies declarations at each reference, the total number of inlined declaration items per stylesheet is bounded (4096): chained or repeated custom-class references cannot amplify a small input into unbounded memory usage. Exceeding the budget emits `apply.expansion-limit`.
When a custom class shares its name with a registered utility, the
custom class takes precedence within that stylesheet.

CSS Modules are transformed using the selector text supplied by the CSS module. Cross-file custom
utility or custom-class resolution is not provided; projects requiring that behavior should keep
composition local or wait for a future explicit registry/reference design.

`@reference` is not required or interpreted by this release. Shared theme, utility, and variant
references are a separate build-context feature and MUST NOT be assumed to work across files.

## APIs

The native binding exposes:

```ts
compiler.transformStylesheet(id, content, path?): {
  css: string;
  diagnostics: readonly Diagnostic[];
}
```

`@utilitycss/node` normalizes this native result without implementing CSS or utility semantics.
The Bun and Vite adapters call the same method for imported CSS. The CLI accepts authored CSS from
input directories or explicitly with:

```bash
utilitycss build src --stylesheet src/app.css -o dist/app.css
```

Authored transformed CSS is emitted before independently discovered utility rules. A utility used
only by `@apply` is not emitted as a standalone utility selector.

The WASM binding exposes `transformStylesheet(id, content)` with the same result shape. Shared
fixtures under `fixtures/apply/` document the cross-adapter semantic contract.

## Compatibility statement

`utilitycss` supports an `@apply`-compatible composition directive backed by its own utility grammar
and semantic registry. Exact Tailwind CSS compatibility is not guaranteed unless covered by an
explicit compatibility preset and conformance tests.

## Cross-file composition with `@reference`

`@reference "./recipes.css";` at stylesheet top level makes the referenced file's custom
classes available for `@apply` composition **without emitting the referenced rules**. This is
the multi-file counterpart of same-file composition: central recipe files can be shared across
several entry stylesheets.

```css
/* recipes.css — never emitted by itself */
.btn { @apply flex items-center hover:bg-red-500; }

/* app.css */
@reference "./recipes.css";
.primary { @apply btn px-4; }
```

Semantics:

- Paths are resolved **by the host adapter** relative to the referring file (the compiler
  core never touches the filesystem). The native CLI resolves relative paths and errors on
  missing files or circular reference chains.
- References compose transitively: a referenced file MAY itself use `@reference`, and classes
  defined in earlier references are visible to later ones.
- Resolution freezes at each class's definition point in its own file, same as same-file
  composition; variant prefixes chain the same way.
- The expansion budget is shared across the whole compilation, references included.
