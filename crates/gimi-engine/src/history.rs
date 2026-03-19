use gimi_core::{ExecutionRecord, ExecutionStatus, GimiError, Result, StageResult};
use sqlx::sqlite::{SqliteConnectOptions, SqlitePool, SqlitePoolOptions};
use std::path::Path;
use std::str::FromStr;

/// Persistent execution history backed by SQLite.
pub struct HistoryStore {
    pool: SqlitePool,
}

impl HistoryStore {
    /// Open (or create) the history database at the given path.
    pub async fn open(db_path: &Path) -> Result<Self> {
        // Ensure parent directory exists
        if let Some(parent) = db_path.parent() {
            std::fs::create_dir_all(parent)?;
        }

        let url = format!("sqlite:{}?mode=rwc", db_path.display());
        let options = SqliteConnectOptions::from_str(&url)
            .map_err(|e| GimiError::Database { source: e })?
            .create_if_missing(true);

        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(options)
            .await
            .map_err(|e| GimiError::Database { source: e })?;

        let store = Self { pool };
        store.migrate().await?;
        Ok(store)
    }

    /// Run database migrations.
    async fn migrate(&self) -> Result<()> {
        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS executions (
                run_id TEXT PRIMARY KEY,
                pipeline_name TEXT NOT NULL,
                status TEXT NOT NULL,
                started_at TEXT NOT NULL,
                finished_at TEXT,
                trigger_info TEXT,
                environment TEXT,
                stages_json TEXT NOT NULL
            )
            "#,
        )
        .execute(&self.pool)
        .await
        .map_err(|e| GimiError::Database { source: e })?;

        Ok(())
    }

    /// Save an execution record.
    pub async fn save_run(&self, record: &ExecutionRecord) -> Result<()> {
        let stages_json = serde_json::to_string(&record.stages)
            .map_err(|e| GimiError::Database {
                source: sqlx::Error::Protocol(e.to_string()),
            })?;

        sqlx::query(
            r#"
            INSERT OR REPLACE INTO executions
                (run_id, pipeline_name, status, started_at, finished_at, trigger_info, environment, stages_json)
            VALUES (?, ?, ?, ?, ?, ?, ?, ?)
            "#,
        )
        .bind(&record.run_id)
        .bind(&record.pipeline_name)
        .bind(record.status.to_string())
        .bind(record.started_at.to_rfc3339())
        .bind(record.finished_at.map(|t| t.to_rfc3339()))
        .bind(&record.trigger)
        .bind(&record.environment)
        .bind(&stages_json)
        .execute(&self.pool)
        .await
        .map_err(|e| GimiError::Database { source: e })?;

        Ok(())
    }

    /// Get recent execution records, ordered by most recent first.
    pub async fn get_recent(&self, limit: usize) -> Result<Vec<ExecutionRecord>> {
        let rows = sqlx::query_as::<_, ExecutionRow>(
            r#"
            SELECT run_id, pipeline_name, status, started_at, finished_at,
                   trigger_info, environment, stages_json
            FROM executions
            ORDER BY started_at DESC
            LIMIT ?
            "#,
        )
        .bind(limit as i64)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| GimiError::Database { source: e })?;

        rows.into_iter().map(|r| r.into_record()).collect()
    }

    /// Get a specific execution by run ID.
    pub async fn get_run(&self, run_id: &str) -> Result<ExecutionRecord> {
        let row = sqlx::query_as::<_, ExecutionRow>(
            r#"
            SELECT run_id, pipeline_name, status, started_at, finished_at,
                   trigger_info, environment, stages_json
            FROM executions
            WHERE run_id = ?
            "#,
        )
        .bind(run_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| GimiError::Database { source: e })?;

        match row {
            Some(r) => r.into_record(),
            None => Err(GimiError::RunNotFound {
                run_id: run_id.to_string(),
            }),
        }
    }

    /// Get the most recent execution record.
    pub async fn get_last(&self) -> Result<ExecutionRecord> {
        let records = self.get_recent(1).await?;
        records.into_iter().next().ok_or_else(|| GimiError::RunNotFound {
            run_id: "(last)".to_string(),
        })
    }
}

/// Internal row type for SQLite query mapping.
#[derive(sqlx::FromRow)]
struct ExecutionRow {
    run_id: String,
    pipeline_name: String,
    status: String,
    started_at: String,
    finished_at: Option<String>,
    trigger_info: Option<String>,
    environment: Option<String>,
    stages_json: String,
}

impl ExecutionRow {
    fn into_record(self) -> Result<ExecutionRecord> {
        let status = parse_status(&self.status);
        let started_at = chrono::DateTime::parse_from_rfc3339(&self.started_at)
            .map(|dt| dt.with_timezone(&chrono::Utc))
            .unwrap_or_else(|_| chrono::Utc::now());

        let finished_at = self.finished_at.and_then(|s| {
            chrono::DateTime::parse_from_rfc3339(&s)
                .map(|dt| dt.with_timezone(&chrono::Utc))
                .ok()
        });

        let stages: Vec<StageResult> =
            serde_json::from_str(&self.stages_json).unwrap_or_default();

        Ok(ExecutionRecord {
            run_id: self.run_id,
            pipeline_name: self.pipeline_name,
            status,
            started_at,
            finished_at,
            stages,
            trigger: self.trigger_info,
            environment: self.environment,
        })
    }
}

fn parse_status(s: &str) -> ExecutionStatus {
    match s {
        "pending" => ExecutionStatus::Pending,
        "running" => ExecutionStatus::Running,
        "passed" => ExecutionStatus::Passed,
        "failed" => ExecutionStatus::Failed,
        "skipped" => ExecutionStatus::Skipped,
        "cancelled" => ExecutionStatus::Cancelled,
        _ => ExecutionStatus::Failed,
    }
}
