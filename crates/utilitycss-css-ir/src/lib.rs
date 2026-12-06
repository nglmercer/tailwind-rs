//! A small CSS intermediate representation with deterministic serialization.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

use std::cmp::Ordering;

use serde::Serialize;

/// Controls whitespace emitted by [`CssDocument::to_css`].
#[derive(Clone, Copy, Debug, Default, Eq, Ord, PartialEq, PartialOrd)]
pub enum CssSerializationMode {
    /// Emit readable, indented CSS.
    #[default]
    Pretty,
    /// Emit compact CSS without optional whitespace.
    Minified,
}

/// Browser capability target used by deterministic compatibility analysis.
#[derive(Clone, Copy, Debug, Default, Eq, Ord, PartialEq, PartialOrd, Serialize)]
pub enum BrowserTarget {
    /// Current modern browsers with the full vNext feature set.
    #[default]
    Modern,
    /// Evergreen browser releases suitable for normal production output.
    Evergreen,
    /// Safari 15.0 (September 2021), the 15.x series floor: every tracked
    /// feature newer than 15.0 reports unsupported, including features added
    /// in later 15.x releases such as `oklch()` and unprefixed masking (15.4).
    Safari15,
    /// A conservative legacy target that accepts only broadly established CSS features.
    Legacy,
}

impl BrowserTarget {
    /// Returns the stable configuration name for this target.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Modern => "modern",
            Self::Evergreen => "evergreen",
            Self::Safari15 => "safari-15",
            Self::Legacy => "legacy",
        }
    }

    /// Parses a stable browser-target name.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "modern" => Some(Self::Modern),
            "evergreen" => Some(Self::Evergreen),
            "safari-15" | "safari15" => Some(Self::Safari15),
            "legacy" => Some(Self::Legacy),
            _ => None,
        }
    }

    /// Returns whether this target is expected to support a CSS feature.
    ///
    /// Safari 15 floors are verified against MDN browser-compat-data:
    /// `oklch()`, unprefixed masking, and small/large/dynamic viewport units
    /// stabilized in 15.4, `color-mix()` in 16.2, `light-dark()` in 17.5,
    /// `content-visibility` and unprefixed `backdrop-filter` in 18.0, and
    /// `field-sizing` in 26.2.
    #[must_use]
    pub const fn supports(self, feature: CssFeature) -> bool {
        match self {
            Self::Modern | Self::Evergreen => true,
            Self::Safari15 => !matches!(
                feature,
                CssFeature::ColorMix
                    | CssFeature::LightDark
                    | CssFeature::Oklch
                    | CssFeature::ContentVisibility
                    | CssFeature::FieldSizing
                    | CssFeature::BackdropFilter
                    | CssFeature::Masking
                    | CssFeature::ForcedColorAdjust
                    | CssFeature::ContainerUnits
                    | CssFeature::ViewportUnitVariants
                    | CssFeature::CalcKeywords
                    | CssFeature::CascadeLayers
            ),
            Self::Legacy => false,
        }
    }
}

/// CSS features that may require browser-aware lowering or a compatibility warning.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize)]
pub enum CssFeature {
    /// The `color-mix()` color interpolation function.
    ColorMix,
    /// The `light-dark()` color function.
    LightDark,
    /// The `oklch()` color function.
    Oklch,
    /// The `content-visibility` property.
    ContentVisibility,
    /// The `field-sizing` property.
    FieldSizing,
    /// The `backdrop-filter` property or function.
    BackdropFilter,
    /// The CSS masking property family.
    Masking,
    /// The `forced-color-adjust` property.
    ForcedColorAdjust,
    /// CSS container query length units such as `cqw` and `cqmin`.
    ContainerUnits,
    /// Small, large, dynamic, and logical viewport length units such as `svw` and `dvh`.
    ViewportUnitVariants,
    /// CSS math constants such as `infinity`, `pi`, and `e` inside `calc()`.
    CalcKeywords,
    /// CSS cascade layers.
    CascadeLayers,
}

impl CssFeature {
    /// Returns a stable feature name for manifests and diagnostics.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ColorMix => "color-mix",
            Self::LightDark => "light-dark",
            Self::Oklch => "oklch",
            Self::ContentVisibility => "content-visibility",
            Self::FieldSizing => "field-sizing",
            Self::BackdropFilter => "backdrop-filter",
            Self::Masking => "masking",
            Self::ForcedColorAdjust => "forced-color-adjust",
            Self::ContainerUnits => "container-units",
            Self::ViewportUnitVariants => "viewport-unit-variants",
            Self::CalcKeywords => "calc-keywords",
            Self::CascadeLayers => "cascade-layers",
        }
    }
}

/// Browser compatibility findings for a CSS IR document.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct BrowserSupportReport {
    /// Target used for the analysis.
    pub target: BrowserTarget,
    /// Features required by the document in deterministic order.
    pub required: Vec<CssFeature>,
    /// Required features not supported by the target.
    pub unsupported: Vec<CssFeature>,
}

impl BrowserSupportReport {
    /// Returns whether all required features are supported by the target.
    #[must_use]
    pub fn is_supported(&self) -> bool {
        self.unsupported.is_empty()
    }
}

/// Per-unit container-query width ordering slots.
///
/// Index 0 stores lower-bound constraints and index 1 stores inverted upper-bound constraints.
/// Keeping unit families separate avoids letting an unrelated constraint mask same-unit ordering.
pub type ContainerWidthOrder = [[u32; 16]; 2];

/// Zero value for candidates without container-width constraints.
pub const CONTAINER_WIDTH_ORDER_ZERO: ContainerWidthOrder = [[0; 16]; 2];

/// A stable ordering key assigned before CSS serialization.
#[derive(Clone, Copy, Debug, Default, Eq, Ord, PartialEq, PartialOrd, Serialize)]
pub struct OrderKey {
    layer: u16,
    variant: u16,
    width_order: u64,
    container_width_order: ContainerWidthOrder,
    utility: u16,
    modifier: u16,
    tie_breaker: u64,
}

