use std::path::Path as FsPath;
use std::sync::Arc;

use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::routing::{delete, get, patch, post};
use axum::{Json, Router};
use crenel_dlp::redact;
use crenel_sec::{
    builtin_agent_presets, builtin_profiles, parsers, router, suggest_profile, to_markdown_report,
    to_mermaid_graph, to_sarif,
};
use crenel_storage::NewFindingInput;
use serde::Deserialize;

use crate::DaemonState;

pub fn routes() -> Router<Arc<DaemonState>> {
    Router::new()
        // Profiles & Security Agent Presets
        .route("/api/s2/profiles", get(handle_list_profiles))
        .route("/api/s2/profiles/suggest", post(handle_suggest_profile))
        .route("/api/s2/profiles/{id}/apply", post(handle_apply_profile))
        .route("/api/s2/agents/presets", get(handle_agent_presets))
        // Findings & Triage
        .route(
            "/api/s2/findings",
            get(handle_list_findings).post(handle_upsert_finding),
        )
        .route(
            "/api/s2/findings/{id}",
            patch(handle_patch_finding).delete(handle_delete_finding),
        )
        .route("/api/s2/proxy/save-finding", post(handle_proxy_save_finding))
        // S3: Scanner Output Ingest + 3-Tier Dynamic Tool Router
        .route("/api/s2/findings/ingest", post(handle_ingest_findings))
        .route("/api/s2/router/categories", get(handle_router_categories))
        .route("/api/s2/router/search", post(handle_router_search))
        // S8: Evidence Vault & Built-in Security Skills
        .route(
            "/api/s2/evidence",
            get(handle_list_evidence).post(handle_store_evidence),
        )
        .route("/api/s2/evidence/{id}/verify", get(handle_verify_evidence))
        .route("/api/s2/evidence/{id}", delete(handle_delete_evidence))
        .route("/api/s2/skills", get(handle_list_sec_skills))
        // Asset & Attack-Path Graph
        .route("/api/s2/graph", get(handle_graph))
        .route("/api/s2/assets", post(handle_upsert_asset))
        .route("/api/s2/edges", post(handle_create_edge))
        .route("/api/s2/edges/{id}", delete(handle_delete_edge))
        // Compliance & SARIF Reports
        .route("/api/s2/reports/sarif", get(handle_report_sarif))
        .route("/api/s2/reports/markdown", get(handle_report_markdown))
        .route("/api/s2/reports/mermaid", get(handle_report_mermaid))
}

fn db_err<E: std::fmt::Display>(e: E) -> (StatusCode, String) {
    (StatusCode::INTERNAL_SERVER_ERROR, e.to_string())
}

async fn handle_list_profiles() -> Json<serde_json::Value> {
    Json(serde_json::json!({ "profiles": builtin_profiles() }))
}

#[derive(Debug, Deserialize)]
struct SuggestReq {
    #[serde(default)]
    workspace_path: String,
    #[serde(default)]
    target_hint: String,
}

async fn handle_suggest_profile(Json(req): Json<SuggestReq>) -> Json<serde_json::Value> {
    let suggestions = suggest_profile(FsPath::new(&req.workspace_path), &req.target_hint);
    Json(serde_json::json!({ "suggestions": suggestions }))
}

async fn handle_apply_profile(
    State(state): State<Arc<DaemonState>>,
    Path(id): Path<String>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let Some(profile) = builtin_profiles().into_iter().find(|p| p.id == id) else {
        return Err((StatusCode::NOT_FOUND, format!("unknown profile: {id}")));
    };

    let next_scope = {
        let mut sc = state.scope.lock().expect("scope lock");
        sc.max_rps = profile.max_rps;
        sc.allowed_risk_tiers = profile.allowed_risk_tiers.clone();
        sc.engagement_name = format!("{} Profile", profile.name);
        let copy = sc.clone();
        let _ = copy.save(&state.paths.config_dir.join("scope.json"));
        copy
    };

    let _ = state.audit.append(
        "user",
        "security_profile_applied",
        &serde_json::json!({
            "profile_id": profile.id,
            "max_rps": profile.max_rps,
            "frameworks": profile.frameworks
        }),
    );

    // Best-effort sync to running Go fabric
    let fabric_url = format!("{}/api/scope", state.fabric_url.trim_end_matches('/'));
    let synced = state
        .http
        .put(fabric_url)
        .json(&next_scope)
        .send()
        .await
        .map(|r| r.status().is_success())
        .unwrap_or(false);

    Ok(Json(serde_json::json!({
        "profile": profile,
        "scope": next_scope,
        "fabric_synced": synced
    })))
}

