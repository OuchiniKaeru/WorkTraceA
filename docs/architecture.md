# WorkTrace A アーキテクチャ

## 構成

- **Tauri 2 UI (TypeScript/React)**: 状態表示・操作・分析結果の閲覧。DB を直接触らず、Tauri Commands 経由で Rust Core を呼ぶ。
- **Rust Core**: Recorder / OS Adapter / File Monitor / Privacy Filter / Event Pipeline / SQLite / Analysis Orchestrator / Workflow IR 検証 / CLI Adapter。
- **Python Analysis Worker**: JSONL(stdin/stdout) でセッション推定・パターン検出・DFG・プロセスモデル・自動化スコア・Workflow IR を生成。
- **External AI Agent CLI**: 非対話実行可能な外部エージェント。WorkTrace A は認証情報を保持しない。

## プロセス間通信

1 行 1 JSON。ログは stderr。リクエストは `protocol_version` / `request_id` / `method` / `params`、応答は `status` / `result` / `error`。Rust はタイムアウト・キャンセル・異常終了を監視する。

## 分離 principle

- 監視（Recorder）と分析（Worker）は独立。Worker が停止しても記録は継続する。
- OS 固有コードは `src-tauri/src/os/{windows,linux}.rs` に閉じ込める。
- SQLite が唯一の正本。YAML は交換形式であり正本ではない。
- イベント共通スキーマは `schemas/event.schema.json`（version 1.0）。

## データフロー

```
OS Event -> Normalizer -> Privacy Filter -> Dedup/Debounce -> Bounded Queue -> SQLite
SQLite -> (snapshot JSON) -> Python Worker -> analysis results -> SQLite
Process Model -> Workflow IR -> validation -> TrigA YAML (preview/export only)
```