impl OrderKey {
    /// Creates an ordering key from explicit semantic ordering components.
    #[must_use]
    pub const fn new(layer: u16, variant: u16, utility: u16, tie_breaker: u64) -> Self {
        Self {
            layer,
            variant,
            width_order: 0,
            container_width_order: CONTAINER_WIDTH_ORDER_ZERO,
            utility,
            modifier: 0,
            tie_breaker,
        }
    }

    /// Returns the layer ordering component.
    #[must_use]
    pub const fn layer(self) -> u16 {
        self.layer
    }

    /// Returns the variant ordering component.
    #[must_use]
    pub const fn variant(self) -> u16 {
        self.variant
    }

    /// Returns the responsive-width interval ordering component.
    #[must_use]
    pub const fn width_order(self) -> u64 {
        self.width_order
    }

    /// Returns a copy with an explicit responsive-width interval ordering component.
    #[must_use]
    pub const fn with_width_order(mut self, width_order: u64) -> Self {
        self.width_order = width_order;
        self
    }

    /// Returns a copy with an explicit container-width ordering component.
    #[must_use]
    pub const fn with_container_width_order(
        mut self,
        container_width_order: ContainerWidthOrder,
    ) -> Self {
        self.container_width_order = container_width_order;
        self
    }

    /// Returns the utility ordering component.
    #[must_use]
    pub const fn utility(self) -> u16 {
        self.utility
    }

    /// Returns the modifier ordering component.
    #[must_use]
    pub const fn modifier(self) -> u16 {
        self.modifier
    }

    /// Returns a copy with an explicit modifier ordering component.
    #[must_use]
    pub const fn with_modifier(mut self, modifier: u16) -> Self {
        self.modifier = modifier;
        self
    }

    /// Returns the deterministic tie-breaker component.
    #[must_use]
    pub const fn tie_breaker(self) -> u64 {
        self.tie_breaker
    }

    /// Converts this legacy compact key into the wide vNext ordering model.
    #[must_use]
    pub const fn rule_order(self) -> RuleOrderKey {
        RuleOrderKey {
            layer: self.layer,
            variant_order: self.variant as u32,
            width_order: self.width_order,
            container_width_order: self.container_width_order,
            utility_order: self.utility as u32,
            modifier_order: self.modifier,
            candidate_tiebreaker: self.tie_breaker,
        }
    }
}

/// Wide semantic ordering key used by vNext introspection and serializers.
#[derive(Clone, Copy, Debug, Default, Eq, Ord, PartialEq, PartialOrd, Serialize)]
pub struct RuleOrderKey {
    /// Cascade layer order.
    pub layer: u16,
    /// Variant order.
    pub variant_order: u32,
    /// Responsive-width interval order.
    pub width_order: u64,
    /// Container-query width constraint order.
    pub container_width_order: ContainerWidthOrder,
    /// Utility order.
    pub utility_order: u32,
    /// Modifier order.
    pub modifier_order: u16,
    /// Stable candidate tie-breaker.
    pub candidate_tiebreaker: u64,
}

impl RuleOrderKey {
    /// Creates a wide semantic ordering key.
    #[must_use]
    pub const fn new(
        layer: u16,
        variant_order: u32,
        utility_order: u32,
        modifier_order: u16,
        candidate_tiebreaker: u64,
    ) -> Self {
        Self {
            layer,
            variant_order,
            width_order: 0,
            container_width_order: CONTAINER_WIDTH_ORDER_ZERO,
            utility_order,
            modifier_order,
            candidate_tiebreaker,
        }
    }

    /// Returns a copy with an explicit responsive-width interval ordering component.
    #[must_use]
    pub const fn with_width_order(mut self, width_order: u64) -> Self {
        self.width_order = width_order;
        self
    }

    /// Returns a copy with an explicit container-width ordering component.
    #[must_use]
    pub const fn with_container_width_order(
        mut self,
        container_width_order: ContainerWidthOrder,
    ) -> Self {
        self.container_width_order = container_width_order;
        self
    }

    /// Converts this key to the compact CSS IR key when all ranks fit in `u16`.
    #[must_use]
    pub const fn compact(self) -> Option<OrderKey> {
        if self.variant_order > u16::MAX as u32 || self.utility_order > u16::MAX as u32 {
            return None;
        }
        Some(OrderKey {
            layer: self.layer,
            variant: self.variant_order as u16,
            width_order: self.width_order,
            container_width_order: self.container_width_order,
            utility: self.utility_order as u16,
            modifier: self.modifier_order,
            tie_breaker: self.candidate_tiebreaker,
        })
    }
}

/// A custom-property dependency used by a CSS declaration.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct CssDependency {
    /// Referenced custom-property name, including its leading `--`.
    pub name: String,
}

impl CssDependency {
    /// Creates a dependency reference for a custom property.
    #[must_use]
    pub fn new(name: impl Into<String>) -> Self {
        Self { name: name.into() }
    }
}

/// One CSS declaration in a style rule.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CssDeclaration {
    property: String,
    value: String,
    important: bool,
    dependencies: Vec<CssDependency>,
}

impl CssDeclaration {
    /// Creates a declaration from a property and value.
    #[must_use]
    pub fn new(property: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            property: property.into(),
            value: value.into(),
            important: false,
            dependencies: Vec::new(),
        }
    }

    /// Marks or unmarks the declaration as important.
    #[must_use]
    pub fn with_important(mut self, important: bool) -> Self {
        self.important = important;
        self
    }

    /// Adds a custom-property dependency to this declaration.
    #[must_use]
    pub fn with_dependency(mut self, dependency: impl Into<String>) -> Self {
        self.dependencies.push(CssDependency::new(dependency));
        self
    }

    /// Returns the declaration property.
    #[must_use]
    pub fn property(&self) -> &str {
        &self.property
    }

    /// Returns the declaration value.
    #[must_use]
    pub fn value(&self) -> &str {
        &self.value
    }

    /// Returns whether the declaration is marked important.
    #[must_use]
    pub const fn is_important(&self) -> bool {
        self.important
    }

    /// Returns custom-property dependencies in declaration order.
    #[must_use]
    pub fn dependencies(&self) -> &[CssDependency] {
        &self.dependencies
    }

    /// Returns browser-sensitive features used by this declaration.
    #[must_use]
    pub fn required_features(&self) -> Vec<CssFeature> {
        declaration_features(&self.property, &self.value)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
enum RuleKind {
    Style { selector: String, declarations: Vec<CssDeclaration> },
    AtRule { name: String, prelude: String, children: Vec<CssRule> },
}

/// A CSS rule with an explicit ordering key.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CssRule {
    order: OrderKey,
    kind: RuleKind,
}

