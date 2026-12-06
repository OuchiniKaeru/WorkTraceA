# WorkTrace A 実装仕様書

-   文書種別：実装仕様書
-   システム名：WorkTrace A
-   コンセプト：AIによる業務プロセス発見・分析・自動化提案システム
-   想定バージョン：1.0
-   対象アーキテクチャ：Rust + Tauri 2 / SQLite / Python分析エンジン / 外部AI Agent CLI連携
-   連携システム：TrigA

------------------------------------------------------------------------

# 1. 概要

## 1.1 目的

WorkTrace
Aは、PC上で行われる人間およびAIエージェントの業務活動を、プライバシーに配慮した形で記録・分析し、実際の業務プロセスを自動的に発見するデスクトップアプリケーションである。

蓄積したイベントログから、次の情報を抽出する。

-   どのような業務が行われているか
-   業務がどのような手順で実行されているか
-   どの程度の頻度で繰り返されているか
-   担当者や実施日によって手順がどのように異なるか
-   業務にどれくらいの時間がかかっているか
-   どの作業を自動化できる可能性があるか
-   自動化した場合にどの程度の時間を削減できるか

最終的には、発見した業務プロセスからTrigA用ワークフローを生成し、人間の確認とテストを経て自動化できるようにする。

## 1.2 基本コンセプト

システムは次の3つの主要機能を独立させる。

1.  **Recorder**：人間やAIエージェントの操作を記録する。
2.  **Process Miner**：イベントログから業務プロセスを発見・可視化する。
3.  **Automation
    Advisor**：自動化可能性を評価し、改善案やTrigAワークフローを生成する。

それぞれを疎結合にし、Recorderを停止せずに分析処理を実行できるようにする。

## 1.3 開発方針

-   デスクトップアプリケーションとして提供する。
-   基本データはローカルPCのSQLiteに保存する。
-   操作監視はRustで実装する。
-   UIはTauri 2とTypeScriptを使用する。
-   プロセスマイニング・統計処理はPythonの別プロセスで実行する。
-   AI機能は外部AIエージェントをCLIプロセスとして起動し、クエリを送信して結果を受け取る。
-   AIエージェント製品・モデルに依存しないCLI Adapterを設ける。
-   AIエージェントの出力はJSON Schema等で検証し、検証前の内容を実行しない。
-   OS固有機能はアダプターとして分離する。
-   TrigAとの連携は、アプリケーション非依存のWorkflow IRを介する。
-   監視対象や収集レベルはユーザーが明示的に設定できるようにする。
-   初期版では操作内容の常時記録や常時スクリーンショットを行わない。

## 1.4 対象ユーザー

-   定型業務の自動化を推進する担当者
-   情報システム部門
-   業務改善・DX担当者
-   AIエージェント導入担当者
-   個人のPC作業を分析したいユーザー

## 1.5 対象OS

初期実装ではWindows 11を主要対象とする。

LinuxはOSアダプターを分離したうえで対応する。LinuxではX11とWaylandの機能差を考慮し、取得可能な情報を機能単位で表示する。

macOSは将来の拡張対象とする。

OSの機能制約により取得できないイベントを、取得できたかのように扱ってはならない。

------------------------------------------------------------------------

# 2. システムの機能範囲

## 2.1 全体機能一覧

  -------------------------------------------------------------------------------------------------
  ID                機能                 概要                                     優先度
  ----------------- -------------------- ---------------------------------------- -----------------
  F-001             記録制御             記録開始・停止・一時停止                 必須

  F-002             アプリ監視           起動プロセス・アクティブアプリの取得     必須

  F-003             ウィンドウ監視       ウィンドウタイトル・切り替え時間の取得   必須

  F-004             ファイル監視         作成・変更・移動・削除等の取得           必須

  F-005             イベント保存         共通イベント形式でSQLiteへ保存           必須

  F-006             セッション推定       操作イベントを作業セッションに分類       必須

  F-007             繰り返し検出         類似した操作パターンを検出               必須

  F-008             業務プロセス発見     イベント列から業務フローを生成           必須

  F-009             業務可視化           業務手順・頻度・所要時間を表示           必須

  F-010             AI業務分類           業務名・説明・目的を推定                 必須

  F-011             自動化評価           自動化可能性をスコア化                   必須

  F-012             自動化提案           自動化方法・削減時間を提案               必須

  F-013             Workflow IR生成      業務プロセスを中間形式に変換             必須

  F-014             TrigA YAML生成       TrigA用YAMLを生成                        必須

  F-015             エクスポート         JSONL・CSV・JSON等で出力                 必須

  F-016             プライバシー制御     除外対象・マスキング・削除               必須

  F-017             ブラウザ連携         URLやページ遷移の取得                    拡張

  F-018             Office連携           Excel等のアプリ固有イベント取得          拡張

  F-019             画面OCR              明示的な操作時の画面解析                 拡張

  F-020             AIエージェント観測   AIのツール実行イベント取得               拡張

  F-021             効果測定             自動化前後の時間・品質比較               拡張

  F-022             属人化・差異検出     担当者間の業務手順の差異分析             拡張
  -------------------------------------------------------------------------------------------------

## 2.2 MVPの範囲

最初のリリースでは以下に限定する。

-   記録開始・停止
-   アクティブアプリの監視
-   ウィンドウタイトルの取得
-   ファイルイベントの監視
-   イベントのSQLite保存
-   操作履歴表示
-   セッションの自動分類
-   繰り返し作業の検出
-   業務プロセスの可視化
-   外部AIエージェントによる業務名・説明の推定
-   自動化候補の提示
-   JSONLエクスポート

MVPでは、キーボード入力内容、クリップボード内容、マウス座標、常時スクリーンショットを収集しない。

TrigA連携は、MVPではWorkflow
IRとYAMLのプレビュー・出力までを実装し、登録・実行は後続フェーズで行う。

------------------------------------------------------------------------

# 3. システムアーキテクチャ

## 3.1 論理構成

``` text
+------------------------------------------------------+
|                    WorkTrace A                       |
|                                                      |
|  +------------------- Tauri UI -------------------+  |
|  | Dashboard | Timeline | Processes | Suggestions |  |
|  +-------------------------+----------------------+  |
|                            | Tauri Commands         |
|  +-------------------------v----------------------+  |
|  |                  Rust Core                     |  |
|  |                                                |  |
|  |  Recorder     Session Manager   Event Pipeline |  |
|  |  OS Adapter   File Watcher      Privacy Filter |  |
|  |  Process Repo Workflow Exporter  Scheduler      |  |
|  +-------------------------+----------------------+  |
|                            |                         |
|                    +-------v-------+                 |
|                    |    SQLite     |                 |
|                    +-------+-------+                 |
|                            |                         |
|  +-------------------------v----------------------+  |
|  |             Analysis Orchestrator              |  |
|  +-------------------------+----------------------+  |
|                            | JSONL / JSON           |
|  +-------------------------v----------------------+  |
|  |              Python Analysis Worker            |  |
|  |                                                |  |
|  | Session Analysis | Process Mining | Statistics |  |
|  | Pattern Detection | Workflow IR Builder        |  |
|  +-------------------------+----------------------+  |
|                            |                         |
|  +-------------------------v----------------------+  |
|  |              AI Agent CLI Adapter              |  |
|  | Query Builder | Process Runner | JSON Validator |  |
|  +-------------------------+----------------------+  |
+----------------------------|-------------------------+
                             v
                    External AI Agent CLI
                   (NAMI / Hermes / other)
                            |
                            v
                    TrigA Integration
                 Workflow IR -> YAML
```

## 3.2 コンポーネント責務

### Tauri UI

-   ユーザー操作と状態表示
-   記録の開始・停止
-   監視設定
-   イベント履歴表示
-   業務プロセスのグラフ表示
-   AI分析結果の表示
-   自動化候補の確認・編集
-   ワークフローのプレビュー・エクスポート

