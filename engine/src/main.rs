mod discovery;

use clap::{Parser, ValueEnum};
use discovery::Comparison;
use nice_code_engine::{SyntaxParser, is_test_path};
use rayon::prelude::*;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::io::IsTerminal;
use std::{
    collections::{HashMap, HashSet},
    fs,
    hash::{Hash, Hasher},
    path::{Path, PathBuf},
    process::Command,
    time::Instant,
};
use walkdir::WalkDir;

const EXTENSIONS: &[&str] = &[
    "js", "jsx", "ts", "tsx", "mjs", "cjs", "rs", "go", "dart", "java",
];
const IGNORED: &[&str] = &[
    ".git",
    "node_modules",
    "target",
    "build",
    "dist",
    ".dart_tool",
    ".next",
];
const SENSITIVE_WORDS: &[&str] = &[
    "token",
    "password",
    "secret",
    "authorization",
    "api_key",
    "api-key",
];
const SENSITIVE_LOGGING: &[&str] = &[
    "console.",
    "logger.",
    "tracing::",
    "log::",
    "println!",
    "eprintln!",
    "fmt.println",
];
const UNSTRUCTURED_LOGGING: &[&str] = &[
    "console.log(",
    "console.info(",
    "console.warn(",
    "console.error(",
    "println!(",
    "eprintln!(",
    "fmt.println(",
];

#[derive(Clone, Debug, ValueEnum)]
enum Format {
    Text,
    Json,
    Sarif,
    Agent,
}

#[derive(Parser, Debug)]
#[command(
    name = "nice-code",
    version,
    about = "Fast, source-backed engineering guardrails",
    long_about = "Review JavaScript, TypeScript, Rust, Go, Dart, and Java projects with a fast Rust engine.\n\nUse --changed for a focused local review, --all for a deliberate full scan, and --format agent or --format json for automation.",
    after_help = "Examples:\n  nice-code --changed --project .\n  nice-code --all --project .\n  nice-code --changed --format agent --project .\n  nice-code --changed --ci --format sarif --project . > nice-code.sarif\n  nice-code --explain AP-LOG-001\n\nExit status: 0 for success or advisory findings, 1 for blocked changes, 2 for setup errors."
)]
struct Args {
    #[arg(
        long,
        default_value = ".",
        value_name = "PATH",
        help = "Project directory to inspect"
    )]
    project: PathBuf,
    #[arg(
        long,
        conflicts_with = "all",
        help = "Inspect changed and untracked supported files"
    )]
    changed: bool,
    #[arg(long, help = "Inspect all supported files in the project")]
    all: bool,
    #[arg(
        long,
        help = "Compare GitHub CI changes and run native tools (including project-provided wrappers; use only with trusted projects)"
    )]
    ci: bool,
    #[arg(
        long,
        conflicts_with = "all",
        value_name = "REVISION",
        help = "Compare this exact commit with HEAD; overrides automatic CI base detection"
    )]
    base: Option<String>,
    #[arg(long, value_enum, default_value_t = Format::Text, help = "Output format: text, json, sarif, or agent")]
    format: Format,
    #[arg(long, conflicts_with = "format", help = "Shortcut for --format json")]
    json: bool,
    #[arg(long, help = "Shortcut for --format agent")]
    agent: bool,
    #[arg(long, help = "Include findings marked REVIEW in agent output")]
    include_review: bool,
    #[arg(long, help = "Show all human-readable findings")]
    verbose: bool,
    #[arg(
        long,
        value_delimiter = ',',
        value_name = "STATUS,...",
        help = "Filter findings by status"
    )]
    status: Option<Vec<String>>,
    #[arg(long, value_name = "N", help = "Limit displayed findings")]
    max_findings: Option<usize>,
    #[arg(
        long,
        help = "Print discovery, analysis, native-tool, and total timings"
    )]
    timings: bool,
    #[arg(
        long,
        conflicts_with = "no_cache",
        help = "Reuse safe local results for unchanged files"
    )]
    cache: bool,
    #[arg(long, help = "Disable local result caching")]
    no_cache: bool,
    #[arg(long, conflicts_with = "no_color", help = "Force terminal colors")]
    color: bool,
    #[arg(long, conflicts_with = "color", help = "Disable terminal colors")]
    no_color: bool,
    #[arg(
        long,
        value_name = "CHECK_ID",
        help = "Explain a check and show its source"
    )]
    explain: Option<String>,
    #[arg(
        long,
        value_name = "PATH",
        requires = "new_only",
        help = "Baseline file used with --new-only"
    )]
    baseline: Option<PathBuf>,
    #[arg(long, help = "Show only findings absent from the baseline")]
    new_only: bool,
    #[arg(
        long,
        value_name = "PATH",
        help = "Write the current findings as a baseline"
    )]
    write_baseline: Option<PathBuf>,
}

