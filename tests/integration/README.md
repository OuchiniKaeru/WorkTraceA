# 統合テスト手順

## Rust 単体テスト

```
cd src-tauri
cargo test --all-targets
```

## Worker 単体テスト（uv が必要）

```
uv run --project analysis-worker python -m unittest discover -s analysis-worker/tests -v
```

## JSONL プロトコルの手動確認

```
uv run --project analysis-worker python analysis-worker/src/worktrace_worker/main.py < tests/fixtures/request.jsonl
```

`tests/fixtures/sample-events.jsonl` はイベント共通形式の例。`analyze.processes` の `params.events` にこの配列を渡すとプロセスモデルが返る。

## E2E 確認項目（仕様 19.3）

1. Recorder を開始し、Excel ファイルを開く → `app.activated` が保存される。
2. ファイル監視フォルダでファイルを作成・変更 → `file.created` / `file.modified` が保存される。
3. 「業務プロセスを分析」を実行 → セッション・プロセスモデルが生成される（Python Worker 要）。
4. 同じ手順を 3 回繰り返す → 繰り返しパターンとして検出される。
5. 自動化候補を評価 → スコア・内訳が表示される。
6. Workflow IR を生成 → 検証結果と TrigA YAML プレビューが表示される。
7. 記録を停止 → 新規イベントが保存されないことを確認する。