### Rust Core

-   OSイベントの取得
-   ファイル監視
-   イベントの正規化
-   プライバシーフィルター
-   SQLiteへの保存
-   セッション管理
-   分析ジョブの管理
-   Python Workerとの通信
-   AI Agent CLI Adapterの管理（起動・終了・タイムアウト・キャンセル）
-   Workflow IRの検証・エクスポート
-   TrigA連携

### Python Analysis Worker

-   イベントの集計
-   セッションの推定
-   シーケンス類似度計算
-   繰り返し作業検出
-   Directly-Follows Graph生成
-   プロセスモデル生成
-   自動化可能性の統計評価
-   AI Agent CLIへ渡す分析コンテキストの作成
-   Workflow IRの候補生成（AI提案の検証後）

### AI Agent CLI Adapter

-   設定された外部AIエージェントCLIの起動
-   分析タスクに応じたクエリ・入力データの組み立て
-   JSONまたはJSONL形式での入力受け渡し
-   標準出力・標準エラー・終了コードの取得
-   応答JSONの抽出・検証
-   タイムアウト、キャンセル、リトライ、異常終了処理
-   AIエージェントごとのCLI差異を吸収

AIエージェントには、原則として生の画面情報や機密ファイル内容を渡さず、マスキング済みのイベント要約を渡す。

## 3.3 プロセス間通信

RustとPythonは標準入出力によるJSON Lines通信を基本とする。

1メッセージ1行とし、標準出力にはJSON応答だけを出力する。ログは標準エラー出力へ出す。

リクエスト例：

``` json
{
  "protocol_version": "1.0",
  "request_id": "req_001",
  "method": "analyze.processes",
  "params": {
    "date_from": "2026-12-01",
    "date_to": "2026-12-05"
  }
}
```

応答例：

``` json
{
  "protocol_version": "1.0",
  "request_id": "req_001",
  "status": "success",
  "result": {
    "process_count": 12
  },
  "error": null
}
```

必須メソッド：

-   `worker.health`
-   `analyze.sessions`
-   `analyze.patterns`
-   `analyze.processes`
-   `analyze.automation`
-   `build.workflow_ir`
-   `worker.shutdown`

通信にはタイムアウト、キャンセル、異常終了検知を実装する。

分析処理の実行中もRecorderは継続動作できるようにする。

------------------------------------------------------------------------

# 4. 推奨ディレクトリ構成

``` text
worktrace-a/
├── package.json
├── pnpm-lock.yaml
├── tsconfig.json
├── vite.config.ts
├── src/
│   ├── app/
│   ├── components/
│   │   ├── common/
│   │   ├── dashboard/
│   │   ├── timeline/
│   │   ├── process/
│   │   ├── automation/
│   │   └── settings/
│   ├── pages/
│   ├── hooks/
│   ├── services/
│   ├── types/
│   └── styles/
├── src-tauri/
│   ├── Cargo.toml
│   ├── tauri.conf.json
│   ├── capabilities/
│   ├── migrations/
│   ├── src/
│   │   ├── main.rs
│   │   ├── lib.rs
│   │   ├── commands/
│   │   ├── recorder/
│   │   ├── os/
│   │   │   ├── mod.rs
│   │   │   ├── windows/
│   │   │   └── linux/
│   │   ├── file_monitor/
│   │   ├── event_pipeline/
│   │   ├── privacy/
│   │   ├── session/
│   │   ├── database/
│   │   ├── analysis/
│   │   ├── workflow/
│   │   └── config/
│   └── icons/
├── analysis-worker/
│   ├── pyproject.toml
│   ├── src/
│   │   └── worktrace_worker/
│   │       ├── main.py
│   │       ├── protocol/
│   │       ├── sessions/
│   │       ├── mining/
│   │       ├── patterns/
│   │       ├── scoring/
│   │       ├── agent_cli/
│   │       │   ├── adapter.py
│   │       │   ├── command_builder.py
│   │       │   ├── protocol.py
│   │       │   ├── response_parser.py
│   │       │   └── providers/
│   │       ├── workflow/
│   │       └── schemas/
│   └── tests/
├── schemas/
│   ├── event.schema.json
│   ├── process-model.schema.json
│   └── workflow-ir.schema.json
├── docs/
│   ├── architecture.md
│   ├── privacy.md
│   ├── event-schema.md
│   └── trigA-integration.md
└── tests/
    ├── fixtures/
    └── integration/
```

既存プロジェクトの構成や命名規則がある場合は、上記をそのまま強制せず、責務単位で既存構成に合わせる。

------------------------------------------------------------------------

# 5. Recorder：操作記録エンジン

## 5.1 記録対象

### MVPで記録するイベント

  イベント             内容
  -------------------- ----------------------------
  `app.activated`      アクティブアプリの切り替え
  `app.started`        アプリケーションの起動
  `app.stopped`        アプリケーションの終了
  `window.activated`   アクティブウィンドウの変更
  `file.created`       ファイル作成
  `file.modified`      ファイル変更
  `file.deleted`       ファイル削除
  `file.renamed`       ファイル名変更
  `file.moved`         ファイル移動
  `session.started`    記録セッション開始
  `session.ended`      記録セッション終了

ファイル監視は設定されたフォルダだけを対象とする。

ファイルシステムイベントはOSやファイルシステムによって重複・欠落することがあるため、イベントのデバウンス、統合、再スキャンを実装する。

### 拡張イベント

-   `browser.navigation`
-   `browser.download`
-   `office.workbook.opened`
-   `office.workbook.saved`
-   `office.sheet.changed`
-   `clipboard.copy_detected`
-   `screen.snapshot_created`
-   `agent.tool.started`
-   `agent.tool.completed`
-   `agent.task.completed`

拡張イベントは各連携アダプターが明示的に有効化された場合だけ取得する。

## 5.2 OSアダプター

OS固有の処理を共通インターフェースに統一する。

概念インターフェース：

``` rust
pub trait ActivityMonitor {
    fn start(&mut self) -> Result<()>;
    fn stop(&mut self) -> Result<()>;
    fn capabilities(&self) -> MonitorCapabilities;
}
```

`MonitorCapabilities`には、利用可能な監視機能と制約を含める。

Windows実装では、ウィンドウ情報取得、プロセス情報取得、ファイル監視に適したWindows
APIを利用する。

Linux実装ではX11とWaylandを区別する。Waylandではデスクトップ環境やポータルの制約を尊重し、利用できない機能を無理に回避しない。

## 5.3 アクティブウィンドウの記録

取得項目：

-   OSプロセスID
-   実行ファイル名
-   アプリケーション名
-   ウィンドウタイトル
-   取得時刻
-   アクティブ状態の継続時間

ウィンドウタイトルには個人情報や機密情報が含まれる可能性があるため、保存前にマスキングルールを適用できるようにする。

同一アプリ・同一ウィンドウが継続している間、過剰なイベントを生成しない。状態変化を中心に記録し、利用時間は開始・終了時刻から算出する。

## 5.4 ファイル監視

利用ライブラリ候補：Rust `notify`

設定項目：

-   監視対象フォルダ
-   再帰監視の有無
-   除外フォルダ
-   除外拡張子
-   最大ファイルサイズ
-   一時ファイルの除外
-   ネットワークドライブの扱い

ファイルの内容は原則読み込まない。記録するのはパス、拡張子、サイズ、更新時刻、ファイル識別情報等のメタデータに限定する。

ファイル名・パスも機密情報になり得るため、保存対象の選択とマスキングを可能にする。

## 5.5 イベント共通形式

イベントは以下の共通形式に正規化する。