#[derive(Clone, Debug, Serialize, serde::Deserialize)]
struct Finding {
    id: String,
    title: String,
    category: String,
    severity: String,
    status: String,
    file: String,
    line: usize,
    message: String,
    #[serde(rename = "fileClass")]
    file_class: String,
    source: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
struct ProjectConfig {
    #[serde(default)]
    profiles: Vec<String>,
    #[serde(default)]
    ignore: Vec<String>,
    #[serde(default)]
    severity: HashMap<String, String>,
    #[serde(default)]
    exceptions: Vec<ExceptionRule>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
struct CustomCheck {
    id: String,
    title: String,
    #[serde(default = "default_custom_category")]
    category: String,
    matcher: String,
    #[serde(default, rename = "matcherType", alias = "matcher_type")]
    matcher_type: String,
    #[serde(default = "default_custom_severity")]
    severity: String,
    #[serde(default)]
    status: Option<String>,
    message: String,
    #[serde(default)]
    extensions: Vec<String>,
    #[serde(default, alias = "appliesTo", alias = "scope")]
    applies_to: Vec<String>,
    #[serde(default)]
    source: String,
    #[serde(default, alias = "includeTests")]
    include_tests: bool,
}

fn default_custom_category() -> String {
    "project".into()
}
fn default_custom_severity() -> String {
    "warning".into()
}

#[derive(Clone, Debug, Deserialize)]
struct ExceptionRule {
    #[serde(rename = "patternId", alias = "id")]
    pattern_id: String,
    #[serde(rename = "path", alias = "file")]
    path: String,
    reason: String,
}

#[derive(Debug, Serialize)]
struct Summary {
    files: usize,
    findings: usize,
    pass: usize,
    warn: usize,
    review: usize,
    fail: usize,
}

#[derive(Debug, Serialize)]
struct ToolResult {
    command: String,
    status: String,
    output: String,
}

#[derive(Debug, Serialize)]
struct Report {
    #[serde(rename = "schemaVersion")]
    schema_version: u8,
    #[serde(rename = "checkerVersion")]
    checker_version: String,
    project: String,
    mode: String,
    comparison: Comparison,
    config: Option<String>,
    #[serde(rename = "activeProfiles")]
    active_profiles: Vec<String>,
    detected: Detected,
    #[serde(rename = "filesScanned")]
    files_scanned: Vec<String>,
    #[serde(rename = "projectResources")]
    project_resources: Vec<String>,
    findings: Vec<Finding>,
    #[serde(rename = "customFindings")]
    custom_findings: Vec<Finding>,
    #[serde(rename = "nativeTools")]
    native_tools: Vec<ToolResult>,
    summary: Summary,
    exit: Exit,
}

#[derive(Debug, Serialize)]
struct Detected {
    rust: bool,
    go: bool,
    dart: bool,
    java: bool,
    spring_boot: bool,
    typescript: bool,
    react: bool,
    astro: bool,
    svelte: bool,
    nestjs: bool,
    next: bool,
    vite: bool,
    #[serde(rename = "workspacePackages")]
    workspace_packages: Vec<String>,
    profiles: Vec<String>,
}

#[derive(Debug, Serialize)]
struct Exit {
    blocked: bool,
    reasons: Vec<String>,
}

#[derive(Clone, Debug, Serialize, serde::Deserialize)]
struct CacheEntry {
    key: u64,
    findings: Vec<Finding>,
}

fn main() {
    let started = Instant::now();
    let mut args = Args::parse();
    if args.json {
        args.format = Format::Json;
    }
    if args.agent {
        args.format = Format::Agent;
    }
    if let Some(check_id) = &args.explain {
        print_explanation(check_id, &args.format);
        return;
    }
    let project = fs::canonicalize(&args.project)
        .unwrap_or_else(|error| setup_failure(&format!("cannot open project: {error}")));
    if !project.is_dir() {
        setup_failure("project must be a directory");
    }
    let mode = if args.all { "all" } else { "changed" };
    let discovery_started = Instant::now();
    let config = load_config(&project);
    let custom_checks = match load_custom_checks(&project) {
        Ok(checks) => checks,
        Err(error) => {
            eprintln!("Nice Code: {error}");
            std::process::exit(2);
        }
    };
    let builtin_checks = load_builtin_checks();
    let (files, comparison) = discover(&project, mode, &config, args.ci, args.base.as_deref())
        .unwrap_or_else(|error| setup_failure(&error));
    let discovery_ms = discovery_started.elapsed().as_secs_f64() * 1000.0;
    let analysis_started = Instant::now();
    let caching = args.cache && !args.no_cache;
    let mut cache = if caching {
        load_cache(&project)
    } else {
        HashMap::new()
    };
    let config_hash = config_hash(&project);
    let mut findings = Vec::new();
    let mut uncached = Vec::new();
    for (path, content) in &files {
        let key = file_cache_key(path, content, config_hash);
        if let Some(entry) = cache.get(path).filter(|entry| entry.key == key) {
            findings.extend(entry.findings.clone());
        } else {
            uncached.push((path, content, key));
        }
    }
    let computed = uncached
        .par_iter()
        .map_init(SyntaxParser::new, |parser, (path, content, key)| {
            (
                (*path).clone(),
                *key,
                analyze_with_parser(path, content, parser),
            )
        })
        .collect::<Vec<_>>();
    for (path, key, file_findings) in computed {
        findings.extend(file_findings.clone());
        if caching {
            cache.insert(
                path,
                CacheEntry {
                    key,
                    findings: file_findings,
                },
            );
        }
    }
    if caching {
        save_cache(&project, &cache);
    }
    let detected = detect(&project);
    let active_profiles = if config.profiles.is_empty() {
        detected.profiles.clone()
    } else {
        config.profiles.clone()
    };
    let mut checks = builtin_checks;
    checks.extend(custom_checks);
    findings.extend(custom_findings(&files, &checks, &active_profiles));
    let mut findings = apply_config(findings, &config);
    findings.sort_by(|a, b| {
        a.file
            .cmp(&b.file)
            .then(a.line.cmp(&b.line))
            .then(a.id.cmp(&b.id))
    });
    if let Some(path) = &args.write_baseline {
        save_baseline(path, &findings);
    }
    let analysis_ms = analysis_started.elapsed().as_secs_f64() * 1000.0;
    let native_started = Instant::now();
    let tools = if args.ci {
        native_tools(&project)
    } else {
        Vec::new()
    };
    let native_ms = native_started.elapsed().as_secs_f64() * 1000.0;
    let blocked = mode == "changed"
        && (findings
            .iter()
            .any(|f| f.status == "FAIL" && f.severity == "critical")
            || tools.iter().any(|t| t.status == "FAIL"));
    let mut reasons = Vec::new();
    if findings
        .iter()
        .any(|f| f.status == "FAIL" && f.severity == "critical")
        && mode == "changed"
    {
        reasons.push("new critical custom finding".to_string());
    }
    if tools.iter().any(|t| t.status == "FAIL") && mode == "changed" {
        reasons.push("native tool failure".to_string());
    }
    let mut displayed_findings = findings;
    if args.new_only
        && let Some(path) = &args.baseline
    {
        let baseline = load_baseline(path);
        displayed_findings.retain(|finding| !baseline.contains(&finding_key(finding)));
    }
    if let Some(statuses) = &args.status {
        displayed_findings.retain(|finding| {
            statuses
                .iter()
                .any(|status| status.eq_ignore_ascii_case(&finding.status))
        });
    } else if matches!(args.format, Format::Agent) && !args.include_review {
        displayed_findings.retain(|finding| finding.status != "REVIEW");
    }
    if let Some(limit) = args.max_findings {
        displayed_findings.truncate(limit);
    }
    let summary = summary(files.len(), &displayed_findings);
    let report = Report {
        schema_version: 1,
        checker_version: env!("CARGO_PKG_VERSION").to_string(),
        project: project.display().to_string(),
        mode: mode.to_string(),
        comparison,
        config: if project.join(".nice-code.json").exists() {
            Some(".nice-code.json".to_string())
        } else {
            None
        },
        active_profiles,
        detected,
        files_scanned: files.iter().map(|(p, _)| p.clone()).collect(),
        project_resources: project_resources(&project),
        custom_findings: displayed_findings.clone(),
        findings: displayed_findings,
        native_tools: tools,
        summary,
        exit: Exit { blocked, reasons },
    };
    let styled = args.color || (!args.no_color && std::io::stdout().is_terminal());
    print_report(
        &report,
        &args.format,
        args.include_review,
        args.verbose,
        styled,
    );
    if args.timings {
        eprintln!(
            "timings discovery_ms={:.2} analysis_ms={:.2} native_tools_ms={:.2} total_ms={:.2}",
            discovery_ms,
            analysis_ms,
            native_ms,
            started.elapsed().as_secs_f64() * 1000.0
        );
    }
    if report.exit.blocked {
        std::process::exit(1);
    }
}

fn setup_failure(message: &str) -> ! {
    eprintln!("Nice Code: {message}");
    std::process::exit(2);
}

fn load_config(project: &Path) -> ProjectConfig {
    project
        .join(".nice-code.json")
        .to_str()
        .and_then(|path| fs::read_to_string(path).ok())
        .and_then(|contents| serde_json::from_str(&contents).ok())
        .unwrap_or_default()
}

fn load_custom_checks(project: &Path) -> Result<Vec<CustomCheck>, String> {
    let mut checks = Vec::new();
    let json_path = project.join(".nice-code/checks.json");
    if json_path.exists() {
        let contents = fs::read_to_string(&json_path)
            .map_err(|error| format!("cannot read {}: {error}", json_path.display()))?;
        let value: serde_json::Value = serde_json::from_str(&contents)
            .map_err(|error| format!("invalid .nice-code/checks.json: {error}"))?;
        let entries = value.get("checks").unwrap_or(&value);
        checks.extend(
            serde_json::from_value::<Vec<CustomCheck>>(entries.clone())
                .map_err(|error| format!("invalid custom check definition: {error}"))?,
        );
    }
    let rules = project.join(".nice-code/rules");
    let legacy_skills = project.join(".nice-code/skills");
    let rule_directory = if rules.exists() { rules } else { legacy_skills };
    if rule_directory.exists() {
        for entry in WalkDir::new(&rule_directory)
            .into_iter()
            .filter_map(Result::ok)
        {
            if entry.file_type().is_file()
                && entry.path().extension().is_some_and(|ext| ext == "md")
            {
                let contents = fs::read_to_string(entry.path())
                    .map_err(|error| format!("cannot read {}: {error}", entry.path().display()))?;
                checks.extend(
                    parse_skill_checks(&contents)
                        .map_err(|error| format!("{}: {error}", entry.path().display()))?,
                );
            }
        }
    }
    let mut unique = Vec::new();
    for check in checks {
        validate_custom_check(&check)?;
        if let Some(previous) = unique
            .iter()
            .find(|item: &&CustomCheck| item.id == check.id)
        {
            if !same_custom_rule(previous, &check) {
                return Err(format!("duplicate custom check id: {}", check.id));
            }
        } else {
            unique.push(check);
        }
    }
    Ok(unique)
}

fn same_custom_rule(left: &CustomCheck, right: &CustomCheck) -> bool {
    left.id == right.id
        && left.title == right.title
        && left.matcher == right.matcher
        && left.message == right.message
}

fn load_builtin_checks() -> Vec<CustomCheck> {
    let mut paths = Vec::new();
    if let Some(root) = std::env::var_os("NICE_CODE_KNOWLEDGE_ROOT") {
        paths.push(PathBuf::from(root).join("rules.json"));
    }
    if let Ok(root) = std::env::current_dir() {
        paths.push(root.join("knowledge/rules.json"));
    }
    if let Some(root) = Path::new(env!("CARGO_MANIFEST_DIR")).parent() {
        paths.push(root.join("knowledge/rules.json"));
    }
    paths
        .into_iter()
        .filter_map(|path| fs::read_to_string(path).ok())
        .find_map(|contents| {
            serde_json::from_str::<serde_json::Value>(&contents)
                .ok()
                .and_then(|value| serde_json::from_value(value.get("rules")?.clone()).ok())
        })
        .unwrap_or_default()
}

fn project_resources(project: &Path) -> Vec<String> {
    let root = project.join(".nice-code/resources");
    let mut resources = WalkDir::new(root)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_file())
        .filter_map(|entry| {
            entry
                .path()
                .strip_prefix(project)
                .ok()
                .map(|path| path.to_string_lossy().replace('\\', "/"))
        })
        .collect::<Vec<_>>();
    resources.sort();
    resources
}

fn validate_custom_check(check: &CustomCheck) -> Result<(), String> {
    if !check.id.starts_with("CUSTOM-") || check.id.len() <= 7 {
        return Err(format!(
            "custom check id must start with CUSTOM-: {}",
            check.id
        ));
    }
    if check.title.trim().is_empty() || check.message.trim().is_empty() || check.matcher.is_empty()
    {
        return Err(format!(
            "custom check {} requires title, matcher, and message",
            check.id
        ));
    }
    if !check.matcher_type.is_empty()
        && !matches!(
            check.matcher_type.to_ascii_lowercase().as_str(),
            "literal" | "regex"
        )
    {
        return Err(format!(
            "custom check {} has unsupported matcherType",
            check.id
        ));
    }
    if check.matcher_type.eq_ignore_ascii_case("regex") && Regex::new(&check.matcher).is_err() {
        return Err(format!("custom check {} has an invalid regex", check.id));
    }
    Ok(())
}

fn parse_skill_checks(contents: &str) -> Result<Vec<CustomCheck>, String> {
    let mut lines = contents.lines();
    if lines.next().map(str::trim) != Some("---") {
        return Ok(Vec::new());
    }
    let mut checks = Vec::new();
    let mut current: Option<CustomCheck> = None;
    let mut in_checks = false;
    for raw in lines {
        let line = raw.trim();
        if line == "---" {
            break;
        }
        if line == "checks:" {
            in_checks = true;
            continue;
        }
        if !in_checks {
            continue;
        }
        if let Some(value) = line.strip_prefix("- id:") {
            if let Some(check) = current.take() {
                checks.push(check);
            }
            current = Some(empty_custom_check(unquote(value.trim())));
            continue;
        }
        let Some(check) = current.as_mut() else {
            continue;
        };
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        let value = unquote(value.trim());
        match key.trim() {
            "title" => check.title = value,
            "category" => check.category = value,
            "matcher" => check.matcher = value,
            "matcherType" | "matcher_type" => check.matcher_type = value,
            "severity" => check.severity = value,
            "status" => check.status = Some(value),
            "message" => check.message = value,
            "source" => check.source = value,
            "extensions" => check.extensions = parse_list(&value),
            "appliesTo" | "applies_to" | "scope" => check.applies_to = parse_list(&value),
            "includeTests" | "include_tests" => check.include_tests = value == "true",
            _ => {}
        }
    }
    if let Some(check) = current {
        checks.push(check);
    }
    Ok(checks)
}

fn empty_custom_check(id: String) -> CustomCheck {
    CustomCheck {
        id,
        title: String::new(),
        category: default_custom_category(),
        matcher: String::new(),
        matcher_type: String::new(),
        severity: default_custom_severity(),
        status: None,
        message: String::new(),
        extensions: Vec::new(),
        applies_to: Vec::new(),
        source: String::new(),
        include_tests: false,
    }
}

fn unquote(value: &str) -> String {
    value.trim_matches(['"', '\'']).to_string()
}

fn parse_list(value: &str) -> Vec<String> {
    value
        .trim_matches(['[', ']'])
        .split(',')
        .map(|item| unquote(item.trim()))
        .filter(|item| !item.is_empty())
        .collect()
}

fn custom_findings(
    files: &[(String, String)],
    checks: &[CustomCheck],
    profiles: &[String],
) -> Vec<Finding> {
    if checks.is_empty() {
        return Vec::new();
    }
    files
        .par_iter()
        .map_init(SyntaxParser::new, |parser, (path, content)| {
            let syntax = parser.inspect(path, content);
            let production = syntax.production_source(content);
            checks
                .iter()
                .filter_map(|check| {
                    let extension = Path::new(path)
                        .extension()
                        .and_then(|ext| ext.to_str())
                        .unwrap_or("");
                    if !check.extensions.is_empty()
                        && !check.extensions.iter().any(|item| {
                            item.trim_start_matches('.').eq_ignore_ascii_case(extension)
                        })
                    {
                        return None;
                    }
                    if !check.applies_to.is_empty()
                        && !check.applies_to.iter().any(|profile| {
                            profiles
                                .iter()
                                .any(|active| active.eq_ignore_ascii_case(profile))
                        })
                    {
                        return None;
                    }
                    if !check.include_tests
                        && (is_test_path(path) || is_non_production_review_context(path))
                    {
                        return None;
                    }
                    let regex = check
                        .matcher_type
                        .eq_ignore_ascii_case("regex")
                        .then(|| Regex::new(&check.matcher).ok())
                        .flatten();
                    let source = if check.include_tests {
                        content.as_str()
                    } else {
                        production.as_str()
                    };
                    let mut offset = 0;
                    source
                        .split_inclusive('\n')
                        .enumerate()
                        .find_map(|(index, raw)| {
                            let line = raw.trim_end_matches(['\n', '\r']);
                            let start = offset;
                            offset += raw.len();
                            let matched = regex.as_ref().map_or_else(
                                || {
                                    line.find(&check.matcher)
                                        .map(|start| start..start + check.matcher.len())
                                },
                                |pattern| pattern.find(line).map(|matched| matched.range()),
                            );
                            matched.map(|matched| {
                                let mut result = finding(
                                    &check.id,
                                    &check.title,
                                    &check.category,
                                    &check.severity,
                                    normalized_custom_status(check),
                                    path,
                                    index + 1,
                                    &check.message,
                                    &check.source,
                                );
                                if syntax.test_ranges.iter().any(|range| {
                                    range.start <= start + matched.start
                                        && start + matched.end <= range.end
                                }) {
                                    result.file_class = "test".into();
                                }
                                result
                            })
                        })
                })
                .collect::<Vec<_>>()
        })
        .flatten()
        .collect()
}

fn normalized_custom_status(check: &CustomCheck) -> &str {
    let status = check.status.as_deref().unwrap_or("REVIEW");
    if status.eq_ignore_ascii_case("FAIL") {
        "FAIL"
    } else if status.eq_ignore_ascii_case("WARN") || status.eq_ignore_ascii_case("WARNING") {
        "WARN"
    } else if status.eq_ignore_ascii_case("PASS") {
        "PASS"
    } else {
        "REVIEW"
    }
}

type Discovery = (Vec<(String, String)>, Comparison);

fn discover(
    project: &Path,
    mode: &str,
    config: &ProjectConfig,
    ci: bool,
    base: Option<&str>,
) -> Result<Discovery, String> {
    let (paths, comparison) = if mode == "changed" {
        match discovery::changed_paths(project, ci, base)? {
            Some((paths, comparison)) => (
                paths
                    .iter()
                    .filter_map(|path| relative_source(project, path))
                    .collect::<Vec<_>>(),
                comparison,
            ),
            None => (all_files(project), Comparison::filesystem()),
        }
    } else {
        (all_files(project), Comparison::filesystem())
    };
    let mut output = paths
        .par_iter()
        .filter(|path| {
            !config
                .ignore
                .iter()
                .any(|pattern| path_matches(pattern, path))
        })
        .map(|path| {
            let candidate = fs::canonicalize(project.join(path))
                .map_err(|error| format!("cannot resolve {path}: {error}"))?;
            if !candidate.starts_with(project) {
                return Err(format!("source path escapes project: {path}"));
            }
            fs::read_to_string(candidate)
                .map(|content| (path.clone(), content))
                .map_err(|error| format!("cannot read {path}: {error}"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    output.sort_by(|a, b| a.0.cmp(&b.0));
    Ok((output, comparison))
}

fn apply_config(mut findings: Vec<Finding>, config: &ProjectConfig) -> Vec<Finding> {
    findings.retain(|finding| {
        !config.exceptions.iter().any(|exception| {
            !exception.reason.trim().is_empty()
                && exception.pattern_id == finding.id
                && path_matches(&exception.path, &finding.file)
        })
    });
    for finding in &mut findings {
        let Some(severity) = config.severity.get(&finding.id) else {
            continue;
        };
        match severity.to_ascii_lowercase().as_str() {
            "critical" | "error" => finding.severity = "critical".into(),
            "warning" | "warn" => finding.severity = "warning".into(),
            "review" => {
                finding.severity = "warning".into();
                finding.status = "REVIEW".into();
            }
            "pass" => finding.status = "PASS".into(),
            _ => {}
        }
    }
    findings
}

fn path_matches(pattern: &str, path: &str) -> bool {
    let pattern = pattern.trim_matches('/');
    let path = path.trim_matches('/');
    let pattern = pattern.split('/').collect::<Vec<_>>();
    let path = path.split('/').collect::<Vec<_>>();
    glob_matches(&pattern, &path)
}

fn glob_matches(pattern: &[&str], path: &[&str]) -> bool {
    if pattern.is_empty() {
        return path.is_empty();
    }
    if pattern[0] == "**" {
        return glob_matches(&pattern[1..], path)
            || (!path.is_empty() && glob_matches(pattern, &path[1..]));
    }
    !path.is_empty()
        && segment_matches(pattern[0], path[0])
        && glob_matches(&pattern[1..], &path[1..])
}

fn segment_matches(pattern: &str, value: &str) -> bool {
    segment_bytes_match(pattern.as_bytes(), value.as_bytes())
}

fn segment_bytes_match(pattern: &[u8], value: &[u8]) -> bool {
    if pattern.is_empty() {
        return value.is_empty();
    }
    if pattern[0] == b'*' {
        return segment_bytes_match(&pattern[1..], value)
            || (!value.is_empty() && segment_bytes_match(pattern, &value[1..]));
    }
    !value.is_empty() && pattern[0] == value[0] && segment_bytes_match(&pattern[1..], &value[1..])
}

fn cache_path(project: &Path) -> Option<PathBuf> {
    let root = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("LOCALAPPDATA").map(PathBuf::from))
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".cache")))?;
    Some(root.join("nice-code").join(format!(
        "{:016x}.json",
        hash_value(&project.display().to_string())
    )))
}

fn load_cache(project: &Path) -> HashMap<String, CacheEntry> {
    cache_path(project)
        .and_then(|path| fs::read_to_string(path).ok())
        .and_then(|contents| serde_json::from_str(&contents).ok())
        .unwrap_or_default()
}

fn save_cache(project: &Path, cache: &HashMap<String, CacheEntry>) {
    let Some(path) = cache_path(project) else {
        return;
    };
    let Some(parent) = path.parent() else {
        return;
    };
    if fs::create_dir_all(parent).is_err() {
        return;
    }
    let temporary = path.with_extension("tmp");
    let Ok(contents) = serde_json::to_vec(cache) else {
        return;
    };
    if fs::write(&temporary, contents).is_ok() {
        let _ = fs::rename(temporary, path);
    }
}

fn config_hash(project: &Path) -> u64 {
    let mut inputs = Vec::new();
    for path in [
        project.join(".nice-code.json"),
        project.join(".nice-code/checks.json"),
    ] {
        if let Ok(bytes) = fs::read(path) {
            inputs.extend(bytes);
        }
    }
    let rules = project.join(".nice-code/rules");
    let legacy_skills = project.join(".nice-code/skills");
    for directory in [rules, legacy_skills] {
        if !directory.exists() {
            continue;
        }
        for entry in WalkDir::new(directory).into_iter().filter_map(Result::ok) {
            if entry.file_type().is_file()
                && entry.path().extension().is_some_and(|ext| ext == "md")
                && let Ok(bytes) = fs::read(entry.path())
            {
                inputs.extend(bytes);
            }
        }
    }
    hash_value(&inputs)
}

fn file_cache_key(path: &str, content: &str, config: u64) -> u64 {
    hash_value(&(path, content, config, env!("CARGO_PKG_VERSION"), "rules-2"))
}

fn finding_key(finding: &Finding) -> String {
    format!(
        "{}\0{}\0{}\0{}",
        finding.id, finding.file, finding.line, finding.message
    )
}

fn load_baseline(path: &Path) -> HashSet<String> {
    fs::read_to_string(path)
        .ok()
        .and_then(|contents| serde_json::from_str::<Vec<Finding>>(&contents).ok())
        .map(|findings| findings.iter().map(finding_key).collect())
        .unwrap_or_default()
}

fn save_baseline(path: &Path, findings: &[Finding]) {
    if let Ok(contents) = serde_json::to_vec_pretty(findings) {
        let _ = fs::write(path, contents);
    }
}

fn hash_value<T: Hash>(value: &T) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}

