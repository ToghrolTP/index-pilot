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

/// Commands dispatched from the TUI event loop to the async background worker.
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

/// Events streamed back from the async background worker to the TUI.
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

/// Spawn the background worker task owning Postgres and LLM clients.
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
                let _ = evt_tx.send(WorkerEvent::LlmStatus("misconfigured".to_string()));
                let _ = evt_tx.send(WorkerEvent::Error(err.to_string()));
                None
            }
        };

        let mut db: Option<DbClient> = None;

        while let Some(cmd) = cmd_rx.recv().await {
            match cmd {
                WorkerCmd::ConnectAndRefresh => {
                    if db.is_none() {
                        match DbClient::connect(&config.database_url).await {
                            Ok(client) => {
                                let _ = evt_tx.send(WorkerEvent::DbStatus {
                                    connected: true,
                                    detail: "Connected".to_string(),
                                });
                                db = Some(client);
                            }
                            Err(err) => {
                                let _ = evt_tx.send(WorkerEvent::DbStatus {
                                    connected: false,
                                    detail: "Disconnected".to_string(),
                                });
                                let _ = evt_tx.send(WorkerEvent::Error(format!(
                                    "DB connection failed: {err}"
                                )));
                                continue;
                            }
                        }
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
                    let Some(client) = &db else {
                        let _ = evt_tx.send(WorkerEvent::Error(
                            "Database not connected. Start PostgreSQL and restart or press 's'."
                                .to_string(),
                        ));
                        continue;
                    };
                    let Some(ai) = &advisor else {
                        let _ = evt_tx
                            .send(WorkerEvent::Error("AI advisor not configured".to_string()));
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
                        Ok(recommendation) => {
                            let _ = evt_tx
                                .send(WorkerEvent::LlmStatus(recommendation.provider_used.clone()));
                            let _ =
                                evt_tx.send(WorkerEvent::AnalysisReady(Box::new(AnalysisResult {
                                    query: sql,
                                    baseline,
                                    recommendation,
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
                        let _ =
                            evt_tx.send(WorkerEvent::Error("Database not connected".to_string()));
                        continue;
                    };
                    let validator = Validator::new(client.clone());
                    match validator
                        .apply_and_benchmark(&sql, &indexes, optimized_query.as_deref())
                        .await
                    {
                        Ok(report) => {
                            let _ = evt_tx.send(WorkerEvent::BenchmarkReady(Box::new(report)));
                            if let Ok(schema) = client.extract_schema().await {
                                let _ = evt_tx.send(WorkerEvent::SchemaLoaded(schema));
                            }
                        }
                        Err(err) => {
                            let _ = evt_tx.send(WorkerEvent::Error(err.to_string()));
                        }
                    }
                }

                WorkerCmd::RollbackIndexes => {
                    let Some(client) = &db else {
                        let _ =
                            evt_tx.send(WorkerEvent::Error("Database not connected".to_string()));
                        continue;
                    };
                    let validator = Validator::new(client.clone());
                    match validator.rollback_optimizer_indexes().await {
                        Ok(dropped) => {
                            let _ = evt_tx.send(WorkerEvent::RollbackDone(dropped));
                            if let Ok(schema) = client.extract_schema().await {
                                let _ = evt_tx.send(WorkerEvent::SchemaLoaded(schema));
                            }
                        }
                        Err(err) => {
                            let _ = evt_tx.send(WorkerEvent::Error(err.to_string()));
                        }
                    }
                }

                WorkerCmd::SeedDatabase => {
                    if db.is_none() {
                        match DbClient::connect(&config.database_url).await {
                            Ok(client) => {
                                let _ = evt_tx.send(WorkerEvent::DbStatus {
                                    connected: true,
                                    detail: "Connected".to_string(),
                                });
                                db = Some(client);
                            }
                            Err(err) => {
                                let _ = evt_tx.send(WorkerEvent::Error(format!(
                                    "DB connection failed: {err}"
                                )));
                                continue;
                            }
                        }
                    }

                    if let Some(client) = &db {
                        match client.seed_ecommerce_data().await {
                            Ok(stats) => {
                                let _ = evt_tx.send(WorkerEvent::SeedDone(stats));
                                if let Ok(schema) = client.extract_schema().await {
                                    let _ = evt_tx.send(WorkerEvent::SchemaLoaded(schema));
                                }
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
                    let effective_analysis = if lang == Lang::Fa
                        && analysis.recommendation.lang != Lang::Fa
                    {
                        match (&db, &advisor) {
                            (Some(client), Some(ai)) => {
                                let schema = client.extract_schema().await.unwrap_or_default();
                                match ai
                                    .analyze(&analysis.query, &schema, &analysis.baseline, Lang::Fa)
                                    .await
                                {
                                    Ok(fa_rec) => AnalysisResult {
                                        query: analysis.query.clone(),
                                        baseline: analysis.baseline.clone(),
                                        recommendation: fa_rec,
                                    },
                                    Err(err) => {
                                        let _ = evt_tx.send(WorkerEvent::Error(format!(
                                            "Persian AI translation failed: {err}"
                                        )));
                                        continue;
                                    }
                                }
                            }
                            _ => {
                                let _ = evt_tx.send(WorkerEvent::Error(
                                    "DB/AI unavailable for Persian export".to_string(),
                                ));
                                continue;
                            }
                        }
                    } else {
                        *analysis
                    };

                    let markdown =
                        render_markdown_report(&effective_analysis, benchmark.as_deref(), lang);

                    let dir = PathBuf::from("reports");
                    if let Err(err) = tokio::fs::create_dir_all(&dir).await {
                        let _ = evt_tx.send(WorkerEvent::Error(format!(
                            "Failed to create reports/: {err}"
                        )));
                        continue;
                    }

                    let filename = format!(
                        "index-pilot-{}-{}.md",
                        Utc::now().format("%Y%m%d-%H%M%S"),
                        lang.as_code()
                    );
                    let path = dir.join(filename);
                    match tokio::fs::write(&path, markdown).await {
                        Ok(()) => {
                            let _ = evt_tx.send(WorkerEvent::ReportExported(path));
                        }
                        Err(err) => {
                            let _ = evt_tx
                                .send(WorkerEvent::Error(format!("Failed to write report: {err}")));
                        }
                    }
                }
            }
        }
    })
}