``` json
{
  "event_id": "uuid",
  "schema_version": "1.0",
  "timestamp": "2026-12-05T09:15:23.120+09:00",
  "session_id": "uuid",
  "source": "windows",
  "event_type": "file.created",
  "actor": {
    "type": "human",
    "id": null
  },
  "application": {
    "name": "Excel",
    "process_name": "EXCEL.EXE",
    "process_id": 1234
  },
  "target": {
    "type": "file",
    "path": "C:/Work/report.xlsx",
    "extension": ".xlsx"
  },
  "attributes": {},
  "privacy": {
    "classification": "internal",
    "masked": false
  }
}
```

要件：

-   時刻はタイムゾーン付きISO 8601で保存する。
-   DBではUTCの整数ミリ秒または統一したUTC文字列を使用する。
-   イベントIDはUUID等で一意にする。
-   スキーマバージョンを必須とする。
-   取得できない値は推測せずnullとする。
-   生データとマスキング後データを不用意に二重保存しない。
-   `attributes`に無制限の巨大データを格納しない。

## 5.6 イベント収集パイプライン

``` text
OS Event
   |
   v
Normalizer
   |
   v
Privacy Filter
   |
   v
Deduplicator / Debouncer
   |
   v
Bounded Queue
   |
   v
SQLite Batch Writer
```

要件：

-   監視処理とDB書き込みを分離する。
-   イベントを一定件数または一定時間ごとにまとめて保存する。
-   キュー上限を設定する。
-   DBが一時的に利用できない場合は再試行する。
-   キュー溢れを検知し、欠落件数を記録する。
-   Recorderの停止時にキューを可能な範囲でフラッシュする。
-   分析処理がDB書き込みを長時間ブロックしないようにする。

------------------------------------------------------------------------

# 6. Privacy：プライバシー・セキュリティ

## 6.1 基本方針

WorkTrace
Aは、業務の観測を目的とし、個人の入力内容を監視することを目的としない。

初期設定では必要最小限のメタデータだけを収集する。

## 6.2 必須機能

-   記録中であることを常にUIで表示する。
-   記録の一時停止・停止をワンクリックで実行できる。
-   アプリケーション単位の除外設定を提供する。
-   フォルダ単位の除外設定を提供する。
-   パス・ウィンドウタイトル等のマスキングを提供する。
-   保存データの閲覧・削除機能を提供する。
-   データ保持期間を設定できる。
-   外部AIエージェントへの送信を無効化できる。
-   外部送信時に送信内容のプレビューを表示する。
-   画面取得・クリップボード取得は初期状態で無効にする。
-   パスワード入力画面や機密アプリを除外できる。
-   収集機能ごとの状態を確認できる。

## 6.3 AIエージェントへの送信制御

AIエージェントCLIへ入力を渡す前に次の処理を行う。

1.  対象イベントの抽出
2.  不要な属性の削除
3.  パス・氏名・メールアドレス等のマスキング
4.  イベントの要約
5.  送信対象のプレビュー
6.  ユーザー設定に応じた送信

AIエージェントの認証情報は各エージェント側で管理する。WorkTrace Aは認証情報を読み取ったり、イベントDB・分析結果・ログ・Workflow IRへ複製したりしない。

## 6.4 データ保持

-   イベント保存期間を設定可能にする。
-   期間を過ぎたイベントを定期削除する。
-   業務プロセス集計を保持するかどうかを設定できる。
-   削除処理はトランザクション単位で行う。
-   エクスポートデータの保存先を明示する。

## 6.5 組織利用上の注意

組織で利用する場合は、利用目的、収集項目、閲覧権限、保存期間、本人への説明、社内規程との整合を導入前に確認する。

WorkTrace A自体に、従業員を秘密裏に監視する機能を設けない。

------------------------------------------------------------------------

# 7. SQLiteデータベース設計

## 7.1 基本方針

SQLiteを唯一の正本データとする。

-   RustからSQLx等を利用してアクセスする。
-   マイグレーションでスキーマを管理する。
-   UIからDBを直接操作しない。
-   Python Workerは原則としてRustから渡された分析用データを処理する。
-   大量データはJSONLの一時ファイル等で受け渡す。
-   YAMLはワークフローの交換形式であり、正本DBの代替にはしない。

## 7.2 テーブル一覧

  テーブル                  用途
  ------------------------- --------------------------------
  `app_settings`            アプリケーション設定
  `monitor_configs`         監視対象・除外設定
  `sessions`                記録セッション
  `applications`            アプリケーション情報
  `files`                   ファイルメタデータ
  `events`                  操作イベント
  `process_instances`       推定された業務実行単位
  `process_steps`           業務の手順
  `process_models`          発見された業務プロセス
  `process_variants`        業務手順のバリエーション
  `automation_candidates`   自動化候補
  `analysis_runs`           AI・分析の実行履歴
  `workflow_drafts`         Workflow IR・生成YAML
  `agent_traces`            AIエージェント観測情報（拡張）

## 7.3 主なテーブル定義

### sessions

  カラム       型             説明
  ------------ -------------- --------------------------------
  id           TEXT PK        セッションID
  started_at   INTEGER        開始時刻UTCミリ秒
  ended_at     INTEGER NULL   終了時刻
  status       TEXT           recording / paused / completed
  source       TEXT           desktop / imported / agent
  created_at   INTEGER        作成時刻

### events

  カラム            型          説明
  ----------------- ----------- ------------------------
  id                TEXT PK     イベントID
  session_id        TEXT FK     セッションID
  timestamp         INTEGER     発生時刻UTCミリ秒
  event_type        TEXT        イベント種別
  source            TEXT        取得元
  actor_type        TEXT        human / agent / system
  application_id    TEXT NULL   アプリID
  target_type       TEXT NULL   file / url / window等
  target_ref        TEXT NULL   対象参照
  attributes_json   TEXT        属性JSON
  privacy_json      TEXT        プライバシー情報
  schema_version    TEXT        スキーマバージョン

インデックス：

-   `(timestamp)`
-   `(session_id, timestamp)`
-   `(event_type, timestamp)`
-   `(application_id, timestamp)`

### applications

  カラム            型          説明
  ----------------- ----------- ------------------
  id                TEXT PK     アプリID
  process_name      TEXT        プロセス名
  display_name      TEXT        表示名
  executable_path   TEXT NULL   実行ファイルパス
  category          TEXT NULL   分類

### files

  カラム            型             説明
  ----------------- -------------- ------------------------------------
  id                TEXT PK        ファイルID
  normalized_path   TEXT           正規化パスまたはマスキング済みパス
  extension         TEXT NULL      拡張子
  size_bytes        INTEGER NULL   サイズ
  first_seen_at     INTEGER        初回観測
  last_seen_at      INTEGER        最終観測

ファイルパスをキーとして外部公開しない。必要に応じて内部IDやハッシュを使う。

### process_instances

  カラム             型             説明
  ------------------ -------------- --------------------------------------
  id                 TEXT PK        業務実行ID
  process_model_id   TEXT NULL      業務モデルID
  session_id         TEXT           元セッションID
  started_at         INTEGER        開始時刻
  ended_at           INTEGER NULL   終了時刻
  duration_ms        INTEGER NULL   所要時間
  confidence         REAL           推定信頼度
  classification     TEXT           classified / unclassified / reviewed

### process_models

  カラム            型             説明
  ----------------- -------------- ----------------------------------
  id                TEXT PK        業務モデルID
  name              TEXT           業務名
  description       TEXT           説明
  model_json        TEXT           プロセスモデル
  frequency_count   INTEGER        検出回数
  avg_duration_ms   INTEGER NULL   平均時間
  confidence        REAL           推定信頼度
  status            TEXT           discovered / reviewed / archived
  created_at        INTEGER        作成日時
  updated_at        INTEGER        更新日時