fn relative_source(project: &Path, path: &Path) -> Option<String> {
    let relative = path.strip_prefix(project).ok()?;
    if relative
        .components()
        .any(|c| IGNORED.iter().any(|name| c.as_os_str() == *name))
    {
        return None;
    }
    let extension = path.extension()?.to_str()?;
    if !EXTENSIONS.contains(&extension) {
        return None;
    }
    Some(relative.to_string_lossy().replace('\\', "/"))
}

fn all_files(project: &Path) -> Vec<String> {
    WalkDir::new(project)
        .into_iter()
        .filter_entry(|entry| {
            entry.file_type().is_file()
                || !entry
                    .file_name()
                    .to_str()
                    .is_some_and(|name| IGNORED.contains(&name))
        })
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_file())
        .filter_map(|entry| relative_source(project, entry.path()))
        .collect()
}

struct FileContext<'a> {
    path: &'a str,
    content: &'a str,
    lowercase: String,
    is_test: bool,
    has_parse_errors: bool,
    syntax_tree: Option<&'a tree_sitter::Tree>,
}

fn analyze_with_parser(path: &str, content: &str, parser: &mut SyntaxParser) -> Vec<Finding> {
    let syntax = parser.inspect(path, content);
    let production = syntax.production_source(content);
    let context = FileContext {
        path,
        content: &production,
        lowercase: production.to_ascii_lowercase(),
        is_test: is_test_path(path),
        has_parse_errors: syntax.has_errors,
        syntax_tree: syntax.tree.as_ref(),
    };
    analyze_context(&context)
}