impl CssRule {
    /// Creates a style rule.
    #[must_use]
    pub fn style(
        order: OrderKey,
        selector: impl Into<String>,
        declarations: Vec<CssDeclaration>,
    ) -> Self {
        Self { order, kind: RuleKind::Style { selector: selector.into(), declarations } }
    }

    /// Creates an at-rule containing nested rules.
    #[must_use]
    pub fn at_rule(
        order: OrderKey,
        name: impl Into<String>,
        prelude: impl Into<String>,
        children: Vec<Self>,
    ) -> Self {
        Self {
            order,
            kind: RuleKind::AtRule { name: name.into(), prelude: prelude.into(), children },
        }
    }

    /// Returns this rule's explicit ordering key.
    #[must_use]
    pub const fn order(&self) -> OrderKey {
        self.order
    }

    /// Returns the style selector when this is a style rule.
    #[must_use]
    pub fn selector(&self) -> Option<&str> {
        match &self.kind {
            RuleKind::Style { selector, .. } => Some(selector),
            RuleKind::AtRule { .. } => None,
        }
    }

    /// Returns the declarations when this is a style rule.
    #[must_use]
    pub fn declarations(&self) -> Option<&[CssDeclaration]> {
        match &self.kind {
            RuleKind::Style { declarations, .. } => Some(declarations),
            RuleKind::AtRule { .. } => None,
        }
    }

    /// Returns the at-rule prelude when this is an at-rule.
    #[must_use]
    pub fn prelude(&self) -> Option<&str> {
        match &self.kind {
            RuleKind::Style { .. } => None,
            RuleKind::AtRule { prelude, .. } => Some(prelude),
        }
    }

    /// Returns the at-rule name when this is an at-rule.
    #[must_use]
    pub fn at_rule_name(&self) -> Option<&str> {
        match &self.kind {
            RuleKind::Style { .. } => None,
            RuleKind::AtRule { name, .. } => Some(name),
        }
    }

    /// Returns nested rules when this is an at-rule.
    #[must_use]
    pub fn children(&self) -> Option<&[CssRule]> {
        match &self.kind {
            RuleKind::Style { .. } => None,
            RuleKind::AtRule { children, .. } => Some(children),
        }
    }

    /// Returns browser-sensitive features used by this rule and its descendants.
    #[must_use]
    pub fn required_features(&self) -> Vec<CssFeature> {
        let mut features = Vec::new();
        match &self.kind {
            RuleKind::Style { declarations, .. } => {
                for declaration in declarations {
                    features.extend(declaration.required_features());
                }
            }
            RuleKind::AtRule { name, prelude, children } => {
                if name.eq_ignore_ascii_case("layer") {
                    features.push(CssFeature::CascadeLayers);
                }
                if !is_negated_supports_condition(name, prelude) {
                    features.extend(scanned_value_features(&prelude.to_ascii_lowercase()));
                }
                for child in children {
                    features.extend(child.required_features());
                }
            }
        }
        features.sort_unstable();
        features.dedup();
        features
    }

    /// Analyzes this rule and its descendants against a browser target.
    #[must_use]
    pub fn browser_support(&self, target: BrowserTarget) -> BrowserSupportReport {
        let required = self.required_features();
        let unsupported =
            required.iter().copied().filter(|feature| !target.supports(*feature)).collect();
        BrowserSupportReport { target, required, unsupported }
    }

    /// Creates a copy of a style rule with a new selector.
    #[must_use]
    pub fn with_selector(&self, selector: impl Into<String>) -> Option<Self> {
        match &self.kind {
            RuleKind::Style { declarations, .. } => {
                Some(Self::style(self.order, selector, declarations.clone()))
            }
            RuleKind::AtRule { .. } => None,
        }
    }

    /// Creates a copy with a different explicit ordering key.
    #[must_use]
    pub fn with_order(&self, order: OrderKey) -> Self {
        Self { order, kind: self.kind.clone() }
    }

    /// Returns a copy with every declaration marked important or unimportant.
    #[must_use]
    pub fn with_important(&self, important: bool) -> Self {
        Self { order: self.order, kind: map_important(&self.kind, important) }
    }

    /// Maps every nested style selector while preserving the rule structure.
    #[must_use]
    pub fn map_selectors<F>(&self, mut mapper: F) -> Self
    where
        F: FnMut(&str) -> String,
    {
        Self { order: self.order, kind: map_rule_kind(&self.kind, &mut mapper) }
    }
}

/// A collection of CSS rules that serializes in deterministic order.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct CssDocument {
    rules: Vec<CssRule>,
}

impl CssDocument {
    /// Creates an empty CSS document.
    #[must_use]
    pub const fn new() -> Self {
        Self { rules: Vec::new() }
    }

    /// Adds a rule to the document.
    pub fn push(&mut self, rule: CssRule) {
        self.rules.push(rule);
    }

    /// Returns the rules in insertion order.
    #[must_use]
    pub fn rules(&self) -> &[CssRule] {
        &self.rules
    }

    /// Returns whether the document has no rules.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.rules.is_empty()
    }

    /// Returns browser-sensitive features used by the document.
    #[must_use]
    pub fn required_features(&self) -> Vec<CssFeature> {
        let mut features =
            self.rules.iter().flat_map(CssRule::required_features).collect::<Vec<_>>();
        features.sort_unstable();
        features.dedup();
        features
    }

    /// Analyzes the document against a deterministic browser target.
    #[must_use]
    pub fn browser_support(&self, target: BrowserTarget) -> BrowserSupportReport {
        let required = self.required_features();
        let unsupported =
            required.iter().copied().filter(|feature| !target.supports(*feature)).collect();
        BrowserSupportReport { target, required, unsupported }
    }

    /// Serializes the document using deterministic ordering.
    #[must_use]
    pub fn to_css(&self, mode: CssSerializationMode) -> String {
        render_rules(&self.rules, mode, 0)
    }

    /// Returns a copy with every style selector scoped under `scope`.
    ///
    /// Scoping prefixes each complex selector in a selector list with the scope as a
    /// descendant ancestor (`.flex` becomes `<scope> .flex`), so rules only match inside
    /// the scoped subtree. Document-level selectors are folded onto the scope itself
    /// because the scope element is the document root of the scoped subtree: `:root`,
    /// `html` and `body` all become `<scope>`, and selectors combining them drop their
    /// document-level part. `@keyframes` subtrees are left untouched: keyframe names are
    /// global by specification and their `from`/`to`/percentage selectors must not be
    /// rewritten.
    #[must_use]
    pub fn scoped(&self, scope: &str) -> Self {
        Self { rules: self.rules.iter().map(|rule| scope_rule(rule, scope, true)).collect() }
    }
}