### process_steps

  カラム             型          説明
  ------------------ ----------- ----------------
  id                 TEXT PK     手順ID
  process_model_id   TEXT FK     業務モデルID
  sequence_no        INTEGER     表示順
  action_type        TEXT        操作種別
  application_name   TEXT NULL   アプリ名
  description        TEXT        手順説明
  event_type         TEXT NULL   元イベント種別
  confidence         REAL        信頼度

### process_variants

  カラム             型             説明
  ------------------ -------------- --------------------
  id                 TEXT PK        バリエーションID
  process_model_id   TEXT FK        業務モデルID
  signature          TEXT           手順パターンの署名
  steps_json         TEXT           手順列
  frequency_count    INTEGER        出現回数
  avg_duration_ms    INTEGER NULL   平均時間

### automation_candidates

  カラム                  型             説明
  ----------------------- -------------- ----------------------------------------------
  id                      TEXT PK        候補ID
  process_model_id        TEXT FK        業務モデルID
  score                   REAL           総合スコア
  score_details_json      TEXT           評価内訳
  recommendation_json     TEXT           提案
  estimated_saving_ms     INTEGER NULL   推定削減時間
  implementation_effort   TEXT           low / medium / high
  status                  TEXT           proposed / accepted / rejected / implemented
  created_at              INTEGER        作成日時

### analysis_runs

  カラム             型             説明
  ------------------ -------------- ---------------------------------------
  id                 TEXT PK        分析ID
  analysis_type      TEXT           分析種別
  started_at         INTEGER        開始
  finished_at        INTEGER NULL   終了
  status             TEXT           queued / running / completed / failed
  input_range_json   TEXT           対象範囲
  result_json        TEXT NULL      結果
  error_message      TEXT NULL      エラー

### workflow_drafts

  カラム             型          説明
  ------------------ ----------- -----------------------------------------
  id                 TEXT PK     下書きID
  process_model_id   TEXT FK     元業務モデル
  ir_json            TEXT        Workflow IR
  target_system      TEXT        trigA
  yaml_text          TEXT NULL   生成YAML
  validation_json    TEXT        検証結果
  status             TEXT        draft / validated / exported / imported
  created_at         INTEGER     作成日時
  updated_at         INTEGER     更新日時

## 7.4 マイグレーション

-   バージョン番号を管理する。
-   マイグレーションはトランザクションで実行する。
-   既存DBの破壊的変更を避ける。
-   新カラムは原則として追加方式にする。
-   起動時にDBバージョンを確認する。
-   マイグレーション失敗時は明確なエラーを表示する。
-   DBバックアップと復元の手順を用意する。

------------------------------------------------------------------------

# 8. Session Manager：業務セッション推定

## 8.1 目的

連続した操作イベントを、意味のある業務単位にまとめる。

単純な時間間隔だけで区切らず、アプリケーション、ファイル、操作順序等を考慮する。

## 8.2 推定要素

-   操作間隔
-   アクティブアプリの遷移
-   ファイルの入出力関係
-   同一ファイル・同一フォルダの関連性
-   曜日・時間帯
-   過去の業務モデルとの類似性
-   ユーザーによる手動補正

## 8.3 初期アルゴリズム

MVPでは次のルールベース方式を採用する。

1.  記録イベントを時刻順に並べる。
2.  設定した無操作時間を超えた場合に区切り候補を作る。
3.  ファイルやアプリの関連性が高い場合はセッション統合候補とする。
4.  長時間の離席や記録停止を区別する。
5.  セッション候補をDBに保存する。
6.  分析結果に信頼度を付ける。

初期値の無操作時間は10分とし、ユーザーが変更できるようにする。これは業務の終了を確定する値ではなく、区切り候補を作るための設定とする。

## 8.4 手動修正

ユーザーは次の操作を行える。

-   セッションを分割
-   複数セッションを統合
-   業務名を設定
-   業務カテゴリを設定
-   誤分類を修正
-   分析対象から除外

手動修正結果は、将来の分類改善に利用できるよう保存する。

------------------------------------------------------------------------

# 9. Process Miner：業務プロセス発見

## 9.1 基本処理

``` text
Events
  |
  v
Event Filtering
  |
  v
Session Grouping
  |
  v
Sequence Normalization
  |
  v
Pattern Detection
  |
  v
Process Mining
  |
  v
Process Model
```

## 9.2 イベント正規化

OSやアプリごとに異なるイベントを共通のアクションカテゴリに変換する。

例：

  元イベント                  正規化アクション
  --------------------------- -------------------
  Excelプロセスがアクティブ   `app.use`
  PDFファイルを作成           `file.create`
  ファイルを移動              `file.move`
  ブラウザでURLを開く         `web.navigate`
  Outlookをアクティブ化       `email.app_use`
  Pythonツールを実行          `command.execute`

正規化ルールはバージョン管理し、再分析可能にする。

## 9.3 繰り返し作業の検出

最初に次の手法を実装する。

-   Directly-Follows Graph（DFG）
-   アクション列の署名化
-   n-gramによる部分パターン検出
-   編集距離によるシーケンス類似度
-   頻度・周期性の統計分析
-   アプリケーション遷移パターン

類似度の計算では、イベントの完全一致だけに依存しない。ファイル名や時刻など、毎回変化する属性を除外した特徴列を使う。

## 9.4 Directly-Follows Graph

各イベントをノード、連続して発生したイベント間の遷移をエッジとして集計する。

例：

``` text
Excelを開く
    |
    v
データを取得
    |
    v
ブラウザに入力
    |
    v
メール作成
    |
    v
PDF保存
```

エッジには以下を持たせる。

-   遷移回数
-   遷移確率
-   平均所要時間
-   最小・最大所要時間
-   信頼度

頻度の低い遷移は別表示できるようにする。

## 9.5 プロセスマイニングの拡張

MVPのDFGに加え、後続フェーズで以下を追加できる設計にする。

-   Heuristics Miner
-   Inductive Miner
-   プロセス適合性の評価
-   ボトルネック検出
-   ループ・例外経路検出

アルゴリズムを差し替えられるよう、Process
Minerの入出力を共通モデルにする。

## 9.6 業務モデル

``` json
{
  "process_id": "proc_001",
  "name": "売上報告書作成",
  "description": "売上データを集計し、業務システムへ登録して報告書を保存する業務",
  "frequency_count": 20,
  "average_duration_ms": 780000,
  "confidence": 0.88,
  "steps": [
    {
      "step_id": "step_1",
      "order": 1,
      "action": "app.open",
      "application": "Excel",
      "description": "売上データを開く",
      "confidence": 0.97
    },
    {
      "step_id": "step_2",
      "order": 2,
      "action": "data.prepare",
      "application": "Excel",
      "description": "売上データを取得する",
      "confidence": 0.78
    },
    {
      "step_id": "step_3",
      "order": 3,
      "action": "web.input",
      "application": "Browser",
      "description": "Webシステムへデータを入力する",
      "confidence": 0.72
    }
  ]
}
```

AIが推定した説明と、観測された事実を区別して保存する。

------------------------------------------------------------------------

# 10. AI Analyzer：外部AIエージェントによる業務理解

## 10.1 AIの役割

AIエージェントはイベントログから直接すべてを判断するのではなく、統計分析やプロセスマイニングで抽出した構造化情報を解釈する。

AIエージェントの担当：

-   業務名の推定
-   業務目的の説明
-   手順の自然言語化
-   業務カテゴリの分類
-   例外処理候補の抽出
-   自動化方法の提案
-   人間による確認が必要な箇所の特定

## 10.2 入力データ

AIエージェントには次の情報を渡す。

-   イベント種別の集計
-   アプリケーション名
-   操作順序
-   ファイル種別
-   頻度
-   平均所要時間
-   バリエーション
-   遷移グラフ
-   マスキング済み属性

生のイベント全文を大量に送らない。分析単位ごとに要約して送る。

## 10.3 出力形式

