# TrigA 連携

## 調査済みの事実（TrigA-Rust v0.2.1 ソース）

- Workflow YAML の最上位は `schema_version: 1`（整数）。validator は 1 以外を拒否。
- ノードは 20 種類（TrigA-Rust `src-tauri/src/workflow/node_registry.rs`）。
- edge は `{id, source, source_port, target, target_port}`。既定は `next` / `in`。
- snake_case。`logic.condition` の分岐は edge の `source_port: true/false`、`flow.for_each` は `next`/`done`。
- 参照は `{"$ref": "..."}` 形式。$ref は前方ノードのみ有効。
- 循环は不可。開始ノードと `flow.end` が必要。
- `python.script` は `script`、`file.list` は `path` が必須（`directory` ではない）。
- 最上位の `triggers:` はコード上パースされるだけで実行には使われない。スケジュール起動は legacy automation (`/api/automations`) を作成し `/api/workflows/{id}/triggers` でリンクする必要がある。
- 同梱 EXE は v0.1.0 で、Workflow YAML 自体を扱えない。v0.2.x ソースからのビルドが必要。

## WorkTrace A の変換

1. Process Model から Workflow IR（`ir_version: "1.0"`）を生成。
2. IR を検証（一意 ID・既知ノード・辺参照・必須設定・認証情報なし・循环なし）。
3. 未対応ノード（ブラウザ/Office/メール送信）は IRrequirement として表示し、YAML には出さない。
4. 既存ノードカタログに合わせて YAML を生成し、legacy automation 記述を検証結果と一緒に返す。
5. プレビュー・エクスポートのみ。登録・実行・有効化はユーザー操作なしに行わない。

## マッピング

| Workflow IR | TrigA node |
|---|---|
| schedule | legacy automation + link（YAML `triggers:` は惰性） |
| file.list | file.list (`path`) |
| file.copy | file.copy |
| file.move | file.move |
| command.exec | command.exec (`program`) |
| python.script | python.script (`script`) |
| logic.condition | logic.condition |
| logic.switch | logic.switch |
| notification.log | notification.log |
| flow.end | flow.end |
