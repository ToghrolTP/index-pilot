use std::path::PathBuf;

use chrono::Utc;
use index_pilot_core::CoreConfig;
use index_pilot_core::ai::AiAdvisor;
use index_pilot_core::db::DbClient;
use index_pilot_core::models::{
    AnalysisResult, BenchmarkReport, Lang, SchemaContext, SeedStats, SuggestedIndex,
};
use index_pilot_core::report::render_markdown_report;
use index_pilot_core::validator::Validator;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender};

#[derive(Debug)]
pub enum WorkerCmd {
    ConnectAndRefresh,
    Analyze {
        sql: String,
        lang: Lang,
    },
    ApplyAndBenchmark {
        sql: String,
        indexes: Vec<SuggestedIndex>,
        optimized_query: Option<String>,
    },
    RollbackIndexes,
    SeedDatabase,
    ExportReport {
        analysis: Box<AnalysisResult>,
        benchmark: Option<Box<BenchmarkReport>>,
        lang: Lang,
    },
}

#[derive(Debug)]
pub enum WorkerEvent {
    DbStatus { connected: bool, detail: String },
    LlmStatus(String),
    SchemaLoaded(SchemaContext),
    AnalysisReady(Box<AnalysisResult>),
    BenchmarkReady(Box<BenchmarkReport>),
    RollbackDone(Vec<String>),
    SeedDone(SeedStats),
    ReportExported(PathBuf),
    Error(String),
}

async fn ensure_connected(
    db: &mut Option<DbClient>,
    database_url: &str,
    evt_tx: &UnboundedSender<WorkerEvent>,
) -> bool {
    if db.is_some() {
        return true;
    }
    match DbClient::connect(database_url).await {
        Ok(client) => {
            *db = Some(client);
            let _ = evt_tx.send(WorkerEvent::DbStatus {
                connected: true,
                detail: "Connected".into(),
            });
            true
        }
        Err(err) => {
            let _ = evt_tx.send(WorkerEvent::DbStatus {
                connected: false,
                detail: "Disconnected".into(),
            });
            let _ = evt_tx.send(WorkerEvent::Error(format!("DB connection failed: {err}")));
            false
        }
    }
}

async fn refresh_schema(client: &DbClient, evt_tx: &UnboundedSender<WorkerEvent>) {
    if let Ok(schema) = client.extract_schema().await {
        let _ = evt_tx.send(WorkerEvent::SchemaLoaded(schema));
    }
}

