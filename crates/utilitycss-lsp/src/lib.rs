//! IDE services for utilitycss using the standard Language Server Protocol.
//!
//! The server keeps editor lifecycle state at the adapter boundary, delegates extraction and
//! semantics to the Rust compiler crates, and exposes diagnostics, completion, and hover data.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::Mutex,
};

use tower_lsp::{
    jsonrpc::Result,
    lsp_types::{
        CompletionItem, CompletionItemKind, CompletionOptions, CompletionParams,
        CompletionResponse, Diagnostic as LspDiagnostic, DiagnosticSeverity,
        DidChangeTextDocumentParams, DidChangeWatchedFilesParams,
        DidChangeWatchedFilesRegistrationOptions, DidCloseTextDocumentParams,
        DidOpenTextDocumentParams, Documentation, FileSystemWatcher, Hover, HoverContents,
        HoverParams, InitializeParams, InitializeResult, InitializedParams, MarkedString,
        MessageType, Position, Range, Registration, ServerCapabilities, TextDocumentSyncCapability,
        TextDocumentSyncKind, Url,
    },
    Client, LanguageServer,
};
use utilitycss_compiler::{CandidateInput, Compiler, CompilerConfig, SourceInput};
use utilitycss_config::ConfigFile;
use utilitycss_diagnostics::Severity;
use utilitycss_extractor::{extract_for_framework, Framework};
use utilitycss_scanner::ExtractionMode;
use utilitycss_span::{SourceId, Span};
use utilitycss_swc::{extract as extract_swc, SourceKind as SwcSourceKind};

/// The server backend shared by all LSP requests.
#[derive(Debug)]
pub struct Backend {
    client: Client,
    state: Mutex<ServerState>,
}

#[derive(Debug)]
struct WorkspaceState {
    compiler: Compiler,
    config_path: PathBuf,
}

impl Default for WorkspaceState {
    fn default() -> Self {
        Self { compiler: Compiler::default(), config_path: PathBuf::new() }
    }
}

#[derive(Debug, Default)]
struct ServerState {
    compiler: Compiler,
    documents: BTreeMap<Url, String>,
    workspaces: BTreeMap<PathBuf, WorkspaceState>,
}

impl Backend {
    /// Creates a backend connected to an LSP client.
    #[must_use]
    pub fn new(client: Client) -> Self {
        Self { client, state: Mutex::new(ServerState::default()) }
    }

    async fn update_document(&self, uri: Url, content: String) {
        let diagnostics = {
            let Ok(mut state) = self.state.lock() else {
                self.client
                    .log_message(MessageType::ERROR, "utilitycss LSP state is poisoned")
                    .await;
                return;
            };
            let diagnostics = compile_document(&mut state, &uri, &content);
            state.documents.insert(uri.clone(), content);
            diagnostics
        };
        self.client.publish_diagnostics(uri, diagnostics, None).await;
    }