fn analyze_context(context: &FileContext<'_>) -> Vec<Finding> {
    let path = context.path;
    let content = context.content;
    let mut findings = Vec::new();
    if context.has_parse_errors && has_confident_syntax_error(path, content) {
        findings.push(finding(
            "AP-SYNTAX-001",
            "Syntax errors detected",
            "correctness",
            "warning",
            "REVIEW",
            path,
            1,
            "The source could not be parsed cleanly; review syntax before trusting other findings.",
            "https://tree-sitter.github.io/tree-sitter/",
        ));
    }
    // Clap binaries intentionally write user-facing output to stdout and stderr.
    let is_clap_cli = (path == "main.rs" || path.ends_with("/main.rs"))
        && content.contains("clap::")
        && content.contains("#[derive(Parser");
    let mut line_offset = 0;
    for (index, (line, lower)) in content
        .split_inclusive('\n')
        .zip(context.lowercase.split_inclusive('\n'))
        .enumerate()
    {
        let current_offset = line_offset;
        line_offset += line.len();
        if SENSITIVE_LOGGING
            .iter()
            .any(|needle| lower.contains(needle))
            && SENSITIVE_WORDS.iter().any(|needle| lower.contains(needle))
            && contains_secret_value_expression(line, lower)
            && !context.is_test
        {
            findings.push(finding(
                "AP-LOG-001",
                "Secret-bearing log expression",
                "logging",
                "critical",
                "FAIL",
                path,
                index + 1,
                "Log expression may expose a credential or sensitive value.",
                "https://microsoft.github.io/rust-guidelines/guidelines/universal/",
            ));
        }
        if UNSTRUCTURED_LOGGING
            .iter()
            .any(|needle| lower.contains(needle))
            && !SENSITIVE_WORDS.iter().any(|needle| lower.contains(needle))
            && !is_non_production_review_context(path)
            && !(is_clap_cli && (lower.contains("println!(") || lower.contains("eprintln!(")))
            && (!path.ends_with(".rs")
                || context
                    .syntax_tree
                    .is_none_or(|tree| rust_output_macro_on_line(tree, lower, current_offset)))
        {
            findings.push(finding("AP-LOG-002", "Unstructured production output", "logging", "warning", "REVIEW", path, index + 1, "Review whether this output is structured, contextual, and appropriate for production.", "https://microsoft.github.io/rust-guidelines/guidelines/universal/"));
        }
        if is_hardcoded_secret_assignment(line, lower) && !context.is_test {
            findings.push(finding("AP-SEC-001", "Possible hardcoded secret", "security", "critical", "FAIL", path, index + 1, "Possible hardcoded credential; use an approved secret boundary or an unmistakable fixture value.", "https://docs.aws.amazon.com/wellarchitected/latest/framework/security.html"));
        }
    }
    if is_js(path)
        && !is_non_production_review_context(path)
        && let Some(tree) = context.syntax_tree
        && let Some(line) = nearby_sequential_await_line(tree.root_node(), content)
    {
        findings.push(finding("AP-ASYNC-001", "Likely sequential independent awaits", "async", "warning", "REVIEW", path, line, "Multiple awaits may be independent; verify dependency order and consider bounded parallelism.", "https://vercel.com/blog/introducing-react-best-practices"));
    }
    findings
}

#[allow(clippy::too_many_arguments)]
fn finding(
    id: &str,
    title: &str,
    category: &str,
    severity: &str,
    status: &str,
    file: &str,
    line: usize,
    message: &str,
    source: &str,
) -> Finding {
    Finding {
        id: id.into(),
        title: title.into(),
        category: category.into(),
        severity: severity.into(),
        status: status.into(),
        file: file.into(),
        line,
        message: message.into(),
        file_class: if is_test_path(file) {
            "test".into()
        } else {
            "production".into()
        },
        source: source.into(),
    }
}
fn rust_output_macro_on_line(tree: &tree_sitter::Tree, line: &str, offset: usize) -> bool {
    ["println!(", "eprintln!("].iter().any(|pattern| {
        line.match_indices(pattern).any(|(index, _)| {
            let position = offset + index;
            let mut node = tree
                .root_node()
                .descendant_for_byte_range(position, position + 1);
            while let Some(current) = node {
                if current.kind() == "macro_invocation" {
                    return true;
                }
                node = current.parent();
            }
            false
        })
    })
}

fn is_js(path: &str) -> bool {
    [".js", ".jsx", ".ts", ".tsx", ".mjs", ".cjs"]
        .iter()
        .any(|e| path.ends_with(e))
}
fn is_tooling(path: &str) -> bool {
    path.split('/')
        .any(|part| ["script", "scripts", "tools", "bin", "cli"].contains(&part))
}

