import { useCallback, useEffect, useState } from "react";
import { Badge, Card, Empty, ErrorBox, formatTime } from "../components/common";
import { api } from "../services/tauri";
import type { Page, SessionRow, WorkEvent } from "../types";

export function Timeline() {
  const [events, setEvents] = useState<Page<WorkEvent> | null>(null);
  const [sessions, setSessions] = useState<Page<SessionRow> | null>(null);
  const [tab, setTab] = useState<"events" | "sessions">("events");
  const [typeFilter, setTypeFilter] = useState("");
  const [error, setError] = useState<string | null>(null);

  const load = useCallback(async () => {
    try {
      const [e, s] = await Promise.all([api.events(), api.sessions()]);
      setEvents(e); setSessions(s);
    } catch (err) {
      setError(String((err as { message?: string })?.message ?? err));
    }
  }, []);
  useEffect(() => { void load(); }, [load]);

  const filteredEvents = events?.items.filter((e) => !typeFilter || e.event_type === typeFilter) ?? [];
  const types = [...new Set(events?.items.map((e) => e.event_type) ?? [])];

  return (
    <div style={{ display: "grid", gap: 16 }}>
      <ErrorBox message={error} />
      <div className="controls">
        <button className={`btn ${tab === "events" ? "primary" : ""}`} onClick={() => setTab("events")}>操作履歴</button>
        <button className={`btn ${tab === "sessions" ? "primary" : ""}`} onClick={() => setTab("sessions")}>セッション</button>
        <button className="btn" onClick={() => void load()}>更新</button>
        {tab === "events" && (
          <select value={typeFilter} onChange={(e) => setTypeFilter(e.target.value)}>
            <option value="">すべての種別</option>
            {types.map((type) => <option key={type} value={type}>{type}</option>)}
          </select>
        )}
      </div>

      {tab === "events" ? (
        <Card title={`イベント（${filteredEvents.length} / ${events?.total ?? 0} 件）`}>
          {filteredEvents.length === 0 ? <Empty message="記録されたイベントはありません" /> : (
            <table><thead><tr><th>時刻</th><th>種別</th><th>アプリケーション</th><th>対象</th><th>プライバシー</th></tr></thead><tbody>
              {filteredEvents.map((event) => (
                <tr key={event.event_id}>
                  <td className="mono">{formatTime(event.timestamp)}</td>
                  <td><Badge tone={event.event_type.startsWith("file") ? "good" : undefined}>{event.event_type}</Badge></td>
                  <td>{event.application?.name ?? "—"}</td>
                  <td className="mono">{event.target?.path ?? event.target?.title ?? "—"}</td>
                  <td>{event.privacy.masked ? <Badge tone="warn">マスキング済み</Badge> : <Badge>内部</Badge>}</td>
                </tr>
              ))}
            </tbody></table>
          )}
        </Card>
      ) : (
        <Card title={`セッション（${sessions?.total ?? 0} 件）`}>
          {!sessions?.items.length ? <Empty message="セッションはまだ推定されていません" /> : (
            <table><thead><tr><th>開始</th><th>終了</th><th>状態</th><th>業務名</th><th>信頼度</th></tr></thead><tbody>
              {sessions.items.map((s) => (
                <tr key={s.id}>
                  <td className="mono">{formatTime(s.started_at)}</td>
                  <td className="mono">{formatTime(s.ended_at)}</td>
                  <td>{s.status}</td>
                  <td>{s.name ?? "未分類"}</td>
                  <td>{(s.confidence * 100).toFixed(0)}%</td>
                </tr>
              ))}
            </tbody></table>
          )}
        </Card>
      )}
    </div>
  );
}