``` json
{
  "process_name": "売上報告書作成",
  "category": "reporting",
  "description": "売上データを集計し、業務システムに登録した後、報告書を保存する業務",
  "purpose": "売上情報の報告",
  "steps": [
    {
      "order": 1,
      "description": "売上データを開く",
      "observed": true,
      "confidence": 0.97
    },
    {
      "order": 2,
      "description": "売上データを取得する",
      "observed": false,
      "confidence": 0.78
    }
  ],
  "unknowns": [
    "Webシステムへの入力内容は未観測",
    "メール送信の有無は確認できていない"
  ],
  "human_review_required": true
}
```

`observed`は、直接観測された事実か、AIによる推定かを区別するために使用する。

## 10.4 External AI Agent CLI Adapter

### 10.4.1 基本方針

WorkTrace AはLLM APIを直接呼び出さない。AIによる意味理解・分類・説明・提案は、別途インストールされたAIエージェントをCLIから起動して実行する。

WorkTrace AはAIエージェントの内部実装、利用モデル、認証方式、ツール構成を管理しない。WorkTrace Aが管理するのは、CLIコマンドの実行、入力データの受け渡し、実行状態、出力の受領と検証である。

初期対応候補：

- NAMI CLI
- Hermes CLI
- その他、非対話実行と構造化出力に対応できるAIエージェントCLI

特定製品のコマンド仕様をアプリ本体へ埋め込まず、Provider Adapterとして分離する。

### 10.4.2 実行方式

-   Rust CoreがAI分析ジョブを作成する。
-   Python Analysis Workerが分析対象を集計し、AIへ渡すコンテキストをJSONファイルとして出力する。
-   Rust CoreのCLI AdapterがProvider設定に従ってAIエージェントを子プロセスとして起動する。
-   CLIにはタスク指示と入力JSONファイルのパス、または標準入力を渡す。
-   AIエージェントは指定されたJSON応答形式で標準出力へ結果を返す。
-   Adapterは終了コード、標準出力、標準エラーを回収する。
-   応答をJSON Schemaで検証し、正常な結果だけをDBへ登録する。

標準出力は機械可読な応答専用とし、進捗や診断ログは標準エラーへ出すことを推奨する。CLIがこの分離に対応しない場合は、Provider Adapter側で出力から応答部分を安全に抽出する。抽出できない場合は成功扱いにしない。

### 10.4.3 Provider設定

設定はSQLiteを正本として保存する。設定例：

```json
{
  "provider_id": "nami-local",
  "display_name": "NAMI CLI",
  "enabled": true,
  "program": "nami",
  "args": ["agent", "run", "--non-interactive"],
  "input_mode": "file_argument",
  "input_argument": "--input",
  "output_mode": "stdout_json",
  "working_directory": "{workspace}",
  "timeout_seconds": 600,
  "retry_count": 1,
  "environment_allowlist": ["PATH", "HOME"],
  "tasks": ["process_understanding", "automation_advice", "workflow_draft"]
}
```

上記は共通設定モデルの例であり、実際のCLI引数は各Provider Adapterで変換する。コマンド、引数、作業ディレクトリはユーザーが確認・設定できるようにする。任意のシェル文字列として連結せず、実行ファイルと引数配列を分離して起動する。

設定項目：

-   Provider ID・表示名・有効状態
-   実行ファイルパスまたはコマンド名
-   引数テンプレート（配列）
-   入力方式（標準入力／一時JSONファイル／引数でファイル指定）
-   出力方式（標準出力JSON／JSONファイル）
-   作業ディレクトリ
-   タイムアウト・リトライ回数
-   タスクごとの利用Provider
-   環境変数の許可リスト

APIキーやモデル設定などの認証・モデル選択はAIエージェント側の責務とし、WorkTrace Aへ登録・複製しない。

### 10.4.4 タスクの分離

AIへの依頼は1回の巨大なプロンプトに集約せず、次のタスク単位に分ける。

| task_id | 処理 | 主な入力 | 主な出力 |
|---|---|---|---|
| process_understanding | 業務プロセスの理解 | プロセスモデル・イベント要約 | 業務名・目的・説明・手順 |
| process_classification | 業務分類 | 業務説明・操作パターン | カテゴリ・タグ |
| repetition_explanation | 繰り返し作業の説明 | 頻度・類似パターン | 繰り返し理由・共通手順 |
| automation_advice | 自動化可能性の評価 | 手順・頻度・例外・利用アプリ | 自動化案・リスク・不足情報 |
| workflow_draft | TrigAワークフロー案の作成 | 承認済みプロセスモデル・ノードカタログ | Workflow IR候補 |

### 10.4.5 共通入出力プロトコル

AIエージェントへ渡す入力は、Providerに依存しないJSON形式とする。

```json
{
  "protocol_version": "1.0",
  "request_id": "ai_20261205_0001",
  "task_id": "process_understanding",
  "created_at": "2026-12-05T20:00:00+09:00",
  "instructions": [
    "入力に存在しない事実を推測で補完しない",
    "観測事実と推定を区別する",
    "不明な点はunknownsへ記載する",
    "指定されたJSONスキーマに従って応答する"
  ],
  "input": {
    "process_model_id": "proc_001",
    "events_summary": [],
    "statistics": {},
    "variants": []
  },
  "response_schema": "process-understanding.schema.json"
}
```

AIエージェントからの応答は次の共通エンベロープにする。

```json
{
  "protocol_version": "1.0",
  "request_id": "ai_20261205_0001",
  "task_id": "process_understanding",
  "status": "success",
  "result": {
    "process_name": "売上報告書作成",
    "category": "reporting",
    "description": "売上データを集計し報告書を保存する業務",
    "steps": [],
    "unknowns": [],
    "human_review_required": true
  },
  "warnings": []
}
```

`status`は`success`、`partial`、`failed`を使用する。`request_id`と`task_id`が要求と一致しない応答は破棄する。

### 10.4.6 CLI実行管理

-   子プロセスとして起動し、PIDと開始時刻を記録する。
-   タイムアウト時は終了要求を行い、猶予時間後も終了しない場合は強制終了する。
-   キャンセル操作をUIから実行できるようにする。
-   同時実行数に上限を設ける（初期値1）。
-   失敗時のリトライは回数上限を設け、同一ジョブの重複登録を防ぐ。
-   標準出力・標準エラーのサイズ上限を設定する。
-   終了コード0かつ応答スキーマ検証成功の場合のみ成功とする。
-   CLIが対話入力を要求した場合はハングさせず、非対話実行エラーとして扱う。
-   CLIが利用できない場合、Recorderや統計分析などAIを必要としない機能は継続利用可能にする。

### 10.4.7 セキュリティとプライバシー

-   実行ファイルと引数を分離し、シェル経由の文字列実行を避ける。
-   許可されたCLI実行ファイルのみを利用する。
-   入力データは送信前にマスキングし、ユーザーが送信対象を確認できるようにする。
-   一時入力ファイルはアクセス制限された専用ディレクトリへ作成し、処理後に削除する。
-   CLIへ渡すファイルは分析に必要な最小限に限定する。
-   環境変数を無制限に継承せず、許可リスト方式とする。
-   AIエージェントが返したコマンドやスクリプトをWorkTrace Aが直接実行しない。
-   AIエージェントの応答に含まれるファイルパスや命令を信頼済み入力として扱わない。
-   プロンプト全文、機密データ、認証情報を通常ログへ出力しない。

### 10.4.8 実行履歴

AIジョブごとに以下を保存する。

-   job_id / request_id / task_id / provider_id
-   対象プロセスモデルID
-   開始・終了時刻、所要時間
-   終了コード、status
-   リトライ回数
-   応答検証結果
-   エラー概要
-   入力・出力データのハッシュ

プロンプト全文や入力ファイル内容はデフォルトで保存しない。ユーザーが明示的にデバッグ保存を有効にした場合も、マスキングと保存期限を適用する。