fn is_non_production_review_context(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    is_test_path(path)
        || is_tooling(path)
        || lower.split('/').any(|part| {
            matches!(part, "bench" | "benchmarks" | "example" | "examples")
                || part.ends_with("-cli")
                || part.ends_with("-examples")
        })
}

fn has_confident_syntax_error(path: &str, content: &str) -> bool {
    let Some(kind) = nice_code_engine::language_for_path(path) else {
        return false;
    };
    if content.trim().is_empty() {
        return false;
    }

    matches!(
        kind,
        nice_code_engine::LanguageKind::JavaScript
            | nice_code_engine::LanguageKind::TypeScript
            | nice_code_engine::LanguageKind::Tsx
    ) && {
        let trimmed = content.trim_end();
        trimmed.ends_with('{') || trimmed.ends_with("=;") || trimmed.ends_with("= ;")
    }
}

fn contains_secret_value_expression(line: &str, lowercase: &str) -> bool {
    line.contains("${")
        || line.contains(',')
        || line.contains('+')
        || SENSITIVE_WORDS
            .iter()
            .filter(|word| lowercase.contains(**word))
            .count()
            > 1
}
fn is_placeholder(line: &str) -> bool {
    [
        "example",
        "placeholder",
        "dummy",
        "fake",
        "fixture",
        "changeme",
        "...",
        "your-",
        "your_",
    ]
    .iter()
    .any(|x| line.contains(x))
}

fn is_hardcoded_secret_assignment(line: &str, lower: &str) -> bool {
    let Some((left, right)) = line.split_once('=').or_else(|| line.split_once(':')) else {
        return false;
    };
    let left = left.trim().trim_start_matches(['{', '[', ',']);
    let normalized_left = left.to_ascii_lowercase().replace(['_', '-'], "");
    let credential_key = ["password", "secret", "token", "apikey", "accesstoken"]
        .iter()
        .any(|needle| {
            normalized_left
                .split(|character: char| !character.is_ascii_alphanumeric())
                .any(|part| part == *needle)
        });
    if !credential_key {
        return false;
    }
    let value = right.trim();
    is_non_empty_literal(value) && !is_placeholder(lower)
}

// Only compare adjacent simple declarations in the same statement list. This avoids
// crossing branches, callbacks, loops, early exits, and intervening side effects.
fn nearby_sequential_await_line(node: tree_sitter::Node<'_>, source: &str) -> Option<usize> {
    // Do not infer execution boundaries inside parser recovery nodes or incomplete blocks.
    if node.is_error() || node.is_missing() {
        return None;
    }
    if node.kind() == "statement_block" {
        let open = node.child(0)?;
        let close = node.child(node.child_count().checked_sub(1)?)?;
        if open.kind() != "{" || close.kind() != "}" || open.is_missing() || close.is_missing() {
            return None;
        }
    }
    if matches!(node.kind(), "program" | "statement_block") {
        let mut cursor = node.walk();
        let statements = node
            .named_children(&mut cursor)
            .filter(|child| child.kind() != "comment")
            .collect::<Vec<_>>();
        for pair in statements.windows(2) {
            if let (Some((name, first)), Some((_, second))) = (
                simple_await_declaration(pair[0], source),
                simple_await_declaration(pair[1], source),
            ) && pair[1]
                .start_position()
                .row
                .saturating_sub(pair[0].start_position().row)
                <= 8
                && !contains_identifier(second, source, name)
                && !contains_identifier(first, source, "Promise")
                && !contains_identifier(second, source, "Promise")
            {
                return Some(pair[1].start_position().row + 1);
            }
        }
    }
    let mut cursor = node.walk();
    node.named_children(&mut cursor)
        .find_map(|child| nearby_sequential_await_line(child, source))
}

fn simple_await_declaration<'tree, 'source>(
    statement: tree_sitter::Node<'tree>,
    source: &'source str,
) -> Option<(&'source str, tree_sitter::Node<'tree>)> {
    if statement.has_error()
        || !matches!(
            statement.kind(),
            "lexical_declaration" | "variable_declaration"
        )
    {
        return None;
    }
    let mut cursor = statement.walk();
    let declarations = statement.named_children(&mut cursor).collect::<Vec<_>>();
    if declarations.len() != 1 || declarations[0].kind() != "variable_declarator" {
        return None;
    }
    let name = declarations[0].child_by_field_name("name")?;
    let value = declarations[0].child_by_field_name("value")?;
    if name.kind() != "identifier" || value.kind() != "await_expression" {
        return None;
    }
    let call = value.named_child(0)?;
    if call.kind() != "call_expression" || has_nested_execution(call) {
        return None;
    }
    Some((&source[name.byte_range()], call))
}

// Nested callbacks or awaits may run at a different time or have their own ordering.
fn has_nested_execution(node: tree_sitter::Node<'_>) -> bool {
    if matches!(
        node.kind(),
        "await_expression" | "arrow_function" | "function_expression" | "generator_function"
    ) {
        return true;
    }
    let mut cursor = node.walk();
    node.named_children(&mut cursor).any(has_nested_execution)
}

fn contains_identifier(node: tree_sitter::Node<'_>, source: &str, name: &str) -> bool {
    if matches!(node.kind(), "identifier" | "shorthand_property_identifier")
        && &source[node.byte_range()] == name
    {
        return true;
    }
    let mut cursor = node.walk();
    node.named_children(&mut cursor)
        .any(|child| contains_identifier(child, source, name))
}

fn is_non_empty_literal(value: &str) -> bool {
    let value = value.trim_end_matches([';', ',']).trim();
    let Some(delimiter) = value.chars().next() else {
        return false;
    };
    if !matches!(delimiter, '\'' | '"' | '`') || !value.ends_with(delimiter) {
        return false;
    }
    let delimiter_width = delimiter.len_utf8();
    if value.len() < delimiter_width * 2 {
        return false;
    }
    let content = &value[delimiter_width..value.len() - delimiter_width];
    !content.trim().is_empty() && !content.contains("${")
}
fn summary(files: usize, findings: &[Finding]) -> Summary {
    Summary {
        files,
        findings: findings.len(),
        pass: findings.iter().filter(|f| f.status == "PASS").count(),
        warn: findings.iter().filter(|f| f.status == "WARN").count(),
        review: findings.iter().filter(|f| f.status == "REVIEW").count(),
        fail: findings.iter().filter(|f| f.status == "FAIL").count(),
    }
}

fn detect(project: &Path) -> Detected {
    let has = |name: &str| project.join(name).is_file();
    let package = fs::read(project.join("package.json"))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
        .unwrap_or_default();
    let dependency = |name: &str| {
        [
            "dependencies",
            "devDependencies",
            "peerDependencies",
            "optionalDependencies",
        ]
        .iter()
        .any(|section| {
            package
                .get(section)
                .and_then(|value| value.get(name))
                .is_some()
        })
    };
    let config = |name: &str| {
        ["ts", "js", "mts", "mjs", "cts", "cjs"]
            .iter()
            .any(|extension| has(&format!("{name}.config.{extension}")))
    };
    let rust = has("Cargo.toml");
    let go = has("go.mod");
    let dart = has("pubspec.yaml");
    let java = has("pom.xml")
        || has("build.gradle")
        || has("build.gradle.kts")
        || has_java_source(project);
    let spring_boot = has_spring_boot(project);
    let typescript = has("tsconfig.json") || dependency("typescript");
    let react = dependency("react") || dependency("react-dom");
    let astro = dependency("astro") || config("astro");
    let svelte = dependency("svelte") || dependency("@sveltejs/kit") || config("svelte");
    let nestjs = dependency("@nestjs/core");
    let next = dependency("next") || config("next");
    let vite = dependency("vite") || config("vite");
    let mut profiles = vec!["default".into()];
    for (name, present) in [
        ("rust", rust),
        ("go", go),
        ("dart", dart),
        ("java", java),
        ("spring-boot", spring_boot),
        ("typescript", typescript),
        ("react", react),
        ("astro", astro),
        ("svelte", svelte),
        ("nestjs", nestjs),
        ("next", next),
        ("vite", vite),
    ] {
        if present {
            profiles.push(name.into());
        }
    }
    if typescript || react || astro || svelte || next || vite {
        profiles.push("web".into());
    }
    Detected {
        rust,
        go,
        dart,
        java,
        spring_boot,
        typescript,
        react,
        astro,
        svelte,
        nestjs,
        next,
        vite,
        workspace_packages: Vec::new(),
        profiles,
    }
}
fn native_tools(project: &Path) -> Vec<ToolResult> {
    native_tool_commands(project)
        .par_iter()
        .map(|(label, command, args)| run_tool(project, label, command, args))
        .collect()
}