/// Runs Postgres and LLM requests in the background so the TUI stays responsive.
pub fn spawn_worker(
    config: CoreConfig,
    mut cmd_rx: UnboundedReceiver<WorkerCmd>,
    evt_tx: UnboundedSender<WorkerEvent>,
) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let advisor = match AiAdvisor::from_config(&config) {
            Ok(a) => {
                let _ = evt_tx.send(WorkerEvent::LlmStatus(a.provider_status_label()));
                Some(a)
            }
            Err(err) => {
                let _ = evt_tx.send(WorkerEvent::LlmStatus("misconfigured".into()));
                let _ = evt_tx.send(WorkerEvent::Error(err.to_string()));
                None
            }
        };

        let mut db: Option<DbClient> = None;

        while let Some(cmd) = cmd_rx.recv().await {
            match cmd {
                WorkerCmd::ConnectAndRefresh => {
                    if !ensure_connected(&mut db, &config.database_url, &evt_tx).await {
                        continue;
                    }
                    if let Some(client) = &db {
                        match client.extract_schema().await {
                            Ok(schema) => {
                                let _ = evt_tx.send(WorkerEvent::SchemaLoaded(schema));
                            }
                            Err(err) => {
                                let _ = evt_tx.send(WorkerEvent::Error(format!(
                                    "Schema refresh failed: {err}"
                                )));
                            }
                        }
                    }
                }

                WorkerCmd::Analyze { sql, lang } => {
                    let (Some(client), Some(ai)) = (&db, &advisor) else {
                        let _ = evt_tx.send(WorkerEvent::Error(
                            "Database or AI advisor is not ready.".into(),
                        ));
                        continue;
                    };

                    let schema = match client.extract_schema().await {
                        Ok(s) => {
                            let _ = evt_tx.send(WorkerEvent::SchemaLoaded(s.clone()));
                            s
                        }
                        Err(err) => {
                            let _ = evt_tx.send(WorkerEvent::Error(err.to_string()));
                            continue;
                        }
                    };
                    let baseline = match client.explain_analyze(&sql).await {
                        Ok(plan) => plan,
                        Err(err) => {
                            let _ = evt_tx.send(WorkerEvent::Error(err.to_string()));
                            continue;
                        }
                    };

                    match ai.analyze(&sql, &schema, &baseline, lang).await {
                        Ok(rec) => {
                            let _ = evt_tx.send(WorkerEvent::LlmStatus(rec.provider_used.clone()));
                            let _ =
                                evt_tx.send(WorkerEvent::AnalysisReady(Box::new(AnalysisResult {
                                    query: sql,
                                    baseline,
                                    recommendation: rec,
                                })));
                        }
                        Err(err) => {
                            let _ = evt_tx.send(WorkerEvent::Error(err.to_string()));
                        }
                    }
                }

                WorkerCmd::ApplyAndBenchmark {
                    sql,
                    indexes,
                    optimized_query,
                } => {
                    let Some(client) = &db else {
                        let _ = evt_tx.send(WorkerEvent::Error("Database not connected".into()));
                        continue;
                    };
                    match Validator::new(client.clone())
                        .apply_and_benchmark(&sql, &indexes, optimized_query.as_deref())
                        .await
                    {
                        Ok(report) => {
                            let _ = evt_tx.send(WorkerEvent::BenchmarkReady(Box::new(report)));
                            refresh_schema(client, &evt_tx).await;
                        }
                        Err(err) => {
                            let _ = evt_tx.send(WorkerEvent::Error(err.to_string()));
                        }
                    }
                }

                WorkerCmd::RollbackIndexes => {
                    let Some(client) = &db else {
                        let _ = evt_tx.send(WorkerEvent::Error("Database not connected".into()));
                        continue;
                    };
                    match Validator::new(client.clone())
                        .rollback_optimizer_indexes()
                        .await
                    {
                        Ok(dropped) => {
                            let _ = evt_tx.send(WorkerEvent::RollbackDone(dropped));
                            refresh_schema(client, &evt_tx).await;
                        }
                        Err(err) => {
                            let _ = evt_tx.send(WorkerEvent::Error(err.to_string()));
                        }
                    }
                }

                WorkerCmd::SeedDatabase => {
                    if !ensure_connected(&mut db, &config.database_url, &evt_tx).await {
                        continue;
                    }
                    if let Some(client) = &db {
                        match client.seed_ecommerce_data().await {
                            Ok(stats) => {
                                let _ = evt_tx.send(WorkerEvent::SeedDone(stats));
                                refresh_schema(client, &evt_tx).await;
                            }
                            Err(err) => {
                                let _ = evt_tx
                                    .send(WorkerEvent::Error(format!("Seeding failed: {err}")));
                            }
                        }
                    }
                }

                WorkerCmd::ExportReport {
                    analysis,
                    benchmark,
                    lang,
                } => {
                    let effective = if lang == Lang::Fa && analysis.recommendation.lang != Lang::Fa
                    {
                        match (&db, &advisor) {
                            (Some(client), Some(ai)) => {
                                let schema = client.extract_schema().await.unwrap_or_default();
                                match ai
                                    .analyze(&analysis.query, &schema, &analysis.baseline, Lang::Fa)
                                    .await
                                {
                                    Ok(rec) => AnalysisResult {
                                        query: analysis.query,
                                        baseline: analysis.baseline,
                                        recommendation: rec,
                                    },
                                    Err(err) => {
                                        let _ = evt_tx.send(WorkerEvent::Error(format!(
                                            "Persian summary failed: {err}"
                                        )));
                                        continue;
                                    }
                                }
                            }
                            _ => {
                                let _ = evt_tx.send(WorkerEvent::Error(
                                    "DB/AI unavailable for Persian export".into(),
                                ));
                                continue;
                            }
                        }
                    } else {
                        *analysis
                    };

                    let markdown = render_markdown_report(&effective, benchmark.as_deref(), lang);
                    let path = PathBuf::from("reports").join(format!(
                        "index-pilot-{}-{}.md",
                        Utc::now().format("%Y%m%d-%H%M%S"),
                        lang.as_code()
                    ));
                    if let Err(err) = tokio::fs::create_dir_all("reports").await {
                        let _ = evt_tx
                            .send(WorkerEvent::Error(format!("mkdir reports/ failed: {err}")));
                        continue;
                    }
                    match tokio::fs::write(&path, markdown).await {
                        Ok(()) => {
                            let _ = evt_tx.send(WorkerEvent::ReportExported(path));
                        }
                        Err(err) => {
                            let _ = evt_tx.send(WorkerEvent::Error(format!("Write failed: {err}")));
                        }
                    }
                }
            }
        }
    })
}