fn scope_rule(rule: &CssRule, scope: &str, top_level: bool) -> CssRule {
    match (rule.at_rule_name(), rule.children()) {
        (Some(name), Some(_children))
            if name.trim_start_matches("@").eq_ignore_ascii_case("keyframes")
                || name
                    .trim_start_matches("@")
                    .strip_prefix("-webkit-")
                    .is_some_and(|rest| rest.eq_ignore_ascii_case("keyframes")) =>
        {
            rule.clone()
        }
        (Some(_), Some(children)) => CssRule::at_rule(
            rule.order(),
            rule.at_rule_name().unwrap_or_default(),
            rule.prelude().unwrap_or_default(),
            children.iter().map(|child| scope_rule(child, scope, false)).collect(),
        ),
        _ => {
            let _ = top_level;
            match rule.selector() {
                Some(selector) => rule
                    .with_selector(scope_selector_list(scope, selector))
                    .unwrap_or_else(|| rule.clone()),
                None => rule.clone(),
            }
        }
    }
}

/// Scopes one comma-separated selector list. Commas nested inside functional
/// pseudo-classes (`:is()`, `:where()`, `:not()`) or attribute selectors do not split
/// the list, so `.a:is(.x, .y)` is rewritten as one selector.
/// Scopes one comma-separated selector list under `scope`, distributing scope lists.
#[must_use]
pub fn scope_selector_list(scope: &str, selector: &str) -> String {
    let scopes = split_selector_list(scope);
    let selectors = split_selector_list(selector);
    let mut combined = Vec::new();
    for scope_part in &scopes {
        for selector_part in &selectors {
            combined.push(scope_complex_selector(scope_part, selector_part));
        }
    }
    combined.join(", ")
}

fn split_selector_list(selector: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut depth = 0_u32;
    let mut quote: Option<char> = None;
    let mut current = String::new();
    for ch in selector.chars() {
        match (quote, ch) {
            (Some(active), c) => {
                current.push(c);
                if c == active {
                    quote = None;
                }
            }
            (None, '"' | '\'') => {
                quote = Some(ch);
                current.push(ch);
            }
            (None, '(' | '[') => {
                depth += 1;
                current.push(ch);
            }
            (None, ')' | ']') => {
                depth = depth.saturating_sub(1);
                current.push(ch);
            }
            (None, ',') if depth == 0 => {
                parts.push(current.trim().to_owned());
                current.clear();
            }
            (None, c) => current.push(c),
        }
    }
    let tail = current.trim();
    if !tail.is_empty() {
        parts.push(tail.to_owned());
    }
    parts.into_iter().filter(|part| !part.is_empty()).collect()
}

fn scope_complex_selector(scope: &str, selector: &str) -> String {
    let original = selector.trim();
    let mut rest = original;
    let mut folded: Option<String> = None;
    loop {
        rest = rest.trim_start();
        if rest.is_empty() {
            return folded.unwrap_or_else(|| scope.to_owned());
        }
        let lowered = rest.to_ascii_lowercase();
        let mut consumed = false;
        for document_part in [":root", "html", "body"] {
            if let Some(after) = lowered.strip_prefix(document_part) {
                let cut = rest.len() - after.len();
                let delimiter = after.chars().next();
                match (delimiter, &folded) {
                    (None, None) => return scope.to_owned(),
                    (None, Some(acc)) => return acc.clone(),
                    (Some(c), None) if c == '.' || c == '#' || c == '[' || c == ':' => {
                        let tail = &rest[cut..];
                        let end = tail
                            .find(|ch: char| {
                                ch.is_whitespace() || ch == '>' || ch == '+' || ch == '~'
                            })
                            .unwrap_or(tail.len());
                        folded = Some(format!("{scope}{}", &tail[..end]));
                        rest = &rest[cut + end..];
                        consumed = true;
                        break;
                    }
                    (Some(c), Some(_)) if c == '.' || c == '#' || c == '[' || c == ':' => {
                        let tail = &rest[cut..];
                        let end = tail
                            .find(|ch: char| {
                                ch.is_whitespace() || ch == '>' || ch == '+' || ch == '~'
                            })
                            .unwrap_or(tail.len());
                        rest = &rest[cut + end..];
                        consumed = true;
                        break;
                    }
                    (Some(c), _) if c.is_whitespace() => {
                        rest = rest[cut..].trim_start();
                        if folded.is_none() {
                            folded = Some(scope.to_owned());
                        }
                        if rest.starts_with('+') || rest.starts_with('~') {
                            // A sibling of the document element is outside its subtree by
                            // definition, so the rule can never match inside the scope. The
                            // original selector stays wrapped in :is() so the specificity it
                            // contributed (for example an id inside a nested & list) survives.
                            return format!("{scope} :is({original}):not(*)");
                        }
                        consumed = true;
                        break;
                    }
                    (Some(c), _) if c == '+' || c == '~' => {
                        // A sibling of the document element is outside its subtree by
                        // definition, so the rule can never match inside the scope. The
                        // original selector stays wrapped in :is() so the specificity it
                        // contributed (for example an id inside a nested & list) survives.
                        return format!("{scope} :is({original}):not(*)");
                    }
                    (Some(c), None) if c == '>' => {
                        folded = Some(scope.to_owned());
                        rest = &rest[cut..];
                        consumed = true;
                        break;
                    }
                    (Some(c), Some(_)) if c == '>' => {
                        rest = &rest[cut..];
                        consumed = true;
                        break;
                    }
                    _ => {}
                }
            }
        }
        if !consumed {
            break;
        }
    }
    match &folded {
        Some(acc) => format!("{acc} {}", rest.trim_start()),
        None => format!("{scope} {}", rest.trim_start()),
    }
}

