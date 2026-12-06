import { useCallback, useEffect, useState } from "react";
import { Badge, Card, Empty, ErrorBox, formatTime } from "../components/common";
import { api } from "../services/tauri";
import type { AnalysisRun, Page } from "../types";

const TYPES = [
  { value: "sessions", label: "セッション推定" },
  { value: "patterns", label: "繰り返しパターン検出" },
  { value: "processes", label: "業務プロセス発見" },
  { value: "automation", label: "自動化評価" },
];

export function Analysis() {
  const [runs, setRuns] = useState<Page<AnalysisRun> | null>(null);
  const [analysisType, setAnalysisType] = useState("processes");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const load = useCallback(async () => {
    try { setRuns(await api.analysisRuns()); }
    catch (err) { setError(String((err as { message?: string })?.message ?? err)); }
  }, []);
  useEffect(() => { void load(); }, [load]);

  const start = async () => {
    setBusy(true); setError(null);
    try {
      await api.startAnalysis(analysisType);
      setTimeout(() => void load(), 1500);
    } catch (err) { setError(String((err as { message?: string })?.message ?? err)); }
    finally { setBusy(false); }
  };

  return (
    <div style={{ display: "grid", gap: 16 }}>
      <ErrorBox message={error} />
      <Card title="分析を実行">
        <div className="controls">
          <select value={analysisType} onChange={(e) => setAnalysisType(e.target.value)}>
            {TYPES.map((t) => <option key={t.value} value={t.value}>{t.label}</option>)}
          </select>
          <button className="btn primary" disabled={busy} onClick={() => void start()}>{busy ? "開始中…" : "分析開始"}</button>
          <span className="muted">分析はバックグラウンドで実行され、Recorder は継続します。</span>
        </div>
      </Card>

      <Card title={`分析履歴（${runs?.total ?? 0} 件）`}>
        {!runs?.items.length ? <Empty message="分析履歴はありません" /> : (
          <table><thead><tr><th>種別</th><th>開始</th><th>終了</th><th>状態</th><th>エラー</th><th></th></tr></thead><tbody>
            {runs.items.map((run) => (
              <tr key={run.id}>
                <td>{run.analysis_type}</td>
                <td className="mono">{formatTime(run.started_at)}</td>
                <td className="mono">{formatTime(run.finished_at)}</td>
                <td>
                  <Badge tone={run.status === "completed" ? "good" : run.status === "failed" ? "bad" : "warn"}>{run.status}</Badge>
                </td>
                <td className="muted">{run.error_message ?? "—"}</td>
                <td>{run.status === "running" && <button className="btn" onClick={() => void api.cancelAnalysis(run.id).then(load)}>キャンセル</button>}</td>
              </tr>
            ))}
          </tbody></table>
        )}
      </Card>
    </div>
  );
}
