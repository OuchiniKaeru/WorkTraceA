import { useEffect, useState } from "react";
import { Card, ErrorBox } from "../components/common";
import { api } from "../services/tauri";
import type { AppSettings } from "../types";

function Toggle({ label, checked, onChange }: { label: string; checked: boolean; onChange: (value: boolean) => void }) {
  return <label className="checkbox"><input type="checkbox" checked={checked} onChange={(e) => onChange(e.target.checked)} />{label}</label>;
}

export function Settings() {
  const [settings, setSettings] = useState<AppSettings | null>(null);
  const [saved, setSaved] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => { api.settings().then(setSettings).catch((e) => setError(String(e?.message ?? e))); }, []);
  if (!settings) return <ErrorBox message={error} />;

  const patch = (fn: (draft: AppSettings) => void) => {
    const draft = structuredClone(settings);
    fn(draft);
    setSettings(draft); setSaved(false);
  };

  const save = async () => {
    try { await api.saveSettings(settings); setSaved(true); setError(null); }
    catch (err) { setError(String((err as { message?: string })?.message ?? err)); }
  };

  const exportJsonl = async () => {
    try {
      const path = prompt("出力先ファイルの絶対パスを入力してください", "worktrace-events.jsonl");
      if (path) await api.exportEvents("jsonl", path);
    } catch (err) { setError(String((err as { message?: string })?.message ?? err)); }
  };

  return (
    <div style={{ display: "grid", gap: 16 }}>
      <ErrorBox message={error} />
      <div className="controls">
        <button className="btn primary" onClick={() => void save()}>設定を保存</button>
        <button className="btn" onClick={() => void exportJsonl()}>JSONL エクスポート</button>
        {saved && <span className="badge good">保存しました</span>}
      </div>

      <div className="grid two">
        <Card title="Recorder / プライバシー">
          <Toggle label="起動時に自動記録を開始" checked={settings.auto_start_recording} onChange={(v) => patch((d) => { d.auto_start_recording = v; })} />
          <Toggle label="ウィンドウタイトルを保存" checked={settings.privacy.store_window_titles} onChange={(v) => patch((d) => { d.privacy.store_window_titles = v; })} />
          <Toggle label="ウィンドウタイトルをマスキング" checked={settings.privacy.mask_window_titles} onChange={(v) => patch((d) => { d.privacy.mask_window_titles = v; })} />
          <Toggle label="パスをマスキング" checked={settings.privacy.mask_paths} onChange={(v) => patch((d) => { d.privacy.mask_paths = v; })} />
          <Toggle label="メールアドレスをマスキング" checked={settings.privacy.mask_emails} onChange={(v) => patch((d) => { d.privacy.mask_emails = v; })} />
          <Toggle label="外部 AI Agent CLI を利用する" checked={settings.privacy.external_ai_enabled} onChange={(v) => patch((d) => { d.privacy.external_ai_enabled = v; d.ai.enabled = v; })} />
          <Toggle label="AI 送信前にプレビューを要求" checked={settings.privacy.ai_input_preview_required} onChange={(v) => patch((d) => { d.privacy.ai_input_preview_required = v; d.ai.preview_required = v; })} />
          <Toggle label="画面取得を許可（初期無効）" checked={settings.privacy.screen_capture_enabled} onChange={(v) => patch((d) => { d.privacy.screen_capture_enabled = v; })} />
          <Toggle label="クリップボードイベントを許可（初期無効）" checked={settings.privacy.clipboard_events_enabled} onChange={(v) => patch((d) => { d.privacy.clipboard_events_enabled = v; })} />
          <label className="field"><span>データ保持期間（日）</span><input type="number" value={settings.privacy.retention_days} onChange={(e) => patch((d) => { d.privacy.retention_days = Number(e.target.value); })} /></label>
          <label className="field"><span>除外アプリ（カンマ区切り）</span><input value={settings.excluded_apps.join(", ")} onChange={(e) => patch((d) => { d.excluded_apps = e.target.value.split(",").map((s) => s.trim()).filter(Boolean); })} /></label>
          <label className="field"><span>除外フォルダ（カンマ区切り）</span><input value={settings.excluded_folders.join(", ")} onChange={(e) => patch((d) => { d.excluded_folders = e.target.value.split(",").map((s) => s.trim()).filter(Boolean); })} /></label>
          <label className="field"><span>監視フォルダ（カンマ区切り）</span><input value={settings.watched_folders.map((f) => f.path).join(", ")} onChange={(e) => patch((d) => { d.watched_folders = e.target.value.split(",").map((s) => s.trim()).filter(Boolean).map((path) => ({ path, recursive: true, enabled: true })); })} /></label>
        </Card>

        <Card title="分析 / TrigA">
          <label className="field"><span>分析対象期間（日）</span><input type="number" value={settings.analysis.date_range_days} onChange={(e) => patch((d) => { d.analysis.date_range_days = Number(e.target.value); })} /></label>
          <label className="field"><span>類似度しきい値</span><input type="number" min="0" max="1" step="0.05" value={settings.analysis.similarity_threshold} onChange={(e) => patch((d) => { d.analysis.similarity_threshold = Number(e.target.value); })} /></label>
          <label className="field"><span>最小繰り返し回数</span><input type="number" min="1" value={settings.analysis.min_repetitions} onChange={(e) => patch((d) => { d.analysis.min_repetitions = Number(e.target.value); })} /></label>
          <Toggle label="AI 分析を自動実行" checked={settings.analysis.auto_ai_analysis} onChange={(v) => patch((d) => { d.analysis.auto_ai_analysis = v; })} />
          <Toggle label="TrigA 連携を有効化" checked={settings.triga.enabled} onChange={(v) => patch((d) => { d.triga.enabled = v; })} />
          <Toggle label="副作用を伴う処理に人間承認を要求" checked={settings.triga.require_human_approval} onChange={(v) => patch((d) => { d.triga.require_human_approval = v; })} />
          <p className="muted">AI エージェントの認証情報は WorkTrace A に保存しません。各エージェント側で管理してください。</p>
        </Card>
      </div>
    </div>
  );
}