fn declaration_features(property: &str, value: &str) -> Vec<CssFeature> {
    let lower_property = property.to_ascii_lowercase();
    let lower_value = value.to_ascii_lowercase();
    let mut features = Vec::new();
    if lower_value.contains("color-mix(") {
        features.push(CssFeature::ColorMix);
    }
    if lower_value.contains("light-dark(") {
        features.push(CssFeature::LightDark);
    }
    if lower_value.contains("oklch(") {
        features.push(CssFeature::Oklch);
    }
    if lower_property == "content-visibility" {
        features.push(CssFeature::ContentVisibility);
    }
    if lower_property == "field-sizing" {
        features.push(CssFeature::FieldSizing);
    }
    if lower_property == "backdrop-filter" || lower_value.contains("backdrop-filter(") {
        features.push(CssFeature::BackdropFilter);
    }
    if lower_property.starts_with("mask-") || lower_property == "mask" {
        features.push(CssFeature::Masking);
    }
    if lower_property == "forced-color-adjust" {
        features.push(CssFeature::ForcedColorAdjust);
    }
    features.extend(scanned_value_features(&lower_value));
    features
}

fn strip_wrapping_parentheses(mut value: &str) -> &str {
    loop {
        let trimmed = value.trim();
        if !trimmed.starts_with('(') {
            return trimmed;
        }
        let mut depth = 0_u32;
        let mut closing = None;
        for (index, character) in trimmed.char_indices() {
            match character {
                '(' => depth = depth.saturating_add(1),
                ')' => {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        closing = Some(index);
                        break;
                    }
                }
                _ => {}
            }
        }
        if closing == Some(trimmed.len().saturating_sub(1)) {
            value = trimmed[1..trimmed.len().saturating_sub(1)].trim();
        } else {
            return trimmed;
        }
    }
}

fn is_negated_supports_condition(name: &str, prelude: &str) -> bool {
    if !name.eq_ignore_ascii_case("supports") {
        return false;
    }
    let lower = prelude.trim_start().to_ascii_lowercase();
    let condition = strip_wrapping_parentheses(lower.trim_start());
    let Some(rest) = condition.strip_prefix("not") else {
        return false;
    };
    let rest = rest.trim_start();
    if !rest.starts_with('(') {
        return false;
    }

    let mut depth = 0_u32;
    let mut quote = None;
    let mut escaped = false;
    for (index, character) in rest.char_indices() {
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
            '(' => depth = depth.saturating_add(1),
            ')' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return rest[index + 1..].trim().is_empty();
                }
            }
            _ => {}
        }
    }
    false
}

fn scanned_value_features(value: &str) -> Vec<CssFeature> {
    let value_scan = scan_css_value(value);
    let mut features = Vec::new();
    if value_scan.container_units {
        features.push(CssFeature::ContainerUnits);
    }
    if value_scan.viewport_unit_variants {
        features.push(CssFeature::ViewportUnitVariants);
    }
    if value_scan.calc_keywords {
        features.push(CssFeature::CalcKeywords);
    }
    features
}

#[derive(Clone, Copy, Default)]
struct CssValueFeatureScan {
    container_units: bool,
    viewport_unit_variants: bool,
    calc_keywords: bool,
}

impl CssValueFeatureScan {
    fn absorb(&mut self, other: Self) {
        self.container_units |= other.container_units;
        self.viewport_unit_variants |= other.viewport_unit_variants;
        self.calc_keywords |= other.calc_keywords;
    }
}

fn scan_css_value(value: &str) -> CssValueFeatureScan {
    let mut input = cssparser::ParserInput::new(value);
    let mut parser = cssparser::Parser::new(&mut input);
    scan_css_value_parser(&mut parser, false)
}

fn scan_css_value_parser(
    parser: &mut cssparser::Parser<'_, '_>,
    in_calc: bool,
) -> CssValueFeatureScan {
    let mut scan = CssValueFeatureScan::default();
    while let Ok(token) = parser.next() {
        let token = token.clone();
        match token {
            cssparser::Token::Dimension { ref unit, .. } => {
                scan.container_units |=
                    matches!(unit.as_ref(), "cqw" | "cqh" | "cqi" | "cqb" | "cqmin" | "cqmax");
                scan.viewport_unit_variants |= matches!(
                    unit.as_ref(),
                    "svw"
                        | "svh"
                        | "svb"
                        | "svi"
                        | "svmax"
                        | "svmin"
                        | "lvw"
                        | "lvh"
                        | "lvb"
                        | "lvi"
                        | "lvmax"
                        | "lvmin"
                        | "dvw"
                        | "dvh"
                        | "dvb"
                        | "dvi"
                        | "dvmax"
                        | "dvmin"
                        | "vb"
                        | "vi"
                );
            }
            cssparser::Token::Ident(ref ident) => {
                scan.calc_keywords |=
                    in_calc && matches!(ident.as_ref(), "infinity" | "pi" | "e" | "nan");
            }
            cssparser::Token::Function(ref name) => {
                let nested_in_calc = in_calc || name.as_ref().eq_ignore_ascii_case("calc");
                if let Ok(nested) = parser.parse_nested_block(|nested| {
                    Ok::<CssValueFeatureScan, cssparser::ParseError<'_, ()>>(scan_css_value_parser(
                        nested,
                        nested_in_calc,
                    ))
                }) {
                    scan.absorb(nested);
                }
            }
            cssparser::Token::ParenthesisBlock
            | cssparser::Token::SquareBracketBlock
            | cssparser::Token::CurlyBracketBlock => {
                if let Ok(nested) = parser.parse_nested_block(|nested| {
                    Ok::<CssValueFeatureScan, cssparser::ParseError<'_, ()>>(scan_css_value_parser(
                        nested, in_calc,
                    ))
                }) {
                    scan.absorb(nested);
                }
            }
            _ => {}
        }
    }
    scan
}