    async fn refresh_documents(&self) {
        let documents = self
            .state
            .lock()
            .ok()
            .map(|state| {
                state
                    .documents
                    .iter()
                    .map(|(uri, text)| (uri.clone(), text.clone()))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let updates = {
            let Ok(mut state) = self.state.lock() else {
                return;
            };
            documents
                .into_iter()
                .map(|(uri, text)| {
                    let diagnostics = compile_document(&mut state, &uri, &text);
                    (uri, diagnostics)
                })
                .collect::<Vec<_>>()
        };
        for (uri, diagnostics) in updates {
            self.client.publish_diagnostics(uri, diagnostics, None).await;
        }
    }
}

#[tower_lsp::async_trait]
impl LanguageServer for Backend {
    async fn initialize(&self, params: InitializeParams) -> Result<InitializeResult> {
        for root in workspace_roots(&params) {
            let config_path = root.join("utilitycss.json");
            let mut workspace =
                WorkspaceState { compiler: Compiler::default(), config_path: config_path.clone() };
            let message = match load_workspace_config(&config_path) {
                Ok(Some(config)) => {
                    workspace.compiler.replace_config(config);
                    format!("loaded workspace configuration {}", config_path.display())
                }
                Ok(None) => {
                    format!(
                        "no utilitycss.json found for {}; using built-in defaults",
                        root.display()
                    )
                }
                Err(error) => {
                    format!("workspace configuration error: {error}; using built-in defaults")
                }
            };
            if let Ok(mut state) = self.state.lock() {
                state.workspaces.insert(root, workspace);
            }
            self.client.log_message(MessageType::INFO, message).await;
        }
        Ok(InitializeResult {
            capabilities: ServerCapabilities {
                text_document_sync: Some(TextDocumentSyncCapability::Kind(
                    TextDocumentSyncKind::FULL,
                )),
                completion_provider: Some(CompletionOptions::default()),
                hover_provider: Some(tower_lsp::lsp_types::HoverProviderCapability::Simple(true)),
                ..Default::default()
            },
            ..Default::default()
        })
    }

    async fn initialized(&self, _: InitializedParams) {
        self.client.log_message(MessageType::INFO, "utilitycss language server initialized").await;
        let registration = serde_json::to_value(DidChangeWatchedFilesRegistrationOptions {
            watchers: vec![FileSystemWatcher {
                glob_pattern: "**/utilitycss.json".to_owned().into(),
                kind: None,
            }],
        })
        .ok()
        .map(|register_options| Registration {
            id: "utilitycss-config-watch".to_owned(),
            method: "workspace/didChangeWatchedFiles".to_owned(),
            register_options: Some(register_options),
        });
        if let Some(registration) = registration {
            if let Err(error) = self.client.register_capability(vec![registration]).await {
                self.client
                    .log_message(
                        MessageType::WARNING,
                        format!("configuration watching is unavailable: {error}"),
                    )
                    .await;
            }
        }
    }

    async fn shutdown(&self) -> Result<()> {
        Ok(())
    }

    async fn did_change_watched_files(&self, params: DidChangeWatchedFilesParams) {
        let results = {
            let Ok(mut state) = self.state.lock() else { return };
            let roots = state
                .workspaces
                .iter()
                .filter(|(_, workspace)| {
                    params.changes.iter().any(|event| {
                        event
                            .uri
                            .clone()
                            .to_file_path()
                            .ok()
                            .is_some_and(|path| same_path(&path, &workspace.config_path))
                    })
                })
                .map(|(root, _)| root.clone())
                .collect::<Vec<_>>();
            roots
                .into_iter()
                .filter_map(|root| state.workspaces.get_mut(&root).map(reload_workspace_config))
                .collect::<Vec<_>>()
        };
        if results.is_empty() {
            return;
        }
        let mut reloaded = false;
        for result in results {
            match result {
                Ok(message) => {
                    reloaded = true;
                    self.client.log_message(MessageType::INFO, message).await;
                }
                Err(error) => {
                    self.client
                        .log_message(
                            MessageType::ERROR,
                            format!("workspace configuration reload failed: {error}; keeping previous semantics"),
                        )
                        .await;
                }
            }
        }
        if reloaded {
            self.refresh_documents().await;
        }
    }

    async fn did_open(&self, params: DidOpenTextDocumentParams) {
        self.update_document(params.text_document.uri, params.text_document.text).await;
    }

    async fn did_change(&self, params: DidChangeTextDocumentParams) {
        let Some(change) = params.content_changes.into_iter().last() else {
            return;
        };
        self.update_document(params.text_document.uri, change.text).await;
    }

    async fn did_close(&self, params: DidCloseTextDocumentParams) {
        let uri = params.text_document.uri;
        if let Ok(mut state) = self.state.lock() {
            state.documents.remove(&uri);
            compiler_for_uri_mut(&mut state, &uri).remove_source(&SourceId::new(uri.to_string()));
        }
        self.client.publish_diagnostics(uri, Vec::new(), None).await;
    }

    async fn completion(&self, params: CompletionParams) -> Result<Option<CompletionResponse>> {
        let uri = params.text_document_position.text_document.uri;
        let items = self
            .state
            .lock()
            .ok()
            .map(|mut state| {
                compiler_for_uri_mut(&mut state, &uri)
                    .completions("")
                    .into_iter()
                    .map(|item| CompletionItem {
                        label: item.label,
                        kind: Some(CompletionItemKind::CLASS),
                        detail: Some(item.detail),
                        documentation: Some(Documentation::String(item.documentation)),
                        ..Default::default()
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        Ok(Some(CompletionResponse::Array(items)))
    }

    async fn hover(&self, params: HoverParams) -> Result<Option<Hover>> {
        let uri = params.text_document_position_params.text_document.uri;
        let position = params.text_document_position_params.position;
        let source = self.state.lock().ok().and_then(|state| state.documents.get(&uri).cloned());
        let Some(source) = source else {
            return Ok(None);
        };
        let Some(word) = word_at_position(&source, position) else {
            return Ok(None);
        };
        let Some((info, class_list_css)) = self.state.lock().ok().and_then(|mut state| {
            let compiler = compiler_for_uri_mut(&mut state, &uri);
            let info = compiler.hover(&word)?;
            let class_list_css = class_list_for_document(&uri, &source, position)
                .filter(|class_list| class_list.split_whitespace().nth(1).is_some())
                .and_then(|class_list| compiler.preview_class_list(&class_list).ok())
                .map(|output| output.css().to_owned())
                .filter(|css| !css.is_empty());
            Some((info, class_list_css))
        }) else {
            return Ok(None);
        };
        let mut content = format!("{}\n\n`{}`", info.description, info.candidate);
        if let Some(css) = info.css {
            content.push_str(&format!("\n\n```css\n{css}\n```"));
        }
        if let Some(css) = class_list_css {
            content.push_str(&format!("\n\nGenerated class-list CSS:\n\n```css\n{css}\n```"));
        }
        Ok(Some(Hover {
            contents: HoverContents::Scalar(MarkedString::String(content)),
            range: None,
        }))
    }
}

fn workspace_roots(params: &InitializeParams) -> Vec<PathBuf> {
    let folders = params
        .workspace_folders
        .as_ref()
        .map(|folders| {
            folders
                .iter()
                .filter_map(|folder| folder.uri.clone().to_file_path().ok())
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    if !folders.is_empty() {
        return folders;
    }
    params.root_uri.clone().and_then(|uri| uri.to_file_path().ok()).into_iter().collect()
}

fn workspace_for_uri(state: &ServerState, uri: &Url) -> Option<PathBuf> {
    let path = uri.clone().to_file_path().ok()?;
    state
        .workspaces
        .keys()
        .filter(|root| path.starts_with(root))
        .max_by_key(|root| root.components().count())
        .cloned()
}

fn compiler_for_uri_mut<'a>(state: &'a mut ServerState, uri: &Url) -> &'a mut Compiler {
    if let Some(root) = workspace_for_uri(state, uri) {
        if let Some(workspace) = state.workspaces.get_mut(&root) {
            return &mut workspace.compiler;
        }
    }
    &mut state.compiler
}

fn compiler_config(file: &ConfigFile) -> CompilerConfig {
    CompilerConfig::new()
        .with_theme(file.theme().clone())
        .with_utility_registry(file.utilities().clone())
        .with_variant_registry(file.variants().clone())
        .with_preset_name(file.preset().name())
        .with_browser_target(file.browser_target())
        .with_serialization_mode(file.serialization_mode())
}

fn load_workspace_config(path: &Path) -> std::result::Result<Option<CompilerConfig>, String> {
    if !path.exists() {
        return Ok(None);
    }
    let file = utilitycss_config::load(path).map_err(|error| error.to_string())?;
    Ok(Some(compiler_config(&file)))
}

fn reload_workspace_config(workspace: &mut WorkspaceState) -> std::result::Result<String, String> {
    let path = workspace.config_path.clone();
    match load_workspace_config(&path) {
        Ok(Some(config)) => {
            workspace.compiler.replace_config(config);
            Ok(format!("reloaded workspace configuration {}", path.display()))
        }
        Ok(None) => {
            workspace.compiler.replace_config(CompilerConfig::new());
            Ok("workspace configuration removed; using built-in defaults".to_owned())
        }
        Err(error) => Err(error),
    }
}

fn same_path(left: &Path, right: &Path) -> bool {
    let canonical_left = left.canonicalize().unwrap_or_else(|_| left.to_path_buf());
    let canonical_right = right.canonicalize().unwrap_or_else(|_| right.to_path_buf());
    canonical_left == canonical_right
}

fn compile_document(state: &mut ServerState, uri: &Url, content: &str) -> Vec<LspDiagnostic> {
    let source_id = SourceId::new(uri.to_string());
    let source = SourceInput::new(source_id.clone(), content.to_owned()).with_path(uri.path());
    let candidates = extract_candidates(uri, content);
    let compiler = compiler_for_uri_mut(state, uri);
    match candidates {
        Ok(candidates) => {
            if let Err(error) = compiler.update_source_with_candidates(source, candidates) {
                compiler.remove_source(&source_id);
                return vec![error_diagnostic(content, error.to_string(), None)];
            }
        }
        Err(error) => {
            compiler.remove_source(&source_id);
            let span = error.offset().and_then(|offset| Span::new(offset, offset));
            return vec![error_diagnostic(content, error.to_string(), span)];
        }
    }

    compiler
        .build()
        .diagnostics()
        .iter()
        .filter(|diagnostic| diagnostic.source().is_none_or(|source| source == &source_id))
        .map(|diagnostic| {
            let span = diagnostic.span();
            LspDiagnostic {
                range: span
                    .map(|span| lsp_range(content, span))
                    .unwrap_or_else(|| lsp_range(content, Span::empty(0))),
                severity: Some(match diagnostic.severity() {
                    Severity::Error => DiagnosticSeverity::ERROR,
                    Severity::Warning => DiagnosticSeverity::WARNING,
                    Severity::Note => DiagnosticSeverity::INFORMATION,
                    Severity::Help => DiagnosticSeverity::HINT,
                }),
                code: Some(tower_lsp::lsp_types::NumberOrString::String(
                    diagnostic.code().to_string(),
                )),
                message: lsp_diagnostic_message(diagnostic),
                ..Default::default()
            }
        })
        .collect()
}

fn lsp_diagnostic_message(diagnostic: &utilitycss_diagnostics::Diagnostic) -> String {
    let mut message = diagnostic.message().to_owned();
    if let Some(help) = diagnostic.help() {
        message.push_str(&format!(" ({help})"));
    }
    if let Some(explanation) = diagnostic.explanation() {
        message.push_str(&format!(" — {explanation}"));
    }
    if !diagnostic.suggestions().is_empty() {
        let suggestions = diagnostic
            .suggestions()
            .iter()
            .map(|suggestion| suggestion.replacement.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        message.push_str(&format!(" Suggestions: {suggestions}"));
    }
    message
}

/// Extraction failures from either the SWC or framework extractor.
#[derive(Debug)]
enum LspExtractionError {
    Swc(utilitycss_swc::ExtractionError),
    Framework(utilitycss_extractor::ExtractionError),
}

impl LspExtractionError {
    fn offset(&self) -> Option<u32> {
        match self {
            Self::Swc(error) => error.offset(),
            Self::Framework(_) => None,
        }
    }
}

impl std::fmt::Display for LspExtractionError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Swc(error) => write!(formatter, "{error}"),
            Self::Framework(error) => write!(formatter, "{error}"),
        }
    }
}

impl From<utilitycss_swc::ExtractionError> for LspExtractionError {
    fn from(error: utilitycss_swc::ExtractionError) -> Self {
        Self::Swc(error)
    }
}

impl From<utilitycss_extractor::ExtractionError> for LspExtractionError {
    fn from(error: utilitycss_extractor::ExtractionError) -> Self {
        Self::Framework(error)
    }
}

fn extract_candidates(
    uri: &Url,
    content: &str,
) -> std::result::Result<Vec<CandidateInput>, LspExtractionError> {
    match file_kind(uri.path()) {
        FileKind::JavaScript(kind) => Ok(extract_swc(content, kind)?
            .into_iter()
            .map(|candidate| {
                CandidateInput::new(candidate.raw(), candidate.span())
                    .with_extraction_mode(ExtractionMode::Ast)
            })
            .collect()),
        FileKind::Framework(framework) => Ok(extract_for_framework(content, framework)?
            .into_iter()
            .map(|candidate| {
                CandidateInput::new(candidate.raw(), candidate.span())
                    .with_extraction_mode(ExtractionMode::Static)
            })
            .collect()),
    }
}

enum FileKind {
    JavaScript(SwcSourceKind),
    Framework(Framework),
}

fn file_kind(path: &str) -> FileKind {
    let extension = Path::new(path)
        .extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_ascii_lowercase);
    match extension.as_deref() {
        Some("js") | Some("mjs") | Some("cjs") => FileKind::JavaScript(SwcSourceKind::JavaScript),
        Some("jsx") | Some("mjsx") | Some("cjsx") => FileKind::JavaScript(SwcSourceKind::Jsx),
        Some("ts") | Some("mts") | Some("cts") => FileKind::JavaScript(SwcSourceKind::TypeScript),
        Some("tsx") | Some("mtsx") | Some("ctsx") => FileKind::JavaScript(SwcSourceKind::Tsx),
        Some("vue") => FileKind::Framework(Framework::Vue),
        Some("svelte") => FileKind::Framework(Framework::Svelte),
        Some("astro") => FileKind::Framework(Framework::Astro),
        _ => FileKind::Framework(Framework::Html),
    }
}

fn error_diagnostic(source: &str, message: String, span: Option<Span>) -> LspDiagnostic {
    LspDiagnostic {
        range: span
            .map(|span| lsp_range(source, span))
            .unwrap_or_else(|| lsp_range(source, Span::empty(0))),
        severity: Some(DiagnosticSeverity::ERROR),
        message,
        ..Default::default()
    }
}

fn lsp_range(source: &str, span: Span) -> Range {
    Range { start: position_at(source, span.start()), end: position_at(source, span.end()) }
}

fn position_at(source: &str, offset: u32) -> Position {
    let offset = usize::try_from(offset).unwrap_or(source.len()).min(source.len());
    let prefix = source.get(..offset).unwrap_or_default();
    let line = prefix.bytes().filter(|byte| *byte == b'\n').count() as u32;
    let line_start = prefix.rfind('\n').map_or(0, |index| index + 1);
    let character = prefix[line_start..].encode_utf16().count() as u32;
    Position { line, character }
}

fn class_list_for_document(uri: &Url, source: &str, position: Position) -> Option<String> {
    if let FileKind::JavaScript(kind) = file_kind(uri.path()) {
        if let Some(offset) =
            offset_at(source, position).and_then(|offset| u32::try_from(offset).ok())
        {
            match utilitycss_swc::static_class_list_at_offset(source, kind, offset) {
                Ok(result) => return result,
                Err(_) => return class_list_at_position(source, position),
            }
        }
    }
    class_list_at_position(source, position)
}

fn class_list_at_position(source: &str, position: Position) -> Option<String> {
    let offset = offset_at(source, position)?;
    let bytes = source.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        for attribute in ["className", "v-bind:class", "class:list", ":class", "class"] {
            let Some(rest) = source.get(index..) else {
                break;
            };
            if !rest.starts_with(attribute) {
                continue;
            }
            let end = index + attribute.len();
            if !has_attribute_boundaries(source, index, end) || !inside_tag_attribute(source, index)
            {
                break;
            }
            let Some((open, close, quote)) = quoted_attribute_value(source, end) else {
                break;
            };
            if offset <= open || offset > close {
                break;
            }
            let content = source.get(open + 1..close)?;
            let dynamic_binding = attribute.starts_with(':') || attribute.starts_with("v-bind:");
            let content =
                if dynamic_binding { static_expression_string(content)? } else { content };
            if content.contains('\\') || (quote == b'`' && content.contains("${")) {
                return None;
            }
            return Some(content.to_owned());
        }
        index += 1;
    }
    None
}

fn static_expression_string(content: &str) -> Option<&str> {
    let bytes = content.as_bytes();
    let quote = *bytes.first().filter(|byte| matches!(byte, b'"' | b'\'' | b'`'))?;
    if bytes.last() != Some(&quote) || content.len() < 2 {
        return None;
    }
    let inner = content.get(1..content.len() - 1)?;
    if inner.bytes().any(|byte| byte == quote) || (quote == b'`' && inner.contains("${")) {
        return None;
    }
    Some(inner)
}

fn has_attribute_boundaries(source: &str, start: usize, end: usize) -> bool {
    let before = source.as_bytes().get(start.wrapping_sub(1));
    let after = source.as_bytes().get(end);
    before.is_none_or(|byte| byte.is_ascii_whitespace() || matches!(byte, b'<' | b'('))
        && after.is_none_or(|byte| byte.is_ascii_whitespace() || *byte == b'=')
}

fn inside_tag_attribute(source: &str, attribute_start: usize) -> bool {
    let bytes = source.as_bytes();
    let mut scan = attribute_start.min(bytes.len());
    let mut remaining = 8192;
    while scan > 0 && remaining > 0 {
        scan -= 1;
        remaining -= 1;
        if bytes[scan] == b'<' && tag_contains_attribute(bytes, scan, attribute_start) {
            return true;
        }
    }
    false
}

fn tag_contains_attribute(bytes: &[u8], tag_open: usize, attribute_start: usize) -> bool {
    let mut cursor = tag_open + 1;
    if !bytes.get(cursor).is_some_and(|byte| is_tag_name_start(*byte)) {
        return false;
    }
    while cursor < bytes.len() && is_tag_name_char(bytes[cursor]) {
        cursor += 1;
    }
    while cursor < bytes.len() {
        while cursor < bytes.len() && bytes[cursor].is_ascii_whitespace() {
            cursor += 1;
        }
        if cursor >= bytes.len() || bytes[cursor] == b'>' || cursor > attribute_start {
            return false;
        }
        if cursor == attribute_start {
            return true;
        }
        if bytes[cursor] == b'/' {
            cursor += 1;
            continue;
        }
        while cursor < bytes.len()
            && !bytes[cursor].is_ascii_whitespace()
            && !matches!(bytes[cursor], b'=' | b'>' | b'/')
        {
            cursor += 1;
        }
        while cursor < bytes.len() && bytes[cursor].is_ascii_whitespace() {
            cursor += 1;
        }
        if bytes.get(cursor) != Some(&b'=') {
            continue;
        }
        cursor += 1;
        while cursor < bytes.len() && bytes[cursor].is_ascii_whitespace() {
            cursor += 1;
        }
        match bytes.get(cursor) {
            Some(b'"' | b'\'' | b'`') => {
                let quote = bytes[cursor];
                cursor += 1;
                while cursor < bytes.len() {
                    if bytes[cursor] == b'\\' {
                        cursor += 2;
                        continue;
                    }
                    if bytes[cursor] == quote {
                        cursor += 1;
                        break;
                    }
                    cursor += 1;
                }
            }
            Some(&b'{') => {
                cursor = braced_expression_end(bytes, cursor);
            }
            _ => {
                while cursor < bytes.len()
                    && !bytes[cursor].is_ascii_whitespace()
                    && bytes[cursor] != b'>'
                {
                    cursor += 1;
                }
            }
        }
    }
    false
}

fn braced_expression_end(bytes: &[u8], start: usize) -> usize {
    let mut cursor = start;
    let mut depth = 0_u32;
    while cursor < bytes.len() {
        match bytes[cursor] {
            b'{' => depth = depth.saturating_add(1),
            b'}' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return cursor + 1;
                }
            }
            b'"' | b'\'' | b'`' => {
                let quote = bytes[cursor];
                cursor += 1;
                while cursor < bytes.len() {
                    if bytes[cursor] == b'\\' {
                        cursor += 2;
                        continue;
                    }
                    if bytes[cursor] == quote {
                        break;
                    }
                    cursor += 1;
                }
            }
            _ => {}
        }
        cursor += 1;
    }
    cursor
}