## 10.5 AI出力の検証

-   JSON SchemaまたはPydanticで検証する。
-   不正なJSONは再試行回数を制限して修復する。
-   不明なイベントを創作しないようプロンプトで指定する。
-   信頼度の低い推定には警告を付ける。
-   AI出力を観測事実として上書きしない。
-   AIが生成した処理を自動実行しない。

------------------------------------------------------------------------

# 11. Automation Advisor：自動化可能性評価

## 11.1 評価項目

  項目           評価内容
  -------------- ------------------------------
  頻度           日次・週次・月次等の実施頻度
  手順安定性     実行ごとの手順の一致度
  入力構造化     CSV、Excel、DB等の構造化度
  アプリ連携性   API、CLI、ファイル連携の有無
  判断依存度     人間の判断が必要な割合
  例外率         通常手順から外れる頻度
  作業時間       現在の作業時間
  リスク         誤操作時の影響度

## 11.2 スコア計算

各項目を0〜100点に正規化し、重み付きで評価する。

初期重み：

  項目               重み
  ---------------- ------
  頻度                20%
  手順安定性          20%
  入力構造化          15%
  アプリ連携性        15%
  判断依存度          10%
  例外の少なさ        10%
  効果・作業時間      10%

``` text
automation_score =
    frequency_score       * 0.20
  + stability_score       * 0.20
  + structured_data_score * 0.15
  + integration_score     * 0.15
  + low_judgment_score    * 0.10
  + low_exception_score   * 0.10
  + impact_score          * 0.10
```

スコアは候補を並べるための指標であり、自動化の成功を保証するものではない。

## 11.3 評価ランク

  スコア    ランク   表示
  --------- -------- --------------------
  80〜100   A        自動化を推奨
  65〜79    B        自動化を検討
  45〜64    C        部分自動化を検討
  0〜44     D        現時点では人間主体

重大なリスクがある業務は、スコアが高くても自動実行対象から除外できるようにする。

## 11.4 削減時間の推定

``` text
monthly_manual_time =
    average_manual_duration * monthly_frequency

monthly_automation_time =
    average_automation_duration * monthly_frequency
    + monthly_human_review_time
    + monthly_maintenance_time

monthly_saving =
    monthly_manual_time - monthly_automation_time
```

推定値には、観測期間、サンプル数、ばらつき、推定の信頼度を併記する。

初期設定やワークフロー保守に必要な時間も、可能な範囲で別途表示する。

------------------------------------------------------------------------

# 12. Workflow IR：ワークフロー中間形式

## 12.1 目的

Process ModelからTrigA YAMLを直接生成しない。

一度、WorkTrace A独自のアプリケーション非依存形式であるWorkflow
IRに変換する。

これにより、将来的にTrigA以外の自動化エンジンにも対応できる。

## 12.2 Workflow IR例

``` json
{
  "ir_version": "1.0",
  "workflow": {
    "id": "draft_001",
    "name": "売上報告書作成",
    "description": "売上データを集計して報告書を保存する",
    "trigger": {
      "type": "schedule",
      "schedule": "weekly"
    },
    "nodes": [
      {
        "id": "node_001",
        "type": "file.list",
        "name": "売上ファイル検索",
        "config": {
          "directory": "CONFIG_REQUIRED",
          "pattern": "*.xlsx"
        }
      },
      {
        "id": "node_002",
        "type": "python.script",
        "name": "売上データ集計",
        "config": {
          "script": "GENERATE_REQUIRED"
        }
      },
      {
        "id": "node_003",
        "type": "notification.log",
        "name": "完了ログ",
        "config": {
          "message": "売上報告書の処理が完了しました"
        }
      }
    ],
    "edges": [
      {
        "from": "node_001",
        "to": "node_002"
      },
      {
        "from": "node_002",
        "to": "node_003"
      }
    ]
  },
  "requirements": [
    {
      "type": "user_input",
      "key": "directory",
      "description": "売上ファイルの保存フォルダ"
    },
    {
      "type": "human_review",
      "description": "集計結果と保存先の確認"
    }
  ]
}
```

この例は生成形式の説明であり、TrigAの実際のYAMLスキーマに合わせた変換・検証が必要である。

## 12.3 IRの必須要件

-   ノードIDは一意である。
-   ノード種別は定義済みカタログから選ぶ。
-   エッジの参照先が存在する。
-   循環の可否はターゲットエンジンの仕様に従う。
-   必須設定値の不足を検出する。
-   認証情報を含めない。
-   未確定情報を明示する。
-   人間による確認が必要なノードを表現できる。
-   元となったProcess Model IDを保持する。
-   生成元と生成日時を記録する。

## 12.4 TrigAへのマッピング

  Workflow IR        TrigA候補
  ------------------ ------------------
  schedule           Schedule Trigger
  file.list          List files
  file.copy          Copy
  file.move          Move
  command.exec       Command
  python.script      Python
  logic.condition    Condition
  logic.switch       Switch
  notification.log   Log
  flow.end           End

ブラウザ操作、Office操作、メール送信など、TrigAに対応ノードが存在しない機能は、未対応として表示する。存在しないノードを仮定してYAMLを出力してはならない。

## 12.5 YAML生成・登録

1.  Workflow IRを生成する。
2.  IRスキーマを検証する。
3.  TrigAのノードカタログと照合する。
4.  未対応ノード・不足設定を表示する。
5.  YAMLを生成する。
6.  TrigAのインポート仕様に基づいて検証する。
7.  ユーザーが内容を確認する。
8.  ユーザー操作でエクスポートまたは登録する。
9.  テスト実行する。
10. 承認後に有効化する。

TrigAの既存機能、トリガー、スケジュール、タイムアウト、リトライ、実行履歴を置き換えず、既存の実行基盤を利用する。

メール送信、外部登録、削除、上書き等の副作用を伴う処理は、初期状態で人間の承認を必要とする。

------------------------------------------------------------------------

# 13. AIエージェント観測（拡張機能）

## 13.1 目的

人間の操作だけでなく、AIエージェントの業務実行も同じProcess
Mining基盤で分析する。

## 13.2 イベント

-   `agent.task.started`
-   `agent.task.completed`
-   `agent.tool.started`
-   `agent.tool.completed`
-   `agent.approval.requested`
-   `agent.approval.completed`
-   `agent.error`

## 13.3 記録項目

-   エージェントID
-   セッションID
-   タスクID
-   ツール名
-   開始・終了時刻
-   成功・失敗
-   実行時間
-   人間の承認回数
-   エラー種別

プロンプト、ツール引数、ツール結果などの内容はデフォルトで記録しない。必要な場合でも明示的な許可とマスキングを必須にする。

## 13.4 対応方式

-   OpenTelemetry互換イベントの取り込み
-   JSONLインポート
-   MCPクライアント・エージェント側の明示的イベント送信
-   NAMI等のエージェント実行環境からのフック連携

人間のイベントとAIエージェントのイベントを同じ共通スキーマで扱い、`actor_type`で区別する。

------------------------------------------------------------------------

# 14. UI仕様

## 14.1 画面一覧

  画面               機能
  ------------------ -------------------------------
  ダッシュボード     記録状況・業務数・自動化候補
  操作履歴           時系列イベント表示
  業務プロセス       発見した業務の一覧
  プロセス詳細       手順・頻度・バリエーション
  自動化提案         スコア・改善案・削減時間
  ワークフロー編集   Workflow IR・ノード・接続
  分析履歴           分析実行・結果・エラー
  設定               監視・プライバシー・AI Agent CLI・保存

## 14.2 ダッシュボード

表示項目：

-   記録状態
-   本日の記録時間
-   観測イベント数
-   発見された業務数
-   自動化候補数
-   推定削減時間
-   最近発見された業務
-   最近の分析結果