fn map_rule_kind<F>(kind: &RuleKind, mapper: &mut F) -> RuleKind
where
    F: FnMut(&str) -> String,
{
    match kind {
        RuleKind::Style { selector, declarations } => {
            RuleKind::Style { selector: mapper(selector), declarations: declarations.clone() }
        }
        RuleKind::AtRule { name, prelude, children } => RuleKind::AtRule {
            name: name.clone(),
            prelude: prelude.clone(),
            children: children
                .iter()
                .map(|child| CssRule {
                    order: child.order,
                    kind: map_rule_kind(&child.kind, mapper),
                })
                .collect(),
        },
    }
}

fn map_important(kind: &RuleKind, important: bool) -> RuleKind {
    match kind {
        RuleKind::Style { selector, declarations } => RuleKind::Style {
            selector: selector.clone(),
            declarations: declarations
                .iter()
                .cloned()
                .map(|declaration| declaration.with_important(important))
                .collect(),
        },
        RuleKind::AtRule { name, prelude, children } => RuleKind::AtRule {
            name: name.clone(),
            prelude: prelude.clone(),
            children: children.iter().map(|child| child.with_important(important)).collect(),
        },
    }
}

fn render_rules(rules: &[CssRule], mode: CssSerializationMode, indent: usize) -> String {
    let mut ordered = rules.iter().collect::<Vec<_>>();
    ordered.sort_by(|left, right| compare_rules(left, right, mode));

    let separator = match mode {
        CssSerializationMode::Pretty => "\n",
        CssSerializationMode::Minified => "",
    };

    ordered.iter().map(|rule| render_rule(rule, mode, indent)).collect::<Vec<_>>().join(separator)
}

fn compare_rules(left: &CssRule, right: &CssRule, mode: CssSerializationMode) -> Ordering {
    left.order
        .cmp(&right.order)
        .then_with(|| render_rule(left, mode, 0).cmp(&render_rule(right, mode, 0)))
}

fn render_rule(rule: &CssRule, mode: CssSerializationMode, indent: usize) -> String {
    match &rule.kind {
        RuleKind::Style { selector, declarations } => {
            render_style_rule(selector, declarations, mode, indent)
        }
        RuleKind::AtRule { name, prelude, children } => {
            let prefix =
                if prelude.is_empty() { format!("@{name}") } else { format!("@{name} {prelude}") };
            let body = render_rules(children, mode, indent + 2);

            match mode {
                CssSerializationMode::Pretty => {
                    if body.is_empty() {
                        format!("{}{} {{}}", indentation(indent), prefix)
                    } else {
                        format!(
                            "{}{} {{\n{}\n{}}}",
                            indentation(indent),
                            prefix,
                            body,
                            indentation(indent)
                        )
                    }
                }
                CssSerializationMode::Minified => format!("{prefix}{{{body}}}"),
            }
        }
    }
}

fn render_style_rule(
    selector: &str,
    declarations: &[CssDeclaration],
    mode: CssSerializationMode,
    indent: usize,
) -> String {
    match mode {
        CssSerializationMode::Pretty => {
            let mut output = format!("{}{} {{", indentation(indent), selector);
            if declarations.is_empty() {
                output.push('}');
                return output;
            }

            output.push('\n');
            for declaration in declarations {
                output.push_str(&indentation(indent + 2));
                output.push_str(declaration.property());
                output.push_str(": ");
                output.push_str(declaration.value());
                if declaration.is_important() {
                    output.push_str(" !important");
                }
                output.push_str(";\n");
            }
            output.push_str(&indentation(indent));
            output.push('}');
            output
        }
        CssSerializationMode::Minified => {
            let mut output = format!("{selector}{{");
            for declaration in declarations {
                output.push_str(declaration.property());
                output.push(':');
                output.push_str(declaration.value());
                if declaration.is_important() {
                    output.push_str("!important");
                }
                output.push(';');
            }
            output.push('}');
            output
        }
    }
}

fn indentation(width: usize) -> String {
    " ".repeat(width)
}

#[cfg(test)]
mod tests {
    use super::{
        BrowserTarget, CssDeclaration, CssDocument, CssFeature, CssRule, CssSerializationMode,
        OrderKey, RuleOrderKey,
    };

    fn rule(order: OrderKey, selector: &str, property: &str, value: &str) -> CssRule {
        CssRule::style(order, selector, vec![CssDeclaration::new(property, value)])
    }

    #[test]
    fn serialization_is_independent_of_insertion_order() {
        let first = rule(OrderKey::new(0, 0, 2, 0), ".p-4", "padding", "1rem");
        let second = rule(OrderKey::new(0, 0, 1, 0), ".flex", "display", "flex");

        let mut left = CssDocument::new();
        left.push(first.clone());
        left.push(second.clone());

        let mut right = CssDocument::new();
        right.push(second);
        right.push(first);

        assert_eq!(
            left.to_css(CssSerializationMode::Minified),
            right.to_css(CssSerializationMode::Minified)
        );
        assert_eq!(
            left.to_css(CssSerializationMode::Minified),
            ".flex{display:flex;}.p-4{padding:1rem;}"
        );
    }

    #[test]
    fn pretty_serialization_supports_nested_at_rules_and_important_values() {
        let style = CssRule::style(
            OrderKey::default(),
            ".p-4",
            vec![CssDeclaration::new("padding", "1rem").with_important(true)],
        );
        let media =
            CssRule::at_rule(OrderKey::new(0, 1, 0, 0), "media", "(min-width: 768px)", vec![style]);
        let mut document = CssDocument::new();
        document.push(media);

        assert_eq!(
            document.to_css(CssSerializationMode::Pretty),
            "@media (min-width: 768px) {\n  .p-4 {\n    padding: 1rem !important;\n  }\n}"
        );
    }

    #[test]
    fn wide_order_keys_and_dependencies_round_trip() {
        let key = RuleOrderKey::new(1, 2, 3, 4, 5);
        assert_eq!(key.compact().expect("ranks fit").rule_order(), key);
        let declaration =
            CssDeclaration::new("background", "var(--stops)").with_dependency("--stops");
        assert_eq!(declaration.dependencies()[0].name, "--stops");
    }

