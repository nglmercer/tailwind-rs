# Slice: variant-prefixed custom class references (`@apply hover:btn`)

Branch: devin/*-apply-variant-custom off main@870b860 (post-#63).

## Design (validated by exploration)
- `utilitycss_syntax::parse(candidate)` → `CandidateAst` with `.variants()` in author order — reuse for splitting variant prefixes.
- `compiler.variants()` → `&VariantRegistry`; `VariantDefinition::{Pseudo{suffix,order}, Media{name,prelude,order}, Ancestor{prefix,order}, Selector/AtRule}`.
- In `transform_style_body` custom-class branch: parse each candidate; if base (after stripping variants) is in `transformer.custom_classes`, expand by wrapping the class's stored items:
  - iterate variants in REVERSE author order (last variant innermost), wrapping:
    - Pseudo → nested style rule selector `&{suffix}` (e.g. `&:hover`)
    - Ancestor/Selector pattern → nested style rule with the pattern as selector (contains `&`)
    - Media/AtRule → nested at-rule block `@name prelude { items }`
  - `dark:hover:btn` inside `.x` → `.x{ .dark &{ &:hover{ ...btn items... } } }` ≡ `.dark .x:hover`
- Items inside wrappers: `BodyItem::Nested(Node::Block{...})` — serializer at line 1513 handles Nested; verify Apply items serialize declarations inside nested bodies (line ~499 enum, serialize_items).
- Expansion budget: count items once per variant-wrapped expansion same as plain.
- Ordering: variant-wrapped expansions interleave in candidate order like plain inlining.
- important: same restriction as before (important + custom → diagnostic), no change.
- Registration eligibility unchanged (variant-generated classes stay ineligible as REGISTERED classes — this slice is about APPLYING with variants, not registering).

## Open verification points
- How compiler composes ancestor/selector patterns for utilities (mirror exactly) — read compiler compose output for `dark:flex` before finalizing nested form.
- Does serialize handle BodyItem::Apply inside Nested bodies? If not, convert Apply items to Statement/declarations when wrapping.
- Functional variants `data-[...]:` — VariantAst carries arbitrary parts; registry lookup needs exact key form (check how compiler resolves, reuse same helper if public).

## Tests to add
- `@apply hover:btn` basic; `dark:hover:btn` chaining; media variant wrapper; unknown variant on custom class → diagnostic; budget accounting; candidate-order interleaving with utilities.
