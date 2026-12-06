import { useCallback, useEffect, useState } from "react";
import { api } from "./services/tauri";
import type { RecorderStatus } from "./types";
import { Dashboard } from "./pages/Dashboard";
import { Timeline } from "./pages/Timeline";
import { Processes } from "./pages/Processes";
import { Automation } from "./pages/Automation";
import { Workflow } from "./pages/Workflow";
import { Analysis } from "./pages/Analysis";
import { Settings } from "./pages/Settings";

type Page = "dashboard" | "timeline" | "processes" | "automation" | "workflow" | "analysis" | "settings";

const NAV: Array<{ id: Page; label: string; icon: string }> = [
  { id: "dashboard", label: "ダッシュボード", icon: "▦" },
  { id: "timeline", label: "操作履歴", icon: "≡" },
  { id: "processes", label: "業務プロセス", icon: "◇" },
  { id: "automation", label: "自動化提案", icon: "✦" },
  { id: "workflow", label: "ワークフロー", icon: "⌁" },
  { id: "analysis", label: "分析履歴", icon: "◷" },
  { id: "settings", label: "設定", icon: "⚙" },
];

const STATUS_LABEL: Record<string, string> = { stopped: "停止中", recording: "記録中", paused: "一時停止" };

export default function App() {
  const [page, setPage] = useState<Page>("dashboard");
  const [status, setStatus] = useState<RecorderStatus | null>(null);
  const [refreshToken, setRefreshToken] = useState(0);
  const [error, setError] = useState<string | null>(null);
  const [workflowModel, setWorkflowModel] = useState<string | null>(null);

  const refresh = useCallback(async () => {
    try {
      const s = await api.recorderStatus();
      setStatus(s);
      setRefreshToken((n) => n + 1);
      setError(null);
    } catch (err) { setError(String((err as { message?: string })?.message ?? err)); }
  }, []);

  useEffect(() => { void refresh(); }, [refresh]);

  const changeStatus = async (action: "start" | "pause" | "resume" | "stop") => {
    try {
      const next = await api[`recorder${action[0].toUpperCase()}${action.slice(1)}` as "recorderStart"]();
      setStatus(next); setError(null);
      setRefreshToken((n) => n + 1);
    } catch (err) { setError(String((err as { message?: string })?.message ?? err)); }
  };

  const current = NAV.find((item) => item.id === page)!;

  return (
    <div className="app">
      <aside className="sidebar">
        <div className="brand">WorkTrace A<small>業務プロセス発見・自動化提案</small></div>
        {NAV.map((item) => (
          <button key={item.id} className={`nav-item ${page === item.id ? "active" : ""}`} onClick={() => setPage(item.id)}>
            <span className="nav-icon">{item.icon}</span>{item.label}
          </button>
        ))}
        <div className="sidebar-footer">ローカル SQLite / プライバシー重視<br />v1.0</div>
      </aside>

      <div className="main">
        <header className="header">
          <h1>{current.label}</h1>
          <span className={`status-pill ${status?.status ?? "stopped"}`}>
            <span className="dot" />{STATUS_LABEL[status?.status ?? "stopped"] ?? "停止中"}
          </span>
          <div className="header-actions">
            {status?.status === "stopped" && <button className="btn primary" onClick={() => void changeStatus("start")}>記録開始</button>}
            {status?.status === "recording" && <button className="btn" onClick={() => void changeStatus("pause")}>一時停止</button>}
            {status?.status === "paused" && <button className="btn primary" onClick={() => void changeStatus("resume")}>再開</button>}
            {status?.status !== "stopped" && <button className="btn danger" onClick={() => void changeStatus("stop")}>停止</button>}
            <button className="btn" onClick={() => void refresh()}>更新</button>
          </div>
        </header>
        <main className="content">
          {error && <div className="error">{error}</div>}
          {page === "dashboard" && <Dashboard refreshToken={refreshToken} />}
          {page === "timeline" && <Timeline />}
          {page === "processes" && <Processes />}
          {page === "automation" && <Automation onWorkflow={(id) => { setWorkflowModel(id); setPage("workflow"); }} />}
          {page === "workflow" && <Workflow modelId={workflowModel} />}
          {page === "analysis" && <Analysis />}
          {page === "settings" && <Settings />}
        </main>
      </div>
    </div>
  );
}