    #[test]
    fn safari_target_flags_forced_color_adjust() {
        let mut document = CssDocument::new();
        document.push(CssRule::style(
            OrderKey::default(),
            ".x",
            vec![CssDeclaration::new("forced-color-adjust", "none")],
        ));

        assert_eq!(
            document.browser_support(BrowserTarget::Safari15).unsupported,
            vec![CssFeature::ForcedColorAdjust]
        );
    }

    #[test]
    fn browser_support_analysis_is_recursive_and_deterministic() {
        let style = CssRule::style(
            OrderKey::default(),
            ".demo",
            vec![
                CssDeclaration::new("color", "color-mix(in srgb, red 50%, transparent)"),
                CssDeclaration::new("field-sizing", "content"),
            ],
        );
        let media = CssRule::at_rule(OrderKey::new(0, 1, 0, 0), "media", "print", vec![style]);
        let mut document = CssDocument::new();
        document.push(media);

        let report = document.browser_support(BrowserTarget::Safari15);
        assert_eq!(report.required, vec![CssFeature::ColorMix, CssFeature::FieldSizing]);
        assert_eq!(report.unsupported, report.required);
        assert!(!report.is_supported());
        assert_eq!(BrowserTarget::parse("safari-15"), Some(BrowserTarget::Safari15));
    }

    #[test]
    fn container_unit_detection_ignores_url_contents() {
        let compatible_url = CssRule::style(
            OrderKey::default(),
            ".icon",
            vec![CssDeclaration::new("background-image", "url(/icons/2cqw.svg)")],
        );
        assert!(compatible_url.browser_support(BrowserTarget::Safari15).unsupported.is_empty());

        let container_length = CssRule::style(
            OrderKey::default(),
            ".box",
            vec![CssDeclaration::new("width", "calc(2cqw + 1px)")],
        );
        assert_eq!(
            container_length.browser_support(BrowserTarget::Safari15).unsupported,
            vec![CssFeature::ContainerUnits]
        );

        let parenthesized_url = CssRule::style(
            OrderKey::default(),
            ".icon",
            vec![CssDeclaration::new("background-image", "url(\"icons/(x.svg\") 2cqw")],
        );
        assert_eq!(
            parenthesized_url.browser_support(BrowserTarget::Safari15).unsupported,
            vec![CssFeature::ContainerUnits]
        );
    }

    #[test]
    fn modern_viewport_unit_detection_ignores_url_contents() {
        let compatible_url = CssRule::style(
            OrderKey::default(),
            ".icon",
            vec![CssDeclaration::new("background-image", "url(/icons/2dvh.svg)")],
        );
        assert!(compatible_url.browser_support(BrowserTarget::Safari15).unsupported.is_empty());

        let classic_viewport_length = CssRule::style(
            OrderKey::default(),
            ".box",
            vec![CssDeclaration::new("width", "calc(100vw + 100vh)")],
        );
        assert!(
            classic_viewport_length.browser_support(BrowserTarget::Safari15).unsupported.is_empty()
        );

        let viewport_length = CssRule::style(
            OrderKey::default(),
            ".box",
            vec![CssDeclaration::new("height", "calc(100dvh - 1px)")],
        );
        assert_eq!(
            viewport_length.browser_support(BrowserTarget::Safari15).unsupported,
            vec![CssFeature::ViewportUnitVariants]
        );
    }

    #[test]
    fn negated_supports_fallbacks_do_not_require_the_tested_feature() {
        let style = CssRule::style(
            OrderKey::default(),
            ".box",
            vec![CssDeclaration::new("padding", "1rem")],
        );
        let supports = CssRule::at_rule(
            OrderKey::default(),
            "supports",
            "(not (height: 100dvh))",
            vec![style],
        );

        assert!(supports.browser_support(BrowserTarget::Safari15).unsupported.is_empty());

        let positive = CssRule::at_rule(
            OrderKey::default(),
            "supports",
            "(height: 100dvh)",
            vec![CssRule::style(
                OrderKey::default(),
                ".box",
                vec![CssDeclaration::new("padding", "1rem")],
            )],
        );
        assert_eq!(
            positive.browser_support(BrowserTarget::Safari15).unsupported,
            vec![CssFeature::ViewportUnitVariants]
        );
    }

    #[test]
    fn at_rule_preconditions_contribute_browser_features() {
        let style = CssRule::style(
            OrderKey::default(),
            ".box",
            vec![CssDeclaration::new("padding", "1rem")],
        );
        let media =
            CssRule::at_rule(OrderKey::default(), "media", "(min-width: 100dvh)", vec![style]);

        assert_eq!(
            media.browser_support(BrowserTarget::Safari15).unsupported,
            vec![CssFeature::ViewportUnitVariants]
        );
    }

    #[test]
    fn calc_keyword_detection_is_scoped_to_math_functions() {
        let font_name = CssRule::style(
            OrderKey::default(),
            ".demo",
            vec![CssDeclaration::new("font-family", "infinity")],
        );
        assert!(font_name.browser_support(BrowserTarget::Safari15).unsupported.is_empty());

        let radius = CssRule::style(
            OrderKey::default(),
            ".demo",
            vec![CssDeclaration::new("border-radius", "calc(infinity * 1px)")],
        );
        assert_eq!(
            radius.browser_support(BrowserTarget::Safari15).unsupported,
            vec![CssFeature::CalcKeywords]
        );
    }

    #[test]
    fn safari15_support_matches_safari_15_0_floors() {
        // Floors verified against MDN browser-compat-data for Safari 15.0
        // (September 2021), the 15.x series floor: oklch()/masking 15.4,
        // color-mix() 16.2, light-dark() 17.5, content-visibility and
        // unprefixed backdrop-filter 18.0, field-sizing 26.2.
        for feature in [
            CssFeature::ColorMix,
            CssFeature::LightDark,
            CssFeature::Oklch,
            CssFeature::ContentVisibility,
            CssFeature::FieldSizing,
            CssFeature::BackdropFilter,
            CssFeature::Masking,
            CssFeature::ContainerUnits,
            CssFeature::ViewportUnitVariants,
            CssFeature::CalcKeywords,
            CssFeature::CascadeLayers,
        ] {
            assert!(!BrowserTarget::Safari15.supports(feature), "{feature:?} is newer than 15.0");
            assert!(BrowserTarget::Modern.supports(feature));
            assert!(BrowserTarget::Evergreen.supports(feature));
            assert!(!BrowserTarget::Legacy.supports(feature));
        }
    }
}

