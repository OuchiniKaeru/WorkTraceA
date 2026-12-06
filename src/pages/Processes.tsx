import { useCallback, useEffect, useState } from "react";
import { Badge, Card, Empty, ErrorBox, formatDuration } from "../components/common";
import { api } from "../services/tauri";
import type { Page, ProcessModel } from "../types";

export function Processes() {
  const [models, setModels] = useState<Page<ProcessModel> | null>(null);
  const [selected, setSelected] = useState<ProcessModel | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const load = useCallback(async () => {
    try { setModels(await api.processes()); }
    catch (err) { setError(String((err as { message?: string })?.message ?? err)); }
  }, []);
  useEffect(() => { void load(); }, [load]);

  const analyze = async () => {
    setBusy(true); setError(null);
    try {
      await api.analyzeProcesses();
      await load();
    } catch (err) {
      setError(String((err as { message?: string })?.message ?? err));
    } finally { setBusy(false); }
  };

  const open = async (id: string) => {
    try { setSelected(await api.process(id)); }
    catch (err) { setError(String((err as { message?: string })?.message ?? err)); }
  };

  const steps = selected?.steps ?? selected?.model?.steps ?? [];

  return (
    <div style={{ display: "grid", gap: 16 }}>
      <ErrorBox message={error} />
      <div className="controls">
        <button className="btn primary" disabled={busy} onClick={() => void analyze()}>{busy ? "分析中…" : "プロセスを分析"}</button>
        <button className="btn" onClick={() => void load()}>更新</button>
        <span className="muted">分析には Python Worker が必要です。Worker が停止しても記録は継続します。</span>
      </div>

      <div className="grid two">
        <Card title={`発見された業務（${models?.total ?? 0} 件）`}>
          {!models?.items.length ? <Empty message="まだ業務プロセスが発見されていません" /> : (
            <table><thead><tr><th>業務名</th><th>頻度</th><th>平均時間</th><th>信頼度</th></tr></thead><tbody>
              {models.items.map((m) => (
                <tr key={m.id} onClick={() => void open(m.id)} style={{ cursor: "pointer" }}>
                  <td>{m.name}</td><td>{m.frequency_count}</td>
                  <td>{formatDuration(m.avg_duration_ms)}</td>
                  <td>{(m.confidence * 100).toFixed(0)}%</td>
                </tr>
              ))}
            </tbody></table>
          )}
        </Card>

        <Card title={selected ? selected.name : "プロセス詳細"}>
          {!selected ? <Empty message="業務を選択してください" /> : (
            <>
              <p className="muted">{selected.description}</p>
              <div className="controls">
                <Badge tone="good">{selected.status}</Badge>
                <Badge>観測 {selected.frequency_count} 回</Badge>
                <Badge>平均 {formatDuration(selected.avg_duration_ms)}</Badge>
              </div>
              <h3>業務フロー</h3>
              <div className="flow">
                {steps.map((step, index) => (
                  <span key={`${step.step_id ?? step.order}-${index}`} style={{ display: "contents" }}>
                    <div className="flow-node"><strong>{step.description}</strong><small>{step.action} / {step.application ?? "—"}</small></div>
                    {index < steps.length - 1 && <span className="flow-arrow">→</span>}
                  </span>
                ))}
              </div>
              <h3 style={{ marginTop: 16 }}>手順一覧</h3>
              <table><thead><tr><th>#</th><th>操作</th><th>説明</th><th>観測/推定</th><th>信頼度</th></tr></thead><tbody>
                {steps.map((step, i) => (
                  <tr key={i}>
                    <td>{step.order}</td><td className="mono">{step.action}</td><td>{step.description}</td>
                    <td>{step.observed ? <Badge tone="good">観測</Badge> : <Badge tone="warn">推定</Badge>}</td>
                    <td>{(step.confidence * 100).toFixed(0)}%</td>
                  </tr>
                ))}
              </tbody></table>
              {selected.variants && selected.variants.length > 0 && (
                <>
                  <h3 style={{ marginTop: 16 }}>バリエーション</h3>
                  {selected.variants.map((v) => <div key={v.signature} className="list-row"><span className="mono">{v.signature}</span><span>{v.frequency_count} 回</span></div>)}
                </>
              )}
            </>
          )}
        </Card>
      </div>
    </div>
  );
}
