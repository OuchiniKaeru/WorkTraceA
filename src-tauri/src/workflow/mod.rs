use crate::error::{AppError, AppResult};
use crate::util::{new_id, now_ms};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet};

pub const IR_VERSION: &str = "1.0";
pub const TRIGA_SCHEMA_VERSION: i32 = 1;

/// Verified TrigA v0.2.x node catalog (TrigA-Rust/src-tauri/src/workflow/node_registry.rs).
pub struct NodeSpec {
    pub ir_type: &'static str,
    pub triga_type: &'static str,
    pub required: &'static [&'static str],
    pub supported: bool,
}

pub static NODE_CATALOG: &[NodeSpec] = &[
    NodeSpec { ir_type: "trigger.manual", triga_type: "trigger.manual", required: &[], supported: true },
    NodeSpec { ir_type: "trigger.input", triga_type: "trigger.input", required: &[], supported: true },
    NodeSpec { ir_type: "flow.end", triga_type: "flow.end", required: &[], supported: true },
    NodeSpec { ir_type: "command.exec", triga_type: "command.exec", required: &["program"], supported: true },
    NodeSpec { ir_type: "python.script", triga_type: "python.script", required: &["script"], supported: true },
    NodeSpec { ir_type: "shell.exec", triga_type: "shell.exec", required: &["command"], supported: true },
    NodeSpec { ir_type: "file.list", triga_type: "file.list", required: &["path"], supported: true },
    NodeSpec { ir_type: "file.copy", triga_type: "file.copy", required: &["source", "destination"], supported: true },
    NodeSpec { ir_type: "file.move", triga_type: "file.move", required: &["source", "destination"], supported: true },
    NodeSpec { ir_type: "logic.condition", triga_type: "logic.condition", required: &[], supported: true },
    NodeSpec { ir_type: "logic.switch", triga_type: "logic.switch", required: &["value", "cases"], supported: true },
    NodeSpec { ir_type: "notification.log", triga_type: "notification.log", required: &[], supported: true },
    NodeSpec { ir_type: "http.request", triga_type: "http.request", required: &["url"], supported: true },
    NodeSpec { ir_type: "data.transform", triga_type: "data.transform", required: &[], supported: true },
    NodeSpec { ir_type: "flow.delay", triga_type: "flow.delay", required: &[], supported: true },
    NodeSpec { ir_type: "file.wait_ready", triga_type: "file.wait_ready", required: &["path"], supported: true },
    NodeSpec { ir_type: "notify.desktop", triga_type: "notify.desktop", required: &["message"], supported: true },
    NodeSpec { ir_type: "trigger.url_changed", triga_type: "trigger.url_changed", required: &["url"], supported: true },
    NodeSpec { ir_type: "flow.for_each", triga_type: "flow.for_each", required: &["items"], supported: true },
    NodeSpec { ir_type: "flow.parallel", triga_type: "flow.parallel", required: &[], supported: true },
    // IR-only nodes: explicitly unsupported by TrigA, never emitted as YAML nodes.
    NodeSpec { ir_type: "browser.navigate", triga_type: "", required: &[], supported: false },
    NodeSpec { ir_type: "office.excel", triga_type: "", required: &[], supported: false },
    NodeSpec { ir_type: "email.send", triga_type: "", required: &[], supported: false },
];

pub fn find_spec(ir_type: &str) -> Option<&'static NodeSpec> {
    NODE_CATALOG.iter().find(|s| s.ir_type == ir_type)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct IrTrigger {
    #[serde(rename = "type")]
    pub trigger_type: String,
    pub schedule: Option<String>,
    pub timezone: Option<String>,
}

