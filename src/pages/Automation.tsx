import { useCallback, useEffect, useState } from "react";
import { Badge, Card, Empty, ErrorBox, formatDuration, formatTime } from "../components/common";
import { api } from "../services/tauri";
import type { Candidate, Page, ProcessModel } from "../types";

const RANK_TONE = { A: "good", B: "good", C: "warn", D: "bad" } as const;

export function Automation({ onWorkflow }: { onWorkflow: (modelId: string) => void }) {
  const [candidates, setCandidates] = useState<Page<Candidate> | null>(null);
  const [models, setModels] = useState<ProcessModel[]>([]);
  const [busy, setBusy] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const load = useCallback(async () => {
    try {
      const [c, p] = await Promise.all([api.candidates(), api.processes()]);
      setCandidates(c); setModels(p.items);
    } catch (err) { setError(String((err as { message?: string })?.message ?? err)); }
  }, []);
  useEffect(() => { void load(); }, [load]);

  const evaluate = async (modelId: string) => {
    setBusy(modelId); setError(null);
    try { await api.analyzeCandidate(modelId); await load(); }
    catch (err) { setError(String((err as { message?: string })?.message ?? err)); }
    finally { setBusy(null); }
  };

  const setStatus = async (id: string, status: string) => {
    try { await api.candidateStatus(id, status); await load(); }
    catch (err) { setError(String((err as { message?: string })?.message ?? err)); }
  };

  return (
    <div style={{ display: "grid", gap: 16 }}>
      <ErrorBox message={error} />
      <Card title="自動化候補を評価する対象">
        {models.length === 0 ? <Empty message="先に業務プロセスを分析してください" /> : (
          <div className="controls">
            {models.map((m) => (
              <button key={m.id} className="btn" disabled={busy === m.id} onClick={() => void evaluate(m.id)}>
                {busy === m.id ? "評価中…" : `${m.name} を評価`}
              </button>
            ))}
          </div>
        )}
      </Card>

      <Card title={`自動化候補（${candidates?.total ?? 0} 件）`}>
        {!candidates?.items.length ? <Empty message="自動化候補はまだありません" /> : (
          <table><thead><tr><th>業務</th><th>スコア</th><th>ランク</th><th>推定削減/月</th><th>対応</th><th>状態</th></tr></thead><tbody>
            {candidates.items.map((c) => {
              const details = JSON.parse(c.score_details_json || "{}") as Record<string, number>;
              return (
                <tr key={c.id}>
                  <td>
                    <strong>{models.find((m) => m.id === c.process_model_id)?.name ?? c.process_model_id}</strong>
                    <div className="muted" style={{ marginTop: 4 }}>
                      {Object.entries(details).map(([k, v]) => `${k}: ${Math.round(v)}`).join(" / ")}
                    </div>
                  </td>
                  <td>{c.score.toFixed(1)}</td>
                  <td><Badge tone={RANK_TONE[c.rank as keyof typeof RANK_TONE] ?? undefined}>{c.rank}</Badge></td>
                  <td>{formatDuration(c.estimated_saving_ms)}</td>
                  <td>
                    <button className="btn" onClick={() => onWorkflow(c.process_model_id)}>Workflow IR</button>
                  </td>
                  <td>
                    <select value={c.status} onChange={(e) => void setStatus(c.id, e.target.value)}>
                      {["proposed", "accepted", "rejected", "implemented"].map((s) => <option key={s} value={s}>{s}</option>)}
                    </select>
                    <div className="muted" style={{ fontSize: 11 }}>{formatTime(c.created_at)}</div>
                  </td>
                </tr>
              );
            })}
          </tbody></table>
        )}
      </Card>
    </div>
  );
}