数値は集計期間と対象データ件数を併記する。

## 14.3 操作履歴

-   時系列表示
-   日付範囲フィルター
-   アプリケーションフィルター
-   イベント種別フィルター
-   セッション単位の表示
-   除外・分類修正
-   イベント詳細の表示

機密属性は権限・設定に応じてマスキング表示する。

## 14.4 業務プロセス一覧

表示項目：

-   業務名
-   説明
-   検出頻度
-   平均所要時間
-   最終検出日時
-   信頼度
-   自動化スコア
-   レビュー状態

## 14.5 プロセス詳細

-   業務フロー図
-   ステップ一覧
-   遷移回数
-   平均所要時間
-   手順のバリエーション
-   検出された実行例
-   推定と観測事実の区別
-   業務名・説明の編集
-   分析対象からの除外

## 14.6 自動化提案

-   自動化スコア
-   評価内訳
-   推奨する自動化方式
-   必要な追加ノード
-   不足している情報
-   人間の判断が必要な箇所
-   月間削減時間の推定
-   推定信頼度
-   Workflow IR生成ボタン

## 14.7 記録状態

記録中・一時停止・停止を明確に表示する。

記録中はタスクトレイ等からも状態を確認できるようにする。

------------------------------------------------------------------------

# 15. Tauri内部コマンド仕様

UIからRust Coreを呼び出すコマンドは、機能単位で分割する。

## 15.1 Recorder

-   `recorder_start`
-   `recorder_pause`
-   `recorder_resume`
-   `recorder_stop`
-   `recorder_status`
-   `recorder_capabilities`

## 15.2 Settings

-   `get_settings`
-   `update_settings`
-   `get_monitor_configs`
-   `update_monitor_configs`
-   `test_monitor_capabilities`

## 15.3 Events

-   `list_events`
-   `get_event`
-   `get_event_statistics`
-   `delete_events`

ページングを必須とし、大量イベントを一度にUIへ返さない。

## 15.4 Sessions

-   `list_sessions`
-   `get_session`
-   `merge_sessions`
-   `split_session`
-   `update_session_classification`

## 15.5 Processes

-   `list_process_models`
-   `get_process_model`
-   `update_process_model`
-   `archive_process_model`
-   `analyze_processes`

## 15.6 Automation

-   `list_automation_candidates`
-   `get_automation_candidate`
-   `analyze_automation_candidate`
-   `generate_workflow_ir`
-   `validate_workflow_ir`
-   `export_triga_yaml`

## 15.7 Analysis

-   `start_analysis`
-   `get_analysis_status`
-   `cancel_analysis`
-   `list_analysis_runs`

コマンド引数・戻り値は型定義し、エラーコードを統一する。

------------------------------------------------------------------------

# 16. 設定仕様

## 16.1 設定カテゴリ

### Recorder

-   自動記録開始の有無
-   記録対象アプリ
-   除外アプリ
-   監視対象フォルダ
-   除外フォルダ
-   無操作時間
-   イベント保存間隔

### Privacy

-   ウィンドウタイトルの保存
-   パスのマスキング
-   外部AI Agent CLI利用
-   画面取得の許可
-   クリップボードイベントの許可
-   データ保持期間

### Analysis

-   分析対象期間
-   セッション区切り時間
-   類似度しきい値
-   最小繰り返し回数
-   AI分析の自動実行
-   AI Agent CLI Provider

### TrigA

-   TrigA連携の有効・無効
-   YAML出力先
-   TrigAのスキーマバージョン
-   対応ノードカタログ
-   インポート方法

## 16.2 設定保存

-   SQLiteを基本とする。
-   AIエージェントの認証情報は各エージェント側で管理し、WorkTrace Aでは保持しない。
-   設定変更時にバリデーションする。
-   不正値で監視機能が起動しないようにする。
-   デフォルト設定は最小収集とする。

新しい設定ファイルを増やす場合は、設定の正本が複数にならないようにする。

------------------------------------------------------------------------

# 17. エラー処理・信頼性

## 17.1 Recorder

-   OS監視機能の異常を検知する。
-   ファイル監視の失敗をUIへ通知する。
-   DB書き込み失敗を検知する。
-   イベント欠落件数を記録する。
-   RecorderとAnalysis Workerを独立して再起動できるようにする。

## 17.2 Analysis Worker

-   起動タイムアウト
-   処理タイムアウト
-   JSON解析エラー
-   不正スキーマ
-   異常終了
-   メモリ不足
-   キャンセル要求

分析失敗時も元のイベントデータは保持する。

## 17.3 External AI Agent CLI

-   CLI実行ファイルが見つからない
-   実行権限がない
-   非対話モードに対応していない
-   起動タイムアウト・処理タイムアウト
-   異常終了・終了コード非0
-   標準出力が空、またはサイズ上限超過
-   JSON解析エラー・スキーマ検証失敗
-   request_id / task_id不一致
-   Provider設定不備
-   AIエージェント側の認証・モデル利用エラー

エラー時は終了コードと標準エラーのマスキング済み抜粋を記録する。リトライは回数と待機時間に上限を設ける。CLIが利用不能でもRecorder、SQLite、統計ベースのProcess Miningは利用できる。

## 17.4 ログ

-   Rustのアプリケーションログ
-   Python Workerのログ
-   分析実行履歴
-   エラー履歴

ログに機密情報、APIキー、プロンプト全文、ファイル内容を出力しない。

------------------------------------------------------------------------

# 18. パフォーマンス要件

初期目標値：

  項目                        目標
  --------------------------- -------------------------------
  Recorder常駐時のCPU使用率   通常時平均1%以下を目標
  メモリ使用量                Recorder単体100MB以下を目標
  イベント保存                バッチ保存で遅延を抑制
  UI操作                      通常操作の応答500ms以内を目標
  履歴表示                    ページングで大量データに対応
  分析処理                    UIスレッドをブロックしない
  Worker停止                  Recorderに影響しない

数値は開発初期の目標であり、対象OS・PC性能・監視対象数を固定したベンチマークで検証する。

イベント数が増加しても、全イベントをメモリに保持しない。DBインデックス、ページング、集計テーブル等を利用する。

------------------------------------------------------------------------

# 19. テスト仕様

## 19.1 Unit Test

-   イベント正規化
-   プライバシーマスキング
-   イベント重複排除
-   セッション分割
-   シーケンス署名
-   類似度計算
-   DFG生成
-   スコア計算
-   Workflow IR検証
-   YAML生成

## 19.2 Integration Test

-   OSイベントからSQLite保存まで
-   ファイル監視からイベント保存まで
-   RustからPython Workerへの通信
-   Worker異常終了時の復旧
-   分析結果のDB保存
-   AI Agent CLI応答のスキーマ検証
-   Workflow IRからTrigA YAMLへの変換

## 19.3 E2E Test

次の業務をテスト用環境で実施する。

1.  Excelファイルを開く。
2.  データを編集する。
3.  ブラウザを開く。
4.  テスト用Webフォームを操作する。
5.  PDFを生成する。
6.  指定フォルダに保存する。
7.  WorkTrace Aで操作履歴を確認する。
8.  業務セッションが生成されることを確認する。
9.  同じ操作を複数回実行する。
10. 繰り返し業務として検出されることを確認する。
11. 自動化候補が生成されることを確認する。
12. Workflow IRが生成されることを確認する。

## 19.4 Privacy Test

-   除外アプリのイベントが保存されない。
-   除外フォルダのイベントが保存されない。
-   マスキング対象がDBに平文保存されない。
-   AI Agent CLIへ渡す前に入力データがマスキングされる。
-   記録停止後に新規イベントが保存されない。
-   削除要求が対象データに反映される。
-   ログに秘密情報が含まれない。

------------------------------------------------------------------------

# 20. 開発フェーズ

## Phase 1：Recorder基盤

実装内容：