fn native_tool_commands(project: &Path) -> Vec<(&'static str, &'static str, Vec<&'static str>)> {
    let mut commands = Vec::new();
    if project.join("Cargo.toml").exists() {
        commands.push((
            "cargo fmt --all --check",
            "cargo",
            vec!["fmt", "--all", "--check"],
        ));
    }
    if project.join("go.mod").exists() {
        commands.push(("go vet ./...", "go", vec!["vet", "./..."]));
    }
    if project.join("pubspec.yaml").exists() {
        commands.push(("dart analyze", "dart", vec!["analyze"]));
    }
    if project.join("mvnw").exists() {
        commands.push(("./mvnw test", "./mvnw", vec!["test"]));
    } else if project.join("pom.xml").exists() {
        commands.push(("mvn test", "mvn", vec!["test"]));
    }
    if project.join("gradlew").exists() {
        commands.push(("./gradlew test", "./gradlew", vec!["test"]));
    } else if project.join("build.gradle").exists() || project.join("build.gradle.kts").exists() {
        commands.push(("gradle test", "gradle", vec!["test"]));
    }
    commands
}

fn has_java_source(project: &Path) -> bool {
    WalkDir::new(project)
        .into_iter()
        .filter_entry(|entry| {
            entry.file_type().is_file()
                || !entry
                    .file_name()
                    .to_str()
                    .is_some_and(|name| IGNORED.contains(&name))
        })
        .filter_map(Result::ok)
        .any(|entry| {
            entry
                .path()
                .extension()
                .is_some_and(|extension| extension == "java")
        })
}

fn has_spring_boot(project: &Path) -> bool {
    project
        .join("pom.xml")
        .to_str()
        .and_then(|path| fs::read_to_string(path).ok())
        .is_some_and(|text| {
            text.contains("spring-boot") || text.contains("org.springframework.boot")
        })
        || ["build.gradle", "build.gradle.kts"].iter().any(|name| {
            project
                .join(name)
                .to_str()
                .and_then(|path| fs::read_to_string(path).ok())
                .is_some_and(|text| {
                    text.contains("spring-boot") || text.contains("org.springframework.boot")
                })
        })
        || WalkDir::new(project)
            .into_iter()
            .filter_entry(|entry| {
                entry.file_type().is_file()
                    || !entry
                        .file_name()
                        .to_str()
                        .is_some_and(|name| IGNORED.contains(&name))
            })
            .filter_map(Result::ok)
            .filter(|entry| {
                entry
                    .path()
                    .extension()
                    .is_some_and(|extension| extension == "java")
            })
            .filter_map(|entry| fs::read_to_string(entry.path()).ok())
            .any(|text| {
                text.contains("@SpringBootApplication") || text.contains("org.springframework.boot")
            })
}
fn run_tool(project: &Path, label: &str, command: &str, args: &[&str]) -> ToolResult {
    match Command::new(command)
        .args(args)
        .current_dir(project)
        .output()
    {
        Ok(output) => ToolResult {
            command: label.into(),
            status: if output.status.success() {
                "PASS"
            } else {
                "FAIL"
            }
            .into(),
            output: String::from_utf8_lossy(&output.stdout).to_string()
                + &String::from_utf8_lossy(&output.stderr),
        },
        Err(error) => ToolResult {
            command: label.into(),
            status: "SKIPPED".into(),
            output: error.to_string(),
        },
    }
}

fn print_report(
    report: &Report,
    format: &Format,
    include_review: bool,
    verbose: bool,
    styled: bool,
) {
    match format {
        Format::Json => println!("{}", serde_json::to_string_pretty(report).unwrap()),
        Format::Sarif => println!(
            "{}",
            serde_json::json!({"version":"2.1.0","runs":[{"tool":{"driver":{"name":"Nice Code","informationUri":"https://github.com/sayanmohsin/nice-code"}},"results": report.findings.iter().filter(|f| include_review || f.status != "REVIEW").map(|f| serde_json::json!({"ruleId":f.id,"level":if f.status == "FAIL" {"error"} else {"warning"},"message":{"text":f.message},"locations":[{"physicalLocation":{"artifactLocation":{"uri":f.file},"region":{"startLine":f.line}}}]})).collect::<Vec<_>>() }]})
        ),
        Format::Agent => {
            println!(
                "NICE_CODE status={} mode={} files={} findings={} blocked={}",
                if report.exit.blocked {
                    "BLOCKED"
                } else if report.findings.is_empty() {
                    "PASS"
                } else {
                    "ADVISORY"
                },
                report.mode,
                report.summary.files,
                report.summary.findings,
                report.exit.blocked
            );
            for f in &report.findings {
                if include_review || f.status != "REVIEW" {
                    println!(
                        "{} {} {}:{} severity={} category={} :: {}",
                        f.status, f.id, f.file, f.line, f.severity, f.category, f.message
                    );
                }
            }
        }
        Format::Text => {
            let mark = if styled { "◆ nice-code" } else { "nice-code" };
            let success = !report.exit.blocked && report.findings.is_empty();
            let status = if report.exit.blocked {
                if styled { "✕ blocked" } else { "BLOCKED" }
            } else if success {
                if styled { "✓ clean" } else { "CLEAN" }
            } else if styled {
                "! review"
            } else {
                "REVIEW"
            };
            let status = style_status(status, report.exit.blocked, success, styled);
            println!("{mark} v{}", report.checker_version);
            println!(
                "  {} · {} files · {} findings",
                status, report.summary.files, report.summary.findings
            );
            println!("  {}", report.project);
            for f in report
                .findings
                .iter()
                .filter(|f| verbose || include_review || f.status != "REVIEW")
            {
                let marker = match f.status.as_str() {
                    "FAIL" => "✕",
                    "WARN" => "!",
                    _ => "·",
                };
                let marker = if styled { marker } else { f.status.as_str() };
                println!("{} {} {}:{} {}", marker, f.id, f.file, f.line, f.message);
            }
        }
    }
}

fn style_status(status: &str, blocked: bool, success: bool, styled: bool) -> String {
    if !styled {
        return status.to_string();
    }
    let color = if blocked {
        "31"
    } else if success {
        "32"
    } else {
        "33"
    };
    format!("\u{1b}[{}m{}\u{1b}[0m", color, status)
}

fn print_explanation(check_id: &str, format: &Format) {
    let Some((title, category, severity, guidance, source)) = check_metadata(check_id) else {
        eprintln!("Nice Code: unknown check ID '{check_id}'");
        std::process::exit(2);
    };
    if matches!(format, Format::Json) {
        println!(
            "{}",
            serde_json::json!({"id": check_id, "title": title, "category": category, "severity": severity, "guidance": guidance, "source": source})
        );
    } else {
        println!("{check_id} — {title}");
        println!("Category: {category} | Severity: {severity}");
        println!("{guidance}");
        println!("Source: {source}");
    }
}