async fn handle_agent_presets() -> Json<serde_json::Value> {
    Json(serde_json::json!({ "presets": builtin_agent_presets() }))
}

async fn handle_list_findings(
    State(state): State<Arc<DaemonState>>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let items = state.storage.list_findings().map_err(db_err)?;
    Ok(Json(serde_json::json!({ "findings": items })))
}

async fn handle_upsert_finding(
    State(state): State<Arc<DaemonState>>,
    Json(input): Json<NewFindingInput>,
) -> Result<(StatusCode, Json<serde_json::Value>), (StatusCode, String)> {
    let (rec, created) = state.storage.upsert_finding(input).map_err(db_err)?;
    if created {
        let _ = state.audit.append(
            "user",
            "finding_created",
            &serde_json::json!({ "id": rec.id, "severity": rec.severity, "title": rec.title }),
        );
    }
    let code = if created {
        StatusCode::CREATED
    } else {
        StatusCode::OK
    };
    Ok((
        code,
        Json(serde_json::json!({ "finding": rec, "created": created, "deduplicated": !created })),
    ))
}

#[derive(Debug, Deserialize)]
struct PatchFindingReq {
    status: String,
}

async fn handle_patch_finding(
    State(state): State<Arc<DaemonState>>,
    Path(id): Path<String>,
    Json(req): Json<PatchFindingReq>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    match state.storage.update_finding_status(&id, &req.status).map_err(db_err)? {
        Some(f) => {
            let _ = state.audit.append(
                "user",
                "finding_triaged",
                &serde_json::json!({ "id": f.id, "status": f.status }),
            );
            Ok(Json(serde_json::json!({ "finding": f })))
        }
        None => Err((StatusCode::NOT_FOUND, "finding not found".into())),
    }
}

async fn handle_delete_finding(
    State(state): State<Arc<DaemonState>>,
    Path(id): Path<String>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let ok = state.storage.delete_finding(&id).map_err(db_err)?;
    Ok(Json(serde_json::json!({ "deleted": ok })))
}

#[derive(Debug, Deserialize)]
struct ProxySaveFindingReq {
    title: String,
    #[serde(default = "default_med")]
    severity: String,
    host: String,
    path: String,
    raw_request: String,
    #[serde(default)]
    raw_response: String,
}

fn default_med() -> String {
    "medium".into()
}

