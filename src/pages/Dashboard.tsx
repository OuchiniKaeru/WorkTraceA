import { useEffect, useState } from "react";
import { Card, Empty, ErrorBox, formatTime } from "../components/common";
import { api } from "../services/tauri";
import type { DashboardSummary } from "../types";

export function Dashboard({ refreshToken }: { refreshToken: number }) {
  const [data, setData] = useState<DashboardSummary | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    api.dashboard().then(setData).catch((e) => setError(String(e?.message ?? e)));
  }, [refreshToken]);

  if (error) return <ErrorBox message={error} />;
  if (!data) return <p className="muted">読み込み中…</p>;

  return (
    <div style={{ display: "grid", gap: 16 }}>
      <div className="grid cards">
        <Card><div className="metric">{data.events_today}</div><div className="metric-label">本日の観測イベント</div></Card>
        <Card><div className="metric">{data.recording_minutes_today}</div><div className="metric-label">本日の記録時間（分）</div></Card>
        <Card><div className="metric">{data.sessions_today}</div><div className="metric-label">本日のセッション</div></Card>
        <Card><div className="metric">{data.process_count}</div><div className="metric-label">発見された業務</div></Card>
        <Card><div className="metric">{data.automation_candidate_count}</div><div className="metric-label">自動化候補</div></Card>
        <Card><div className="metric">{data.estimated_saving_hours.toFixed(1)}</div><div className="metric-label">推定削減時間（時間/月）</div></Card>
      </div>

      <div className="grid two">
        <Card title="最近発見された業務">
          {data.recent_processes.length === 0 ? <Empty /> : (
            <table><thead><tr><th>業務名</th><th>検出回数</th></tr></thead><tbody>
              {data.recent_processes.map((p) => <tr key={p.id}><td>{p.name}</td><td>{p.frequency_count}</td></tr>)}
            </tbody></table>
          )}
        </Card>
        <Card title="最近の分析結果">
          {data.recent_analyses.length === 0 ? <Empty /> : (
            <table><thead><tr><th>種別</th><th>開始時刻</th></tr></thead><tbody>
              {data.recent_analyses.map((a) => <tr key={a.id}><td>{a.analysis_type}</td><td>{formatTime(a.started_at)}</td></tr>)}
            </tbody></table>
          )}
        </Card>
      </div>

      <Card title="監視機能の利用可能性">
        <p className="muted">プラットフォーム: {data.capabilities.platform}</p>
        <div className="controls">
          <span className="badge">{data.capabilities.active_window ? "ウィンドウ監視: 有効" : "ウィンドウ監視: 不可"}</span>
          <span className="badge">{data.capabilities.process_info ? "プロセス情報: 有効" : "プロセス情報: 不可"}</span>
          <span className="badge">{data.capabilities.file_watch ? "ファイル監視: 有効" : "ファイル監視: 不可"}</span>
          <span className="badge">{data.capabilities.browser_events ? "ブラウザ: 有効" : "ブラウザ: 拡張で無効"}</span>
        </div>
        {data.capabilities.notes.map((note) => <p key={note} className="muted">{note}</p>)}
        {data.dropped_events > 0 && <p className="muted">欠落イベント: {data.dropped_events} 件</p>}
      </Card>
    </div>
  );
}