fn check_metadata(
    id: &str,
) -> Option<(
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
)> {
    match id {
        "AP-LOG-001" => Some((
            "Secret-bearing log expression",
            "logging",
            "critical",
            "Do not log credentials or sensitive values; redact or remove the value at the logging boundary.",
            "https://microsoft.github.io/rust-guidelines/guidelines/universal/",
        )),
        "AP-LOG-002" => Some((
            "Unstructured production output",
            "logging",
            "warning",
            "Use structured, contextual logging appropriate for production.",
            "https://microsoft.github.io/rust-guidelines/guidelines/universal/",
        )),
        "AP-LOG-003" => Some((
            "Unstructured Java console output",
            "logging",
            "warning",
            "Use the application's configured logger with structured context instead of direct console output.",
            "https://docs.spring.io/spring-boot/4.2/reference/features/logging.html",
        )),
        "AP-LOG-004" => Some((
            "Direct stack-trace output",
            "logging",
            "warning",
            "Log exceptions through the configured logger with context and an appropriate level; preserve the cause.",
            "https://docs.spring.io/spring-boot/4.2/reference/features/logging.html",
        )),
        "AP-SEC-001" => Some((
            "Possible hardcoded secret",
            "security",
            "critical",
            "Move credentials to an approved secret boundary and keep fixtures unmistakably non-production.",
            "https://docs.aws.amazon.com/wellarchitected/latest/framework/security.html",
        )),
        "AP-ASYNC-001" => Some((
            "Likely sequential independent awaits",
            "async",
            "warning",
            "Verify dependency order and use bounded parallelism when operations are independent.",
            "https://vercel.com/blog/introducing-react-best-practices",
        )),
        "AP-SYNTAX-001" => Some((
            "Syntax errors detected",
            "correctness",
            "warning",
            "Fix syntax before relying on other findings from the file.",
            "https://tree-sitter.github.io/tree-sitter/",
        )),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn discovers_supported_extensions() {
        assert!(relative_source(Path::new("/tmp"), Path::new("/tmp/a.rs")).is_some());
        assert!(relative_source(Path::new("/tmp"), Path::new("/tmp/a.md")).is_none());
    }

    #[cfg(unix)]
    #[test]
    fn changed_scan_excludes_symlinks_outside_project() {
        use std::os::unix::fs::symlink;
        let root = std::env::temp_dir().join(format!("nice-code-symlink-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let project = root.join("project");
        fs::create_dir_all(&project).unwrap();
        assert!(
            Command::new("git")
                .args(["init", "-q"])
                .current_dir(&project)
                .status()
                .unwrap()
                .success()
        );
        fs::write(root.join("outside.rs"), "secret outside project").unwrap();
        fs::write(project.join("inside.rs"), "fn main() {} ").unwrap();
        symlink(root.join("outside.rs"), project.join("external.rs")).unwrap();
        let project = fs::canonicalize(project).unwrap();
        let (files, _) =
            discover(&project, "changed", &ProjectConfig::default(), false, None).unwrap();
        assert!(files.iter().any(|(path, _)| path == "inside.rs"));
        assert!(!files.iter().any(|(path, _)| path == "external.rs"));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn skips_dependency_directories_and_package_manifests() {
        let project = Path::new("/tmp/project");
        assert!(relative_source(project, &project.join("node_modules/pkg/index.ts")).is_none());
        assert!(relative_source(project, &project.join("package.json")).is_none());
        assert!(relative_source(project, &project.join("pnpm-lock.yaml")).is_none());
        assert!(relative_source(project, &project.join("packages/ui/src/index.ts")).is_some());
    }

    #[test]
    fn prefers_project_wrappers_for_java_builds() {
        let root = std::env::temp_dir().join(format!("nice-code-java-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join("pom.xml"), "<project/>").unwrap();
        fs::write(root.join("mvnw"), "#!/bin/sh\n").unwrap();
        fs::write(root.join("build.gradle"), "plugins { id 'java' }").unwrap();
        fs::write(root.join("gradlew"), "#!/bin/sh\n").unwrap();
        let commands = native_tool_commands(&root);
        assert_eq!(
            commands.iter().map(|entry| entry.0).collect::<Vec<_>>(),
            vec!["./mvnw test", "./gradlew test"]
        );
        let _ = fs::remove_dir_all(root);
    }
    #[test]
    fn detects_rust_secret_log() {
        let mut parser = SyntaxParser::new();
        let findings = analyze_with_parser(
            "src/lib.rs",
            "fn x() { tracing::info!(\"token {:?}\", token); }",
            &mut parser,
        );
        assert!(findings.iter().any(|f| f.id == "AP-LOG-001"));
    }

    #[test]
    fn detects_java_console_logging_but_allows_structured_logger() {
        let findings = custom_findings(
            &[("src/main/java/App.java".into(), "class App { void run(Exception error) { System.out.println(\"started\"); error.printStackTrace(); logger.info(\"started\"); } }".into())],
            &load_builtin_checks(),
            &["java".into()],
        );
        assert!(findings.iter().any(|f| f.id == "AP-LOG-003"));
        assert!(findings.iter().any(|f| f.id == "AP-LOG-004"));
        assert_eq!(findings.iter().filter(|f| f.id == "AP-LOG-003").count(), 1);
    }

    #[test]
    fn does_not_report_java_console_output_in_tests() {
        let findings = custom_findings(
            &[(
                "src/test/java/AppTest.java".into(),
                "class AppTest { void test() { System.out.println(\"fixture\"); } }".into(),
            )],
            &load_builtin_checks(),
            &["java".into()],
        );
        assert!(!findings.iter().any(|f| f.id == "AP-LOG-003"));
    }

    #[test]
    fn security_rule_requires_a_literal_credential_assignment() {
        let mut parser = SyntaxParser::new();
        let findings = analyze_with_parser(
            "src/auth.ts",
            "const token = process.env.AUTH_TOKEN;\nconst password = \"real-value-123\";\nconst field = \"password\";\nconst generatedToken = randomBytes(16);\nconst dynamicToken = lastCreatedKey ?? \"\";\nconst apiKey = \"${key}\";",
            &mut parser,
        );
        let security = findings
            .iter()
            .filter(|finding| finding.id == "AP-SEC-001")
            .collect::<Vec<_>>();
        assert_eq!(security.len(), 1);
        assert_eq!(security[0].line, 2);
    }
    #[test]
    fn detects_js_async_review() {
        let mut parser = SyntaxParser::new();
        let findings = analyze_with_parser(
            "src/a.ts",
            "const a = await one();\nconst b = await two();",
            &mut parser,
        );
        assert!(findings.iter().any(|f| f.id == "AP-ASYNC-001"));
    }

    #[test]
    fn async_execution_boundary_regressions() {
        let cases = [
            (
                "thingd branches",
                "async function run() {\n if (full) {\n return jsonResult(await getHandoff(db, id));\n }\n return jsonResult(await readHandoffBrief(db, id, item_id));\n}",
                false,
            ),
            (
                "thingd methods",
                "class Store {\n async listJobs() {\n const jobs = await this.callTool('list');\n return jobs;\n }\n async listDeadJobs() {\n const jobs = await this.callTool('dead');\n return jobs;\n }\n}",
                false,
            ),
            (
                "nearby functions",
                "async function a() { const x = await one(); }\nasync function b() { const y = await two(); }",
                false,
            ),
            (
                "callbacks",
                "items.map(async () => { const x = await one(); });\nitems.map(async () => { const y = await two(); });",
                false,
            ),
            (
                "if else",
                "async function f() {\n if (condition) { const x = await one(); } else { const y = await two(); }\n}",
                false,
            ),
            (
                "dependent",
                "async function f() {\n const x = await one();\n const y = await two(x);\n}",
                false,
            ),
            (
                "member dependency",
                "async function f() {\n const x = await one();\n const y = await x.next();\n}",
                false,
            ),
            (
                "object shorthand dependency",
                "async function f() {\n const x = await one();\n const y = await two({ x });\n}",
                false,
            ),
            (
                "intervening statement",
                "async function f() {\n const x = await one();\n update(x);\n const y = await two();\n}",
                false,
            ),
            (
                "nested callback",
                "async function f() {\n const x = await one(() => work());\n const y = await two();\n}",
                false,
            ),
            (
                "destructuring",
                "async function f() {\n const { x } = await one();\n const y = await two();\n}",
                false,
            ),
            (
                "promise batch",
                "async function f() {\n const x = await Promise.all([one(), two()]);\n const y = await three();\n}",
                false,
            ),
            (
                "comment between",
                "async function f() {\n const x = await one();\n // independent\n const y = await two();\n}",
                true,
            ),
            (
                "independent",
                "async function f() {\n const x = await one();\n const y = await two();\n}",
                true,
            ),
            (
                "unrelated promise all",
                "async function other() { await Promise.all([one(), two()]); }\nasync function f() {\n const x = await one();\n const y = await two();\n}",
                true,
            ),
        ];
        for (label, source, expected) in cases {
            let findings = analyze_with_parser("src/a.ts", source, &mut SyntaxParser::new());
            assert_eq!(
                findings.iter().any(|f| f.id == "AP-ASYNC-001"),
                expected,
                "{label}"
            );
        }
    }

    #[test]
    fn async_rule_supports_js_ts_and_tsx_and_skips_parse_errors() {
        let source = "async function f() {\n const x = await one();\n const y = await two();\n}";
        for path in [
            "src/a.js",
            "src/a.jsx",
            "src/a.mjs",
            "src/a.cjs",
            "src/a.ts",
            "src/a.tsx",
        ] {
            let findings = analyze_with_parser(path, source, &mut SyntaxParser::new());
            assert!(findings.iter().any(|f| f.id == "AP-ASYNC-001"), "{path}");
        }
        let findings = analyze_with_parser(
            "src/a.ts",
            "async function f() {\n const x = await one();\n const y = await two();\n @@@",
            &mut SyntaxParser::new(),
        );
        assert!(!findings.iter().any(|f| f.id == "AP-ASYNC-001"));
    }

    #[test]
    fn async_rule_handles_local_parse_errors_conservatively() {
        let cases = [
            (
                "other method import type",
                "class Store {\n async list() { const jobs = await this.callTool('list'); return jobs; }\n async dead() { const jobs = await this.callTool('dead'); return jobs; }\n async put(objects: import(\"../types.js\").MemoryObject[]) {}\n async run() {\n const x = await one();\n const y = await two();\n }\n}",
                true,
            ),
            (
                "other method no sequential work",
                "class Store {\n async list() { const jobs = await this.callTool('list'); return jobs; }\n async dead() { const jobs = await this.callTool('dead'); return jobs; }\n async put(objects: import(\"../types.js\").MemoryObject[]) {}\n}",
                false,
            ),
            (
                "other method dependent",
                "class Store {\n async put(objects: import(\"../types.js\").MemoryObject[]) {}\n async run() {\n const x = await one();\n const y = await two(x);\n }\n}",
                false,
            ),
            (
                "error in declaration",
                "async function run() {\n const x = await one(@@@);\n const y = await two();\n}",
                false,
            ),
            (
                "error between statements",
                "async function run() {\n const x = await one();\n @@@;\n const y = await two();\n}",
                false,
            ),
            (
                "missing block terminator",
                "async function run() {\n const x = await one();\n const y = await two();",
                false,
            ),
        ];
        for (label, source, expected) in cases {
            let mut parser = SyntaxParser::new();
            assert!(
                parser.inspect("src/a.ts", source).has_errors,
                "fixture must exercise parse errors: {label}"
            );
            let findings = analyze_with_parser("src/a.ts", source, &mut parser);
            assert_eq!(
                findings.iter().any(|f| f.id == "AP-ASYNC-001"),
                expected,
                "{label}"
            );
        }
    }

    #[test]
    fn ignores_dependent_async_steps() {
        let mut parser = SyntaxParser::new();
        let findings = analyze_with_parser(
            "src/client.ts",
            "const response = await fetch(url);\nconst payload = await response.json();",
            &mut parser,
        );
        assert!(!findings.iter().any(|f| f.id == "AP-ASYNC-001"));
    }

    #[test]
    fn does_not_report_parser_limitations_as_syntax_errors() {
        let mut parser = SyntaxParser::new();
        let findings = analyze_with_parser(
            "src/current.rs",
            "fn main() {\n    let value: Option<u64> = None;\n    println!(\"{value:?}\");\n}",
            &mut parser,
        );
        assert!(!findings.iter().any(|f| f.id == "AP-SYNTAX-001"));
    }

    #[test]
    fn rejects_unbalanced_source_delimiters() {
        let mut parser = SyntaxParser::new();
        let findings = analyze_with_parser("src/bad.ts", "function broken() {", &mut parser);
        assert!(findings.iter().any(|f| f.id == "AP-SYNTAX-001"));
    }

    #[test]
    fn ignores_rust_logging_patterns_in_string_literals() {
        let findings = analyze_with_parser(
            "src/lib.rs",
            r#"const PATTERNS: &[&str] = &["println!(", "eprintln!("];
fn run() { println!("hello"); }"#,
            &mut SyntaxParser::new(),
        );
        assert_eq!(findings.iter().filter(|f| f.id == "AP-LOG-002").count(), 1);
    }

    #[test]
    fn allows_cli_output_without_hiding_secret_logs() {
        let source = "use clap::Parser;\n#[derive(Parser)]\nstruct Args {}\nfn main() {\n println!(\"hello\");\n eprintln!(\"token {}\", token);\n}";
        let findings = analyze_with_parser("src/main.rs", source, &mut SyntaxParser::new());
        assert!(!findings.iter().any(|f| f.id == "AP-LOG-002"));
        assert!(findings.iter().any(|f| f.id == "AP-LOG-001"));
        let findings = analyze_with_parser(
            "src/server.rs",
            "fn run() { println!(\"hello\"); }",
            &mut SyntaxParser::new(),
        );
        assert!(findings.iter().any(|f| f.id == "AP-LOG-002"));
    }

    #[test]
    fn treats_examples_and_benchmarks_as_non_production_review_contexts() {
        assert!(is_non_production_review_context("examples/basic/index.ts"));
        assert!(is_non_production_review_context("bench/node-bench.mjs"));
        assert!(!is_non_production_review_context("src/server.ts"));
    }

    #[test]
    fn applies_project_ignores_and_precise_exceptions() {
        assert!(path_matches("backend/benches/**", "backend/benches/run.rs"));
        assert!(path_matches("**/generated/**", "src/generated/model.ts"));
        assert!(!path_matches("src/generated/**", "src/runtime/model.ts"));

        let findings = vec![finding(
            "AP-LOG-002",
            "Unstructured production output",
            "logging",
            "warning",
            "REVIEW",
            "src/bootstrap.rs",
            4,
            "Review this output.",
            "https://example.com",
        )];
        let config = ProjectConfig {
            profiles: vec!["default".into()],
            ignore: vec!["vendor/**".into()],
            severity: HashMap::new(),
            exceptions: vec![ExceptionRule {
                pattern_id: "AP-LOG-002".into(),
                path: "src/bootstrap.rs".into(),
                reason: "Runs before structured logging is initialized.".into(),
            }],
        };
        assert!(apply_config(findings, &config).is_empty());
    }

    #[test]
    fn applies_severity_overrides_without_disabling_other_checks() {
        let findings = vec![finding(
            "AP-LOG-001",
            "Secret-bearing log expression",
            "logging",
            "critical",
            "FAIL",
            "src/server.rs",
            9,
            "Review this output.",
            "https://example.com",
        )];
        let mut severity = HashMap::new();
        severity.insert("AP-LOG-001".into(), "review".into());
        let config = ProjectConfig {
            severity,
            ..ProjectConfig::default()
        };
        let finding = &apply_config(findings, &config)[0];
        assert_eq!(finding.severity, "warning");
        assert_eq!(finding.status, "REVIEW");
    }

    #[test]
    fn does_not_join_unrelated_async_functions() {
        let mut parser = SyntaxParser::new();
        let findings = analyze_with_parser(
            "src/a.ts",
            "async function one() {\n  const a = await oneThing();\n}\n\n\n\n\n\n\nasync function two() {\n  const b = await twoThing();\n}",
            &mut parser,
        );
        assert!(!findings.iter().any(|f| f.id == "AP-ASYNC-001"));
    }

    #[test]
    fn ignores_async_heuristic_for_tooling() {
        let mut parser = SyntaxParser::new();
        let findings = analyze_with_parser(
            "scripts/launcher.mjs",
            "const checks = await fetchChecks();\nconst binary = await fetchBinary(checks);",
            &mut parser,
        );
        assert!(!findings.iter().any(|f| f.id == "AP-ASYNC-001"));
    }

    #[test]
    fn repeated_analysis_is_deterministic() {
        let mut first_parser = SyntaxParser::new();
        let mut second_parser = SyntaxParser::new();
        let source = "const a = await one();\nconst b = await two();";
        let first = analyze_with_parser("src/a.ts", source, &mut first_parser);
        let second = analyze_with_parser("src/a.ts", source, &mut second_parser);
        assert_eq!(
            serde_json::to_string(&first).unwrap(),
            serde_json::to_string(&second).unwrap()
        );
    }

    #[test]
    fn human_status_is_plain_or_styled_as_requested() {
        assert_eq!(style_status("✓ clean", false, true, false), "✓ clean");
        assert!(style_status("✓ clean", false, true, true).contains("\u{1b}[32m"));
    }

    #[test]
    fn explanations_have_stable_metadata() {
        let metadata = check_metadata("AP-LOG-001").unwrap();
        assert_eq!(metadata.0, "Secret-bearing log expression");
        assert_eq!(metadata.2, "critical");
        assert!(check_metadata("unknown-check").is_none());
    }

    #[test]
    fn parses_markdown_skill_checks_without_building_json() {
        let checks = parse_skill_checks(
            "---\nid: team-java\nappliesTo: [java, spring-boot]\nchecks:\n  - id: CUSTOM-ACME-001\n    title: Avoid legacy dates\n    matcher: java.util.Date\n    severity: warning\n    message: Use java.time.\n---\nUse constructor injection.\n",
        )
        .unwrap();
        assert_eq!(checks.len(), 1);
        assert_eq!(checks[0].id, "CUSTOM-ACME-001");
        validate_custom_check(&checks[0]).unwrap();
    }

    #[test]
    fn custom_checks_match_literals_and_respect_scope_and_tests() {
        let check = CustomCheck {
            id: "CUSTOM-ACME-001".into(),
            title: "Avoid legacy dates".into(),
            category: "java".into(),
            matcher: "java.util.Date".into(),
            matcher_type: "literal".into(),
            severity: "warning".into(),
            status: Some("warning".into()),
            message: "Use java.time.".into(),
            extensions: vec!["java".into()],
            applies_to: vec!["java".into()],
            source: "https://example.com".into(),
            include_tests: false,
        };
        let detected = Detected {
            rust: false,
            go: false,
            dart: false,
            java: true,
            spring_boot: false,
            typescript: false,
            react: false,
            astro: false,
            svelte: false,
            nestjs: false,
            next: false,
            vite: false,
            workspace_packages: vec![],
            profiles: vec!["java".into()],
        };
        let files = vec![
            ("src/Main.java".into(), "import java.util.Date;".into()),
            (
                "src/test/MainTest.java".into(),
                "import java.util.Date;".into(),
            ),
            ("src/Main.ts".into(), "java.util.Date".into()),
        ];
        let findings = custom_findings(&files, &[check], &detected.profiles);
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].status, "WARN");
    }

    #[test]
    fn rejects_invalid_custom_ids_and_regexes() {
        let mut check = empty_custom_check("TEAM-001".into());
        check.title = "Rule".into();
        check.matcher = "[".into();
        check.matcher_type = "regex".into();
        check.message = "Fix it".into();
        let error = validate_custom_check(&check).unwrap_err();
        assert!(error.contains("CUSTOM-"));
        check.id = "CUSTOM-TEAM-001".into();
        let error = validate_custom_check(&check).unwrap_err();
        assert!(error.contains("invalid regex"));
    }
}