fn mask_headers_simple(raw: &str) -> String {
    raw.lines()
        .map(|l| {
            let lower = l.to_ascii_lowercase();
            for p in ["authorization:", "cookie:", "set-cookie:", "x-api-key:"] {
                if lower.starts_with(p) {
                    let name = l.split(':').next().unwrap_or("Header");
                    return format!("{name}: [REDACTED:HEADER_SECRET]");
                }
            }
            l.to_string()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

async fn handle_proxy_save_finding(
    State(state): State<Arc<DaemonState>>,
    Json(req): Json<ProxySaveFindingReq>,
) -> Result<(StatusCode, Json<serde_json::Value>), (StatusCode, String)> {
    let evidence = format!(
        "Request:\n{}\n\nResponse:\n{}",
        redact(&mask_headers_simple(&req.raw_request)).redacted_text.chars().take(1500).collect::<String>(),
        redact(&mask_headers_simple(&req.raw_response)).redacted_text.chars().take(1500).collect::<String>()
    );
    let _ = state.storage.upsert_asset("domain", &req.host, "proxy");
    let (rec, created) = state
        .storage
        .upsert_finding(NewFindingInput {
            title: req.title,
            severity: req.severity,
            cvss: 5.3,
            cwe: "".into(),
            owasp: "OWASP".into(),
            asset: req.host,
            endpoint: req.path,
            tool_source: "proxy".into(),
            evidence,
            remediation: "Review captured endpoint authorization, headers, and input validation.".into(),
        })
        .map_err(db_err)?;
    Ok((
        if created { StatusCode::CREATED } else { StatusCode::OK },
        Json(serde_json::json!({ "finding": rec, "created": created })),
    ))
}

async fn handle_graph(
    State(state): State<Arc<DaemonState>>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let snap = state.storage.graph_snapshot().map_err(db_err)?;
    Ok(Json(serde_json::to_value(snap).unwrap_or_default()))
}

#[derive(Debug, Deserialize)]
struct AssetReq {
    kind: String,
    value: String,
    #[serde(default = "default_manual")]
    source: String,
}

fn default_manual() -> String {
    "manual".into()
}

async fn handle_upsert_asset(
    State(state): State<Arc<DaemonState>>,
    Json(req): Json<AssetReq>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let a = state
        .storage
        .upsert_asset(&req.kind, &req.value, &req.source)
        .map_err(db_err)?;
    Ok(Json(serde_json::json!({ "asset": a })))
}

#[derive(Debug, Deserialize)]
struct EdgeReq {
    src_id: String,
    src_label: String,
    dst_id: String,
    dst_label: String,
    relation: String,
}

async fn handle_create_edge(
    State(state): State<Arc<DaemonState>>,
    Json(req): Json<EdgeReq>,
) -> Result<(StatusCode, Json<serde_json::Value>), (StatusCode, String)> {
    let e = state
        .storage
        .create_edge(&req.src_id, &req.src_label, &req.dst_id, &req.dst_label, &req.relation)
        .map_err(db_err)?;
    Ok((StatusCode::CREATED, Json(serde_json::json!({ "edge": e }))))
}

async fn handle_delete_edge(
    State(state): State<Arc<DaemonState>>,
    Path(id): Path<String>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let ok = state.storage.delete_edge(&id).map_err(db_err)?;
    Ok(Json(serde_json::json!({ "deleted": ok })))
}

#[derive(Debug, Deserialize)]
struct ReportQuery {
    profile: Option<String>,
}

async fn handle_report_sarif(
    State(state): State<Arc<DaemonState>>,
) -> Result<impl IntoResponse, (StatusCode, String)> {
    let findings = state.storage.list_findings().map_err(db_err)?;
    let sarif = to_sarif(&findings);
    Ok((
        StatusCode::OK,
        [
            ("content-type", "application/json; charset=utf-8"),
            ("content-disposition", "attachment; filename=\"crenel-report.sarif.json\""),
        ],
        serde_json::to_string_pretty(&sarif).unwrap_or_else(|_| "{}".into()),
    ))
}

async fn handle_report_markdown(
    State(state): State<Arc<DaemonState>>,
    Query(q): Query<ReportQuery>,
) -> Result<impl IntoResponse, (StatusCode, String)> {
    let findings = state.storage.list_findings().map_err(db_err)?;
    let edges = state.storage.list_edges().map_err(db_err)?;
    let md = to_markdown_report(q.profile.as_deref(), &findings, &edges);
    Ok((
        StatusCode::OK,
        [("content-type", "text/markdown; charset=utf-8")],
        md,
    ))
}

async fn handle_report_mermaid(
    State(state): State<Arc<DaemonState>>,
) -> Result<impl IntoResponse, (StatusCode, String)> {
    let findings = state.storage.list_findings().map_err(db_err)?;
    let edges = state.storage.list_edges().map_err(db_err)?;
    let mmd = to_mermaid_graph(&edges, &findings);
    Ok((
        StatusCode::OK,
        [("content-type", "text/plain; charset=utf-8")],
        mmd,
    ))
}

#[derive(Debug, Deserialize)]
struct IngestReq {
    #[serde(default = "default_auto")]
    format: String,
    payload: String,
}

fn default_auto() -> String {
    "auto".into()
}

async fn handle_ingest_findings(
    State(state): State<Arc<DaemonState>>,
    Json(req): Json<IngestReq>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let (detected_format, items) =
        parsers::parse_auto(&req.format, &req.payload).map_err(|e| (StatusCode::BAD_REQUEST, e))?;
    let parsed = items.len();
    let mut created = 0usize;
    let mut deduplicated = 0usize;
    let mut saved = Vec::new();
    for item in items {
        let (rec, is_new) = state.storage.upsert_finding(item).map_err(db_err)?;
        if is_new {
            created += 1;
        } else {
            deduplicated += 1;
        }
        saved.push(rec);
    }
    let _ = state.audit.append(
        "user",
        "scanner_output_ingested",
        &serde_json::json!({
            "format": detected_format,
            "parsed": parsed,
            "created": created,
            "deduplicated": deduplicated
        }),
    );
    Ok(Json(serde_json::json!({
        "format": detected_format,
        "parsed": parsed,
        "created": created,
        "deduplicated": deduplicated,
        "findings": saved
    })))
}

pub fn resolve_catalog_dir() -> std::path::PathBuf {
    if let Ok(custom) = std::env::var("CRENEL_CATALOG_DIR") {
        return std::path::PathBuf::from(custom);
    }
    let cwd = std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("."));
    if cwd.join("catalog").is_dir() {
        return cwd.join("catalog");
    }
    std::path::PathBuf::from("/home/x7/Desktop/project/Crenel-latest/catalog")
}

async fn handle_router_categories() -> Json<serde_json::Value> {
    let cat = router::load_catalog(&resolve_catalog_dir());
    Json(serde_json::json!({
        "total_tools": cat.len(),
        "categories": router::category_index(&cat)
    }))
}

#[derive(Debug, Deserialize)]
struct RouterSearchReq {
    #[serde(default)]
    query: String,
    #[serde(default)]
    profile: Option<String>,
    #[serde(default)]
    max_risk: Option<String>,
    #[serde(default = "default_limit")]
    limit: usize,
}

fn default_limit() -> usize {
    12
}

async fn handle_router_search(Json(req): Json<RouterSearchReq>) -> Json<serde_json::Value> {
    let cat = router::load_catalog(&resolve_catalog_dir());
    let resp = router::route_tools(
        &cat,
        &req.query,
        req.profile.as_deref(),
        req.max_risk.as_deref(),
        req.limit,
    );
    Json(serde_json::to_value(resp).unwrap_or_default())
}

// --- S8: Evidence Vault & Built-in Security Skills ---

async fn handle_list_evidence(
    State(state): State<Arc<DaemonState>>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let items = state.storage.list_evidence().map_err(db_err)?;
    Ok(Json(serde_json::json!({ "evidence": items })))
}

#[derive(Debug, Deserialize)]
struct StoreEvidenceReq {
    label: String,
    #[serde(default = "default_note")]
    kind: String,
    #[serde(default)]
    finding_id: String,
    #[serde(default = "default_manual")]
    source: String,
    content: String,
}

fn default_note() -> String {
    "note".into()
}

async fn handle_store_evidence(
    State(state): State<Arc<DaemonState>>,
    Json(req): Json<StoreEvidenceReq>,
) -> Result<(StatusCode, Json<serde_json::Value>), (StatusCode, String)> {
    let safe_content = if req.source == "proxy" {
        redact(&mask_headers_simple(&req.content)).redacted_text
    } else {
        req.content
    };
    let rec = state
        .storage
        .store_evidence(&req.label, &req.kind, &req.finding_id, &req.source, &safe_content)
        .map_err(db_err)?;
    let _ = state.audit.append(
        "user",
        "evidence_stored",
        &serde_json::json!({ "id": rec.id, "sha256": rec.sha256, "label": rec.label }),
    );
    Ok((StatusCode::CREATED, Json(serde_json::json!({ "evidence": rec }))))
}

async fn handle_verify_evidence(
    State(state): State<Arc<DaemonState>>,
    Path(id): Path<String>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    match state.storage.verify_evidence(&id).map_err(db_err)? {
        Some(res) => Ok(Json(serde_json::to_value(res).unwrap_or_default())),
        None => Err((StatusCode::NOT_FOUND, "evidence not found".into())),
    }
}

async fn handle_delete_evidence(
    State(state): State<Arc<DaemonState>>,
    Path(id): Path<String>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let ok = state.storage.delete_evidence(&id).map_err(db_err)?;
    Ok(Json(serde_json::json!({ "deleted": ok })))
}

async fn handle_list_sec_skills() -> Json<serde_json::Value> {
    let skills_dir = resolve_catalog_dir().join("skills");
    let mut skills = Vec::new();
    if let Ok(rd) = std::fs::read_dir(&skills_dir) {
        let mut entries: Vec<_> = rd.flatten().collect();
        entries.sort_by_key(|e| e.file_name());
        for entry in entries {
            let md_path = entry.path().join("SKILL.md");
            if let Ok(raw) = std::fs::read_to_string(&md_path) {
                let mut name = entry.file_name().to_string_lossy().to_string();
                let mut description = String::new();
                if let Some(rest) = raw.strip_prefix("---\n") {
                    if let Some((fm, _)) = rest.split_once("\n---") {
                        for line in fm.lines() {
                            if let Some(v) = line.strip_prefix("name:") {
                                name = v.trim().to_string();
                            } else if let Some(v) = line.strip_prefix("description:") {
                                description = v.trim().to_string();
                            }
                        }
                    }
                }
                skills.push(serde_json::json!({
                    "name": name,
                    "description": description,
                    "path": md_path.display().to_string(),
                    "content": raw
                }));
            }
        }
    }
    Json(serde_json::json!({ "skills": skills }))
}