fn is_tag_name_start(byte: u8) -> bool {
    byte.is_ascii_alphabetic() || byte == b'_' || byte >= 0x80
}

fn is_tag_name_char(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b':' | b'_') || byte >= 0x80
}

fn quoted_attribute_value(source: &str, mut index: usize) -> Option<(usize, usize, u8)> {
    let bytes = source.as_bytes();
    while bytes.get(index).is_some_and(u8::is_ascii_whitespace) {
        index += 1;
    }
    if bytes.get(index) != Some(&b'=') {
        return None;
    }
    index += 1;
    while bytes.get(index).is_some_and(u8::is_ascii_whitespace) {
        index += 1;
    }
    let braced = bytes.get(index) == Some(&b'{');
    if braced {
        index += 1;
        while bytes.get(index).is_some_and(u8::is_ascii_whitespace) {
            index += 1;
        }
    }
    let quote = *bytes.get(index).filter(|byte| matches!(byte, b'"' | b'\'' | b'`'))?;
    let mut close = index + 1;
    while close < bytes.len() {
        if bytes[close] == b'\\' {
            close += 2;
            continue;
        }
        if bytes[close] == quote {
            if braced {
                let mut expression_end = close + 1;
                while bytes.get(expression_end).is_some_and(u8::is_ascii_whitespace) {
                    expression_end += 1;
                }
                if bytes.get(expression_end) != Some(&b'}') {
                    return None;
                }
            }
            return Some((index, close, quote));
        }
        close += 1;
    }
    None
}