impl Default for IrTrigger {
    fn default() -> Self {
        Self {
            trigger_type: "manual".to_string(),
            schedule: None,
            timezone: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IrNode {
    pub id: String,
    #[serde(rename = "type")]
    pub node_type: String,
    pub name: String,
    pub config: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IrEdge {
    pub from: String,
    pub to: String,
    #[serde(default = "default_port_next")]
    pub source_port: String,
    #[serde(default = "default_port_in")]
    pub target_port: String,
}

fn default_port_next() -> String { "next".to_string() }
fn default_port_in() -> String { "in".to_string() }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IrRequirement {
    pub requirement_type: String,
    pub key: Option<String>,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkflowIr {
    pub ir_version: String,
    pub workflow: IrWorkflow,
    pub requirements: Vec<IrRequirement>,
    #[serde(default)]
    pub source_process_model_id: Option<String>,
    #[serde(default)]
    pub generated_at: String,
    #[serde(default = "default_generator")]
    pub generator: String,
}

fn default_generator() -> String { "WorkTrace A 1.0".to_string() }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IrWorkflow {
    pub id: String,
    pub name: String,
    pub description: String,
    pub trigger: IrTrigger,
    pub nodes: Vec<IrNode>,
    pub edges: Vec<IrEdge>,
}

impl WorkflowIr {
    pub fn from_process_model(model_id: &str, model: &Value) -> Self {
        let name = model["name"].as_str().unwrap_or("名称未設定の業務").to_string();
        let description = model["description"].as_str().unwrap_or("").to_string();
        let mut nodes = vec![IrNode {
            id: "node_start".to_string(),
            node_type: "trigger.manual".to_string(),
            name: "開始".to_string(),
            config: serde_json::json!({}),
        }];
        let mut edges = Vec::new();
        let mut requirements = Vec::new();
        let mut previous = "node_start".to_string();
        let mut order = 1;

        if let Some(steps) = model["steps"].as_array() {
            for step in steps {
                let action = step["action"].as_str().unwrap_or("unknown");
                let application = step["application"].as_str().unwrap_or("unknown");
                let description = step["description"].as_str().unwrap_or(action);
                let (node_type, config) = map_action(action);
                let node = IrNode {
                    id: format!("node_{:03}", order),
                    node_type: node_type.clone(),
                    name: description.to_string(),
                    config: config.clone(),
                };
                if find_spec(&node_type).is_some() {
                    edges.push(IrEdge {
                        from: previous.clone(),
                        to: node.id.clone(),
                        source_port: "next".to_string(),
                        target_port: "in".to_string(),
                    });
                    nodes.push(node.clone());
                    previous = node.id.clone();
                    order += 1;
                } else {
                    requirements.push(IrRequirement {
                        requirement_type: "unsupported_node".to_string(),
                        key: Some(node_type),
                        description: format!("TrigAに未対応の操作: {description} ({application})"),
                    });
                }
                collect_requirements(&config, &mut requirements, description);
            }
        }

        let end = IrNode {
            id: "node_end".to_string(),
            node_type: "flow.end".to_string(),
            name: "完了".to_string(),
            config: serde_json::json!({}),
        };
        edges.push(IrEdge {
            from: previous,
            to: end.id.clone(),
            source_port: "next".to_string(),
            target_port: "in".to_string(),
        });
        nodes.push(end);

        if !requirements.iter().any(|r| r.requirement_type == "human_review") {
            requirements.push(IrRequirement {
                requirement_type: "human_review".to_string(),
                key: None,
                description: "自動化前に生成結果と保存先を確認する".to_string(),
            });
        }

        Self {
            ir_version: IR_VERSION.to_string(),
            workflow: IrWorkflow {
                id: new_id("draft"),
                name,
                description,
                trigger: IrTrigger::default(),
                nodes,
                edges,
            },
            requirements,
            source_process_model_id: Some(model_id.to_string()),
            generated_at: crate::util::to_iso_local(now_ms()),
            generator: default_generator(),
        }
    }
}

fn map_action(action: &str) -> (String, Value) {
    match action {
        "app.open" | "app.use" => (
            "notification.log".to_string(),
            serde_json::json!({"message": "アプリケーションを開く", "level": "info"}),
        ),
        "file.create" | "file.list" => (
            "file.list".to_string(),
            serde_json::json!({"path": "CONFIG_REQUIRED", "recursive": false}),
        ),
        "file.copy" => (
            "file.copy".to_string(),
            serde_json::json!({"source": "CONFIG_REQUIRED", "destination": "CONFIG_REQUIRED"}),
        ),
        "file.move" => (
            "file.move".to_string(),
            serde_json::json!({"source": "CONFIG_REQUIRED", "destination": "CONFIG_REQUIRED"}),
        ),
        "data.prepare" | "python.script" => (
            "python.script".to_string(),
            serde_json::json!({"script": "GENERATE_REQUIRED"}),
        ),
        "web.input" | "command.execute" | "system.register" => (
            "command.exec".to_string(),
            serde_json::json!({"program": "CONFIG_REQUIRED", "args": []}),
        ),
        "condition" => (
            "logic.condition".to_string(),
            serde_json::json!({"left": "CONFIG_REQUIRED", "operator": "eq", "right": ""}),
        ),
        "notify" | "log" => (
            "notification.log".to_string(),
            serde_json::json!({"message": "処理が完了しました"}),
        ),
        "browser.navigate" | "office.excel" | "email.send" => (action.to_string(), serde_json::json!({})),
        _ => (
            "notification.log".to_string(),
            serde_json::json!({"message": format!("未分類の操作: {action}")}),
        ),
    }
}

fn collect_requirements(config: &Value, requirements: &mut Vec<IrRequirement>, step: &str) {
    if let Some(obj) = config.as_object() {
        for (key, value) in obj {
            if value.as_str() == Some("CONFIG_REQUIRED") || value.as_str() == Some("GENERATE_REQUIRED") {
                requirements.push(IrRequirement {
                    requirement_type: "user_input".to_string(),
                    key: Some(key.clone()),
                    description: format!("{step} の設定項目 {key} を入力してください"),
                });
            }
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ValidationReport {
    pub valid: bool,
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
    pub unsupported_nodes: Vec<String>,
    pub missing_config: Vec<String>,
    #[serde(default)]
    pub legacy_automation: Option<Value>,
}

pub fn validate_ir(ir: &WorkflowIr) -> ValidationReport {
    let mut report = ValidationReport::default();
    if ir.ir_version != IR_VERSION {
        report.errors.push(format!("unsupported ir_version: {}", ir.ir_version));
    }
    if let Some(id) = &ir.source_process_model_id {
        if id.is_empty() {
            report.errors.push("source_process_model_id is empty".to_string());
        }
    } else {
        report.errors.push("source_process_model_id is missing".to_string());
    }
    if ir.workflow.id.trim().is_empty() || ir.workflow.name.trim().is_empty() {
        report.errors.push("workflow id and name are required".to_string());
    }

    let mut ids = HashSet::new();
    for node in &ir.workflow.nodes {
        if !ids.insert(&node.id) {
            report.errors.push(format!("duplicate node id: {}", node.id));
        }
        match find_spec(&node.node_type) {
            Some(spec) if spec.supported => {
                for key in spec.required {
                    let value = node.config.get(*key);
                    if value.is_none()
                        || value.and_then(Value::as_str) == Some("CONFIG_REQUIRED")
                        || value.and_then(Value::as_str) == Some("GENERATE_REQUIRED")
                    {
                        report.missing_config.push(format!("{}.{}", node.id, key));
                        report.warnings.push(format!("{}: {} は未設定です", node.name, key));
                    }
                }
                if let Some(obj) = node.config.as_object() {
                    for key in obj.keys() {
                        let lower = key.to_lowercase();
                        if ["password", "token", "secret", "api_key", "credential", "authorization"]
                            .iter()
                            .any(|k| lower.contains(k))
                        {
                            report.errors.push(format!("{}: credentials are not allowed in IR", node.id));
                        }
                    }
                }
            }
            _ => report.unsupported_nodes.push(node.node_type.clone()),
        }
    }

    for edge in &ir.workflow.edges {
        if !ids.contains(&edge.from) || !ids.contains(&edge.to) {
            report.errors.push(format!("edge references unknown node: {} -> {}", edge.from, edge.to));
        }
    }
    if detect_cycle(ir) {
        report.errors.push("workflow graph contains a cycle".to_string());
    }
    if !ir.workflow.nodes.iter().any(|n| n.node_type == "flow.end") {
        report.warnings.push("flow.end node is missing".to_string());
    }
    report.valid = report.errors.is_empty();
    report
}

fn detect_cycle(ir: &WorkflowIr) -> bool {
    let mut adjacency: HashMap<&str, Vec<&str>> = HashMap::new();
    for edge in &ir.workflow.edges {
        adjacency.entry(&edge.from).or_default().push(&edge.to);
    }
    let mut state: HashMap<&str, u8> = HashMap::new();
    fn dfs<'a>(
        node: &'a str,
        adjacency: &HashMap<&'a str, Vec<&'a str>>,
        state: &mut HashMap<&'a str, u8>,
    ) -> bool {
        state.insert(node, 1);
        if let Some(next) = adjacency.get(node) {
            for child in next {
                match state.get(child).copied().unwrap_or(0) {
                    1 => return true,
                    0 if dfs(child, adjacency, state) => return true,
                    _ => {}
                }
            }
        }
        state.insert(node, 2);
        false
    }
    ir.workflow.nodes
        .iter()
        .any(|node| dfs(&node.id, &adjacency, &mut state))
}

/// Creates the TrigA v0.2.x YAML document plus a legacy automation trigger descriptor.
/// The top-level `triggers:` block in TrigA YAML is inert, so schedule information is
/// returned separately as `legacy_automation` for linking via TrigA's API.
pub fn export_triga_yaml(ir: &WorkflowIr) -> AppResult<(String, ValidationReport)> {
    let report = validate_ir(ir);
    if !ir.workflow.nodes.iter().all(|n| find_spec(&n.node_type).map(|s| s.supported).unwrap_or(false)) {
        return Err(AppError::Validation("IR contains unsupported node types".into()));
    }

    let mut yaml_nodes = Vec::new();
    for (index, node) in ir.workflow.nodes.iter().enumerate() {
        let spec = find_spec(&node.node_type).ok_or_else(|| {
            AppError::Validation(format!("unknown node type: {}", node.node_type))
        })?;
        let config = sanitize_config(&node.config);
        yaml_nodes.push(serde_json::json!({
            "id": node.id,
            "type": spec.triga_type,
            "position": {"x": 80 + (index as i64 % 4) * 240, "y": 120 + (index as i64 / 4) * 160},
            "config": config,
        }));
    }
    let yaml_edges: Vec<Value> = ir
        .workflow
        .edges
        .iter()
        .enumerate()
        .map(|(index, edge)| {
            serde_json::json!({
                "id": format!("e{}", index + 1),
                "source": edge.from,
                "source_port": edge.source_port,
                "target": edge.to,
                "target_port": edge.target_port,
            })
        })
        .collect();

    let triggers: Vec<Value> = if ir.workflow.trigger.trigger_type == "schedule" {
        vec![serde_json::json!({
            "type": "schedule",
            "schedule": ir.workflow.trigger.schedule,
            "timezone": ir.workflow.trigger.timezone,
            "enabled": true,
        })]
    } else {
        Vec::new()
    };

    let document = serde_json::json!({
        "schema_version": TRIGA_SCHEMA_VERSION,
        "workflow": {
            "id": ir.workflow.id,
            "name": ir.workflow.name,
            "description": ir.workflow.description,
            "enabled": false,
        },
        "settings": {
            "default_timeout_seconds": 300,
            "default_max_attempts": 1,
            "retry_delay_seconds": 1,
            "retry_backoff": "fixed",
            "max_retry_delay_seconds": 10,
            "failure_policy": "stop",
        },
        "triggers": triggers,
        "inputs": {},
        "nodes": yaml_nodes,
        "edges": yaml_edges,
    });
    let yaml = serde_yaml::to_string(&document)?;

    let mut report = report;
    report.legacy_automation = Some(legacy_automation(ir));
    Ok((yaml, report))
}

fn sanitize_config(config: &Value) -> Value {
    match config {
        Value::Object(map) => {
            let mut out = serde_json::Map::new();
            for (key, value) in map {
                let lower = key.to_lowercase();
                if ["password", "token", "secret", "api_key", "credential"].iter().any(|k| lower.contains(k)) {
                    continue;
                }
                out.insert(key.clone(), value.clone());
            }
            Value::Object(out)
        }
        other => other.clone(),
    }
}

fn legacy_automation(ir: &WorkflowIr) -> Value {
    let trigger = &ir.workflow.trigger;
    if trigger.trigger_type == "schedule" {
        serde_json::json!({
            "trigger": {
                "type": "scheduled",
                "schedule": trigger.schedule,
                "timezone": trigger.timezone,
            },
            "note": "TrigA v0.2 workflow YAML triggers block is inert; create/link this automation via /api/automations and /api/workflows/{id}/triggers.",
            "workflow_id": ir.workflow.id,
        })
    } else {
        serde_json::json!({
            "trigger": {"type": "manual"},
            "workflow_id": ir.workflow.id,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_ir() -> WorkflowIr {
        WorkflowIr::from_process_model(
            "proc_001",
            &serde_json::json!({
                "name": "売上報告書作成",
                "description": "売上データを集計する",
                "steps": [
                    {"action": "app.open", "application": "Excel", "description": "売上データを開く"},
                    {"action": "data.prepare", "application": "Excel", "description": "売上データを取得する"},
                    {"action": "notification.log", "application": "System", "description": "完了ログ"}
                ]
            }),
        )
    }

    #[test]
    fn builds_and_validates_ir() {
        let ir = sample_ir();
        let report = validate_ir(&ir);
        assert!(!report.unsupported_nodes.is_empty() || report.missing_config.len() >= 1);
        assert!(report.errors.is_empty());
        assert!(report.warnings.iter().any(|w| w.contains("未設定")));
    }

    #[test]
    fn exports_triga_yaml_with_schema_version_1() {
        let ir = sample_ir();
        let (yaml, report) = export_triga_yaml(&ir).unwrap();
        assert!(yaml.contains("schema_version: 1"));
        assert!(yaml.contains("type: python.script"));
        assert!(yaml.contains("source_port: next"));
        assert!(report.legacy_automation.is_some());
    }

    #[test]
    fn detects_cycles() {
        let mut ir = sample_ir();
        let last = ir.workflow.nodes.last().unwrap().id.clone();
        ir.workflow.edges.push(IrEdge {
            from: last,
            to: "node_start".to_string(),
            source_port: "next".to_string(),
            target_port: "in".to_string(),
        });
        assert!(detect_cycle(&ir));
        assert!(validate_ir(&ir).errors.iter().any(|e| e.contains("cycle")));
    }
}
