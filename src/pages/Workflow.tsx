import { useCallback, useEffect, useState } from "react";
import { Badge, Card, Empty, ErrorBox } from "../components/common";
import { api } from "../services/tauri";
import type { ProcessModel, ValidationReport, WorkflowIr } from "../types";

export function Workflow({ modelId }: { modelId: string | null }) {
  const [models, setModels] = useState<ProcessModel[]>([]);
  const [selectedId, setSelectedId] = useState<string | null>(modelId);
  const [ir, setIr] = useState<WorkflowIr | null>(null);
  const [report, setReport] = useState<ValidationReport | null>(null);
  const [yaml, setYaml] = useState<string>("");
  const [error, setError] = useState<string | null>(null);

  useEffect(() => { if (modelId) setSelectedId(modelId); }, [modelId]);
  useEffect(() => { api.processes().then((p) => setModels(p.items)).catch(() => undefined); }, []);

  const generate = useCallback(async (id: string) => {
    setError(null);
    try {
      const generated = await api.generateIr(id);
      setIr(generated);
      const result = await api.validateIr(generated);
      setReport(result);
      const exported = await api.exportYaml(generated);
      setYaml(exported.yaml);
      setReport(exported.validation ?? result);
    } catch (err) { setError(String((err as { message?: string })?.message ?? err)); }
  }, []);

  useEffect(() => { if (selectedId) void generate(selectedId); }, [selectedId, generate]);

  const copy = () => { void navigator.clipboard?.writeText(yaml); };

  return (
    <div style={{ display: "grid", gap: 16 }}>
      <ErrorBox message={error} />
      <Card title="Workflow IR を生成">
        <div className="controls">
          <select value={selectedId ?? ""} onChange={(e) => setSelectedId(e.target.value || null)}>
            <option value="">業務を選択…</option>
            {models.map((m) => <option key={m.id} value={m.id}>{m.name}</option>)}
          </select>
          <button className="btn primary" disabled={!selectedId} onClick={() => selectedId && void generate(selectedId)}>再生成</button>
          <span className="muted">生成後は必ず検証・レビュー・テストを行ってください。</span>
        </div>
      </Card>

      {!ir ? <Empty message="業務を選択すると Workflow IR が生成されます" /> : (
        <div className="grid two">
          <Card title={`Workflow IR / ${ir.workflow.name}`}>
            <p className="muted">{ir.workflow.id} / {ir.generated_at}</p>
            <h3>ノード</h3>
            <div className="flow">
              {ir.workflow.nodes.map((node, index) => (
                <span key={node.id} style={{ display: "contents" }}>
                  <div className="flow-node"><strong>{node.name}</strong><small>{node.type}</small></div>
                  {index < ir.workflow.nodes.length - 1 && <span className="flow-arrow">→</span>}
                </span>
              ))}
            </div>
            <h3 style={{ marginTop: 16 }}>要件・未確定情報</h3>
            {ir.requirements.length === 0 ? <p className="muted">なし</p> : (
              <div>
                {ir.requirements.map((r, i) => (
                  <div className="list-row" key={i}>
                    <span><Badge tone={r.type === "unsupported_node" ? "bad" : "warn"}>{r.type}</Badge> {r.description}</span>
                  </div>
                ))}
              </div>
            )}
          </Card>

          <Card title="検証結果 / TrigA YAML プレビュー">
            {report && (
              <>
                <p>{report.valid ? <Badge tone="good">検証成功</Badge> : <Badge tone="bad">未解決の問題あり</Badge>}</p>
                {report.errors.map((e, i) => <p key={i} className="muted">エラー: {e}</p>)}
                {report.warnings.map((w, i) => <p key={i} className="muted">警告: {w}</p>)}
                {report.unsupported_nodes.length > 0 && <p className="muted">未対応ノード: {report.unsupported_nodes.join(", ")}</p>}
              </>
            )}
            <div className="controls" style={{ marginTop: 12 }}>
              <button className="btn" onClick={copy} disabled={!yaml}>YAML をコピー</button>
              <Badge>登録・実行は行いません</Badge>
            </div>
            <pre>{yaml || "// YAML はまだ生成されていません"}</pre>
          </Card>
        </div>
      )}
    </div>
  );
}