-   Tauri 2プロジェクト
-   Rust Core
-   SQLite・マイグレーション
-   記録開始・停止
-   Windowsアクティブウィンドウ監視
-   プロセス情報取得
-   ファイル監視
-   イベント共通形式
-   プライバシーフィルター
-   イベント履歴UI
-   JSONLエクスポート

完了条件：

-   記録の開始・停止ができる。
-   対象アプリの切り替えが記録される。
-   指定フォルダのファイルイベントが記録される。
-   SQLiteに正規化イベントが保存される。
-   除外設定が動作する。
-   再起動後も過去の履歴を参照できる。

## Phase 2：業務プロセス発見

実装内容：

-   Python Worker
-   JSONL通信プロトコル
-   セッション推定
-   操作シーケンス生成
-   繰り返しパターン検出
-   DFG生成
-   業務プロセスDB保存
-   プロセス一覧・詳細画面

完了条件：

-   複数の操作イベントを業務セッションとして分類できる。
-   同じ操作パターンを複数回検出できる。
-   業務プロセスのフロー図を表示できる。
-   手動で業務名や分類を修正できる。

## Phase 3：AI分析・自動化評価

実装内容：

-   AI Agent CLI Adapter
-   業務名・説明の生成
-   業務カテゴリ分類
-   推定と観測の区別
-   自動化スコア
-   削減時間推定
-   自動化候補画面

完了条件：

-   業務内容を構造化JSONで取得できる。
-   不正なAIエージェント出力を拒否できる。
-   スコアの評価内訳を表示できる。
-   推定値と信頼度を表示できる。
-   ユーザーが提案を承認・却下できる。

## Phase 4：TrigA連携

実装内容：

-   Workflow IR
-   IRスキーマ検証
-   TrigAノードカタログ連携
-   ノードマッピング
-   YAML生成
-   YAMLプレビュー
-   不足設定の表示
-   エクスポート
-   テスト・承認フロー

完了条件：

-   業務モデルからWorkflow IRを生成できる。
-   未対応ノードを検出できる。
-   TrigA仕様に適合したYAMLを生成できる。
-   認証情報を含めずに出力できる。
-   人間の確認なしにワークフローを有効化しない。

## Phase 5：高度化

実装内容：

-   ブラウザ拡張
-   Office連携
-   OCR
-   業務バリエーション分析
-   属人化検出
-   ボトルネック分析
-   AIエージェント観測
-   自動化前後の効果測定
-   Linux対応の拡張

完了条件：

-   拡張イベントを共通スキーマに取り込める。
-   人間とAIの作業時間を比較できる。
-   業務手順の差異を可視化できる。
-   自動化後の実測値を記録できる。

------------------------------------------------------------------------

# 21. 受け入れ基準

最初の実用版では、次の項目をすべて満たすこと。

1.  アプリケーションを起動して記録を開始できる。
2.  記録中であることが常に確認できる。
3.  アクティブアプリの変化を取得できる。
4.  指定フォルダのファイル操作を取得できる。
5.  イベントがSQLiteに保存される。
6.  除外設定とマスキングが動作する。
7.  操作履歴を時系列で確認できる。
8.  操作イベントから業務セッションを推定できる。
9.  繰り返し操作パターンを検出できる。
10. 業務プロセスをフロー図で表示できる。
11. AIエージェントが業務名・説明を構造化形式で提案できる。
12. 自動化可能性を評価できる。
13. Workflow IRを生成できる。
14. TrigA向けYAMLを検証・出力できる。
15. ユーザーの承認なしに外部への副作用を伴う処理を実行しない。
16. 分析Workerが停止してもRecorderが継続できる。

------------------------------------------------------------------------

# 22. 将来拡張

## 22.1 チーム単位の業務分析

複数ユーザーのイベントを、同意と適切なアクセス制御のもとで集計する。

-   チーム共通業務の発見
-   担当者間の手順差異
-   業務の属人化
-   標準プロセスの提案
-   チーム単位の自動化効果

個人の操作履歴を無条件に共有する設計にはしない。個人情報を除いた集計結果とアクセス権限を基本にする。

## 22.2 AIエージェントとの連携

-   NAMI等からJSONLイベントを受信
-   MCPツール実行履歴の分析
-   AIエージェントの失敗・再試行分析
-   人間の介入が必要な工程の検出
-   AIと人間の役割分担の最適化

## 22.3 自動改善ループ

``` text
業務観測
   |
   v
プロセス発見
   |
   v
自動化提案
   |
   v
TrigAで自動化
   |
   v
実行結果の観測
   |
   v
効果測定
   |
   v
改善提案
   |
   +-------> 次の改善へ
```

自動化後も実行結果を観測し、失敗や例外が多い場合はワークフローの改善候補を生成する。

------------------------------------------------------------------------

# 23. 実装時の重要な制約・注意事項

1.  Recorder、Process Miner、Automation Advisorを分離する。
2.  OS固有の監視コードを共通処理に混在させない。
3.  イベント共通スキーマにバージョンを付ける。
4.  SQLiteをデータの正本とする。
5.  Python Workerの障害をRecorderへ波及させない。
6.  AIエージェントの推定と観測事実を明確に分ける。
7.  AIエージェント出力をそのまま実行しない。
8.  TrigAの既存機能を再実装せず、既存の実行基盤を利用する。
9.  TrigAの実際のYAMLスキーマ・ノード仕様を確認してから変換処理を実装する。
10. 認証情報や機密情報をイベントログ・分析ログに保存しない。
11. 常時キーロギングや常時画面キャプチャを標準機能にしない。
12. 監視機能の利用可能性をOSごとに表示する。
13. イベントの欠落・重複を考慮する。
14. 大量イベントを一度にUIへ返さない。
15. 自動化の効果は推定値と実測値を区別する。
16. ワークフロー生成後は必ず検証・レビュー・テストを行う。

------------------------------------------------------------------------

# 24. 最初の実装タスク一覧

実装は以下の順番で進める。

    No. タスク                            成果物
  ----- --------------------------------- ------------------
      1 Tauri 2プロジェクト作成           起動可能なアプリ
      2 Rustモジュール構成                Core基盤
      3 SQLite接続・マイグレーション      DB基盤
      4 イベント共通型定義                Event Model
      5 記録制御                          Recorder API
      6 Windowsアクティブウィンドウ監視   App Monitor
      7 ファイル監視                      File Monitor
      8 Privacy Filter                    マスキング・除外
      9 Event Pipeline                    バッチ保存
     10 操作履歴UI                        Timeline
     11 JSONLエクスポート                 Exporter
     12 Python Worker                     分析実行基盤
     13 Session Manager                   セッション分類
     14 Pattern Detector                  繰り返し検出
     15 Process Miner                     DFG・業務モデル
     16 Process UI                        業務フロー表示
     17 AI Agent CLI Adapter              AI分析
     18 Automation Scorer                 自動化評価
     19 Workflow IR                       中間形式
     20 TrigA YAML Exporter               YAML出力

各タスクは、実装・単体テスト・統合テストを完了してから次に進む。

------------------------------------------------------------------------

# 25. 最終的なシステム像

WorkTrace Aは、単にPC操作を記録するアプリではない。

人間とAIエージェントの業務を観測し、実際の業務プロセスを発見し、改善すべき箇所を提案するシステムである。

最終的には次の役割分担を実現する。

  システム                 役割
  ------------------------ --------------------------------------------------
  WorkTrace A              業務を観測・発見・分析する
  AI Analyzer              業務を理解し改善方法を提案する
  TrigA                    発見した業務をワークフローとして自動化・実行する
  NAMI等のAIエージェント   必要に応じて業務の実行や分析を支援する

**WorkTrace Aが業務を発見し、AIが改善方法を考え、TrigAが実行する。**

この連携を基本方針として、各機能を段階的に実装する。
