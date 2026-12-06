# イベント共通スキーマ (1.0)

正本は `schemas/event.schema.json`。Rust の `WorkEvent` と Python Worker の入力が同じ形式を扱う。

## 必須項目

| 項目 | 説明 |
|---|---|
| `event_id` | UUID 等の一意 ID |
| `schema_version` | `"1.0"` |
| `timestamp` | UTC ミリ秒（ISO 8601 は `timestamp_iso` に併記） |
| `session_id` | 記録セッション ID |
| `source` | 取得元（windows / notify / system 等） |
| `event_type` | イベント種別 |
| `actor` | `type` = human / agent / system |
| `attributes` | 補足属性（上限付き） |
| `privacy` | classification / masked |

## 取得できない値

推測せず `null` とする。生データとマスキング後データを二重保存しない。Windows タイトルは設定で保存を無効化できる。

## 保存

SQLite の `events` テーブルに UTC ミリ秒で保存。インデックスは timestamp / (session_id, timestamp) / (event_type, timestamp) / (application_id, timestamp)。バッチ書き込み・キュー上限・欠落記録を実装している。