fn word_at_position(source: &str, position: Position) -> Option<String> {
    let offset = offset_at(source, position)?;
    let bytes = source.as_bytes();
    let mut start = offset.min(bytes.len());
    let mut end = start;
    while start > 0
        && !bytes[start - 1].is_ascii_whitespace()
        && !matches!(bytes[start - 1], b'"' | b'\'' | b'`' | b'<' | b'>')
    {
        start -= 1;
    }
    while end < bytes.len()
        && !bytes[end].is_ascii_whitespace()
        && !matches!(bytes[end], b'"' | b'\'' | b'`' | b'<' | b'>')
    {
        end += 1;
    }
    source.get(start..end).filter(|word| !word.is_empty()).map(str::to_owned)
}

fn offset_at(source: &str, position: Position) -> Option<usize> {
    let mut line = 0_u32;
    let mut offset = 0_usize;
    for segment in source.split_inclusive('\n') {
        if line == position.line {
            let mut utf16 = 0_u32;
            for (index, character) in segment.char_indices() {
                if utf16 >= position.character {
                    return Some(offset + index);
                }
                utf16 = utf16.saturating_add(character.len_utf16() as u32);
            }
            return Some(offset + segment.trim_end_matches('\n').len());
        }
        line += 1;
        offset += segment.len();
    }
    if line == position.line {
        Some(offset)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::{
        class_list_at_position, class_list_for_document, compile_document, file_kind,
        load_workspace_config, lsp_range, offset_at, position_at, reload_workspace_config,
        word_at_position, FileKind, ServerState, WorkspaceState,
    };
    use tower_lsp::lsp_types::{NumberOrString, Position, Url};
    use utilitycss_compiler::BrowserTarget;
    use utilitycss_compiler::CompilerConfig;
    use utilitycss_span::Span;

    #[test]
    fn uses_parser_backed_class_list_detection_for_javascript_files() {
        let uri = Url::parse("file:///src/App.tsx").expect("uri parses");

        let dynamic = r#"const html = 'class="flex p-4"';"#;
        let offset = dynamic.find("flex").expect("token exists") as u32;
        assert_eq!(class_list_for_document(&uri, dynamic, position_at(dynamic, offset)), None);

        let static_jsx = r#"const view = <div className="flex p-4" />;"#;
        let offset = static_jsx.find("p-4").expect("token exists") as u32;
        assert_eq!(
            class_list_for_document(&uri, static_jsx, position_at(static_jsx, offset)).as_deref(),
            Some("flex p-4")
        );

        let comparison = r#"const view = <div data-x={a < b} className="flex p-4" />;"#;
        let offset = comparison.find("p-4").expect("token exists") as u32;
        assert_eq!(
            class_list_for_document(&uri, comparison, position_at(comparison, offset)).as_deref(),
            Some("flex p-4")
        );
    }

    #[test]
    fn falls_back_to_heuristic_detection_when_javascript_does_not_parse() {
        let uri = Url::parse("file:///src/App.jsx").expect("uri parses");
        let broken = "const = ;\nconst view = <div className=\"flex p-4\" />;";
        let offset = broken.find("p-4").expect("token exists") as u32;

        assert_eq!(
            class_list_for_document(&uri, broken, position_at(broken, offset)).as_deref(),
            Some("flex p-4")
        );
    }

    #[test]
    fn detects_source_kinds_from_editor_paths() {
        assert!(matches!(file_kind("src/App.tsx"), FileKind::JavaScript(_)));
        assert!(matches!(file_kind("src/App.vue"), FileKind::Framework(_)));
        assert!(matches!(file_kind("src/App.html"), FileKind::Framework(_)));
    }

    #[test]
    fn converts_utf8_byte_spans_to_utf16_lsp_positions() {
        let source = "é\n<div class=\"p-4\">";
        let start = source.find("p-4").expect("candidate exists") as u32;
        let range = lsp_range(source, Span::new(start, start + 3).expect("span is valid"));

        assert_eq!(range.start.line, 1);
        assert_eq!(range.start.character, 12);
        assert_eq!(position_at(source, start), range.start);
    }

    #[test]
    fn maps_lsp_positions_and_extracts_hover_words() {
        let source = "<div class=\"p-4\">";
        let position = Position { line: 0, character: 13 };

        assert_eq!(offset_at(source, position), Some(13));
        assert_eq!(word_at_position(source, position).as_deref(), Some("p-4"));
        assert!(Url::parse("file:///src/App.tsx").is_ok());
    }

    #[test]
    fn extracts_static_class_lists_for_generated_css_preview() {
        for (source, expected) in [
            (r#"<div class="flex p-4"></div>"#, "flex p-4"),
            (r#"<p>Don't</p><div class="flex p-4"></div>"#, "flex p-4"),
            (r#"<div title="Don't do it" class="flex p-4"></div>"#, "flex p-4"),
            (r#"<div title="a > b" class="flex p-4"></div>"#, "flex p-4"),
            (r#"<div data-note='he said "hi" > ok' class="flex p-4"></div>"#, "flex p-4"),
            (r#"const view = <_Button className="flex p-4" />;"#, "flex p-4"),
            (r#"const view = <div data-x={a < b} className="flex p-4" />;"#, "flex p-4"),
            (r#"const view = <div style={{ color: 'red' }} className="flex p-4" />;"#, "flex p-4"),
            (
                r#"const x = "<";
const view = <div className="flex p-4" />;"#,
                "flex p-4",
            ),
            (r#"const view = <div className={"flex p-4"} />;"#, "flex p-4"),
            (
                r#"const view = <div className={`flex
p-4`} />;"#,
                "flex\np-4",
            ),
            (r#"<div v-bind:class="'flex p-4'"></div>"#, "flex p-4"),
            (r#"<div class:list="flex p-4"></div>"#, "flex p-4"),
        ] {
            let offset = source.find("p-4").expect("class token exists") as u32;
            let position = position_at(source, offset);
            assert_eq!(class_list_at_position(source, position).as_deref(), Some(expected));
        }

        for dynamic in [
            r#"const view = <div className={`flex ${kind}`} />;"#,
            r#"const view = <div className={"flex " + kind} />;"#,
            r#"<div class:list={'flex ' + kind}></div>"#,
            r#"<div title="class='flex p-4'"></div>"#,
            r#"const html = 'class="flex p-4"';"#,
        ] {
            let offset = dynamic.find("flex").expect("class token exists") as u32;
            assert_eq!(class_list_at_position(dynamic, position_at(dynamic, offset)), None);
        }
    }

    #[test]
    fn compiles_editor_documents_with_host_specific_extraction() {
        let uri = Url::parse("file:///src/Button.tsx").expect("URI is valid");
        let mut state = ServerState::default();
        let diagnostics = compile_document(
            &mut state,
            &uri,
            r#"export const Button = () => <button className="flex p-4" />;"#,
        );

        assert!(diagnostics.is_empty());
        let css = state.compiler.build().css().to_owned();
        assert!(css.contains(".flex{"));
        assert!(css.contains(".p-4{"));
    }

    #[test]
    fn workspace_configures_and_reloads_compiler_semantics() {
        let root = std::env::temp_dir().join(format!("utilitycss-lsp-test-{}", std::process::id()));
        std::fs::create_dir_all(&root).expect("temporary workspace exists");
        let config_path = root.join("utilitycss.json");
        std::fs::write(&config_path, r##"{"theme":{"colors":{"brand":"#123456"}}}"##)
            .expect("configuration writes");

        let config = load_workspace_config(&config_path)
            .expect("configuration parses")
            .expect("configuration exists");
        assert!(config.theme().color("brand").is_some());

        let mut workspace =
            WorkspaceState { config_path: config_path.clone(), ..Default::default() };
        reload_workspace_config(&mut workspace).expect("configuration reloads");
        assert!(workspace.compiler.hover("bg-brand").and_then(|info| info.css).is_some());

        std::fs::remove_file(&config_path).expect("configuration removes");
        reload_workspace_config(&mut workspace).expect("missing configuration falls back");
        assert!(workspace.compiler.hover("bg-brand").and_then(|info| info.css).is_none());
        std::fs::remove_dir(&root).expect("temporary workspace removes");
    }

    #[test]
    fn uses_workspace_specific_configuration_in_multiroot_sessions() {
        let suffix = std::process::id();
        let first = std::env::temp_dir().join(format!("utilitycss-lsp-one-{suffix}"));
        let second = std::env::temp_dir().join(format!("utilitycss-lsp-two-{suffix}"));
        std::fs::create_dir_all(&first).expect("first workspace exists");
        std::fs::create_dir_all(&second).expect("second workspace exists");
        let first_config = first.join("utilitycss.json");
        let second_config = second.join("utilitycss.json");
        std::fs::write(&first_config, r##"{"theme":{"colors":{"brand":"#111111"}}}"##)
            .expect("first configuration writes");
        std::fs::write(&second_config, r##"{"theme":{"colors":{"brand":"#222222"}}}"##)
            .expect("second configuration writes");

        let mut state = ServerState::default();
        for (root, path) in
            [(first.clone(), first_config.clone()), (second.clone(), second_config.clone())]
        {
            let config = load_workspace_config(&path)
                .expect("configuration parses")
                .expect("configuration exists");
            let mut workspace = WorkspaceState { config_path: path, ..Default::default() };
            workspace.compiler.replace_config(config);
            state.workspaces.insert(root, workspace);
        }

        let first_uri = Url::from_file_path(first.join("index.html")).expect("URI is valid");
        compile_document(&mut state, &first_uri, r#"<div class="bg-brand"></div>"#);
        let second_uri = Url::from_file_path(second.join("index.html")).expect("URI is valid");
        compile_document(&mut state, &second_uri, r#"<div class="bg-brand"></div>"#);

        let first_css = state
            .workspaces
            .get_mut(&first)
            .expect("first workspace exists")
            .compiler
            .build()
            .css()
            .to_owned();
        let second_css = state
            .workspaces
            .get_mut(&second)
            .expect("second workspace exists")
            .compiler
            .build()
            .css()
            .to_owned();
        assert!(first_css.contains("#111111"));
        assert!(!first_css.contains("#222222"));
        assert!(second_css.contains("#222222"));
        assert!(!second_css.contains("#111111"));

        for root in [&first, &second] {
            std::fs::remove_file(root.join("utilitycss.json")).expect("configuration removes");
            std::fs::remove_dir(root).expect("workspace removes");
        }
    }

    #[test]
    fn reports_global_browser_compatibility_warnings_for_open_documents() {
        let uri = Url::parse("file:///src/App.html").expect("URI is valid");
        let mut state = ServerState::default();
        state
            .compiler
            .replace_config(CompilerConfig::new().with_browser_target(BrowserTarget::Safari15));
        let diagnostics = compile_document(&mut state, &uri, r#"<div class="blur-sm"></div>"#);
        assert!(state.compiler.build().diagnostics().iter().any(|diagnostic| {
            diagnostic.code().as_str() == "browser.unsupported-feature"
                && diagnostic.source().is_none()
        }));

        assert!(diagnostics.iter().any(|diagnostic| {
            diagnostic.code
                == Some(NumberOrString::String("browser.unsupported-feature".to_owned()))
        }));
    }

    #[test]
    fn reports_source_spans_for_invalid_editor_candidates() {
        let uri = Url::parse("file:///src/App.html").expect("URI is valid");
        let mut state = ServerState::default();
        let diagnostics = compile_document(&mut state, &uri, r#"<div class="p-[]"></div>"#);

        assert_eq!(diagnostics.len(), 1);
        assert_eq!(
            diagnostics[0].code.as_ref().map(|code| match code {
                NumberOrString::String(code) => code.clone(),
                NumberOrString::Number(code) => code.to_string(),
            }),
            Some("syntax.empty-arbitrary-value".to_owned())
        );
        assert_eq!(diagnostics[0].range.start.line, 0);
    }
}