#[cfg(test)]
mod scope_tests {
    use super::*;

    fn style(selector: &str) -> CssRule {
        CssRule::style(
            OrderKey::new(0, 0, 0, 0),
            selector,
            vec![CssDeclaration::new("display", "flex")],
        )
    }

    #[test]
    fn prefixes_complex_selectors_with_the_scope() {
        let mut document = CssDocument::new();
        document.push(style(".flex"));
        document.push(style(".hover\\:bg-red-500:hover"));
        let scoped =
            document.scoped("[data-plugin-scope=\"a\"]").to_css(CssSerializationMode::Minified);
        assert!(scoped.contains("[data-plugin-scope=\"a\"] .flex"), "{scoped}");
        assert!(scoped.contains("[data-plugin-scope=\"a\"] .hover\\:bg-red-500:hover"), "{scoped}");
    }

    #[test]
    fn folds_document_level_selectors_onto_the_scope() {
        let mut document = CssDocument::new();
        document.push(style(":root"));
        document.push(style("html"));
        let scoped =
            document.scoped("[data-plugin-scope=\"a\"]").to_css(CssSerializationMode::Minified);
        assert!(!scoped.contains(":root"), "{scoped}");
        assert!(!scoped.contains(" html"), "{scoped}");
        assert!(scoped.contains("[data-plugin-scope=\"a\"]{"), "{scoped}");
    }

    #[test]
    fn keeps_comma_lists_inside_functional_pseudo_classes_atomic() {
        let mut document = CssDocument::new();
        document.push(style(".a:is(.x, .y), .b"));
        let scoped =
            document.scoped("[data-plugin-scope=\"a\"]").to_css(CssSerializationMode::Minified);
        assert!(
            scoped
                .contains("[data-plugin-scope=\"a\"] .a:is(.x, .y), [data-plugin-scope=\"a\"] .b"),
            "{scoped}"
        );
    }

    #[test]
    fn never_rewrites_keyframe_offsets() {
        let keyframes = CssRule::at_rule(
            OrderKey::new(0, 0, 0, 0),
            "keyframes",
            "spin",
            vec![style("from"), style("to")],
        );
        let mut document = CssDocument::new();
        document.push(keyframes);
        let scoped =
            document.scoped("[data-plugin-scope=\"a\"]").to_css(CssSerializationMode::Minified);
        assert!(scoped.contains("from{"), "{scoped}");
        assert!(!scoped.contains("[data-plugin-scope=\"a\"] from"), "{scoped}");
    }

    #[test]
    fn distributes_scope_lists_over_every_selector() {
        let mut document = CssDocument::new();
        document.push(style(".flex"));
        let scoped = document.scoped(".widget-a, .widget-b").to_css(CssSerializationMode::Minified);
        assert!(scoped.contains(".widget-a .flex"), "{scoped}");
        assert!(scoped.contains(".widget-b .flex"), "{scoped}");
        assert!(!scoped.contains(".widget-a,"), "{scoped}");
    }

    #[test]
    fn strips_chained_document_prefixes_from_compound_selectors() {
        let mut document = CssDocument::new();
        document.push(style("html body .flex"));
        let scoped =
            document.scoped("[data-plugin-scope=\"a\"]").to_css(CssSerializationMode::Minified);
        assert!(scoped.contains("[data-plugin-scope=\"a\"] .flex"), "{scoped}");
        assert!(!scoped.contains("body"), "{scoped}");
    }

    #[test]
    fn folds_compound_document_selectors_onto_the_scope() {
        let mut document = CssDocument::new();
        document.push(style("html.dark .flex"));
        let scoped =
            document.scoped("[data-plugin-scope=\"a\"]").to_css(CssSerializationMode::Minified);
        assert!(scoped.contains("[data-plugin-scope=\"a\"].dark .flex"), "{scoped}");
    }

    #[test]
    fn strips_root_combinator_prefixes() {
        let mut document = CssDocument::new();
        document.push(style(":root .flex"));
        let scoped =
            document.scoped("[data-plugin-scope=\"a\"]").to_css(CssSerializationMode::Minified);
        assert!(scoped.contains("[data-plugin-scope=\"a\"] .flex"), "{scoped}");
        assert!(!scoped.contains(":root"), "{scoped}");
    }

    #[test]
    fn keeps_child_combinators_after_document_prefixes() {
        let mut document = CssDocument::new();
        document.push(style("body > .card"));
        let scoped = document.scoped(".widget").to_css(CssSerializationMode::Minified);
        assert!(scoped.contains(".widget > .card"), "{scoped}");
        assert!(!scoped.contains(".widget .card{"), "{scoped}");
    }

    #[test]
    fn sibling_combinators_after_document_elements_never_match() {
        let mut document = CssDocument::new();
        document.push(style("body + .card"));
        document.push(style("html body ~ .card"));
        let scoped = document.scoped(".widget").to_css(CssSerializationMode::Minified);
        assert!(!scoped.contains(".widget + .card"), "{scoped}");
        assert!(!scoped.contains(".widget ~ .card"), "{scoped}");
        assert!(scoped.contains(".widget :is(body + .card):not(*)"), "{scoped}");
    }

    #[test]
    fn folds_trailing_document_elements_onto_compound_scope() {
        let mut document = CssDocument::new();
        document.push(style("html.dark body"));
        let scoped = document.scoped(".widget").to_css(CssSerializationMode::Minified);
        assert!(scoped.contains(".widget.dark{"), "{scoped}");
        assert!(!scoped.contains(" body"), "{scoped}");
    }

    #[test]
    fn scopes_selectors_inside_media_queries_but_not_offsets() {
        let media = CssRule::at_rule(
            OrderKey::new(0, 0, 0, 0),
            "media",
            "(min-width: 768px)",
            vec![style(".md\\:flex")],
        );
        let mut document = CssDocument::new();
        document.push(media);
        let scoped =
            document.scoped("[data-plugin-scope=\"a\"]").to_css(CssSerializationMode::Minified);
        assert!(scoped.contains("[data-plugin-scope=\"a\"] .md\\:flex"), "{scoped}");
    }
}
