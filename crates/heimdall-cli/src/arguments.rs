use clap::{Parser, Subcommand};
use std::path::PathBuf;
#[derive(Parser)]
pub(crate) struct Cli {
    #[arg(long, default_value = ".", global = true)]
    pub(crate) repo: PathBuf,
    #[command(subcommand)]
    pub(crate) command: Action,
}
#[derive(Subcommand)]
pub(crate) enum Action {
    BenchmarkExportReview {
        #[arg(long)]
        dataset: PathBuf,
        #[arg(long)]
        output: PathBuf,
    },
    BenchmarkCompareReview {
        #[arg(long)]
        reference: PathBuf,
        #[arg(long)]
        review: PathBuf,
    },
    BenchmarkRun {
        #[arg(long)]
        dataset: PathBuf,
        #[arg(long)]
        reviewer_dir: PathBuf,
        #[arg(long)]
        heimdall: PathBuf,
        #[arg(long, default_value = "heimdall-eval:local")]
        image: String,
        #[arg(long, default_value_t = 1024, value_parser = clap::value_parser!(u32).range(256..=65536))]
        memory_mib: u32,
    },
    BenchmarkPrepareEvaluation {
        #[arg(long)]
        run: PathBuf,
        #[arg(long)]
        reference: PathBuf,
        #[arg(long)]
        dataset: Option<PathBuf>,
    },
    CandidateContext {
        #[arg(long)]
        module: String,
        #[arg(long, value_parser = ["signal", "similar", "same-name"])]
        kind: String,
        #[arg(long)]
        index: usize,
        #[arg(long)]
        snapshot: String,
        #[arg(long)]
        cache_dir: Option<PathBuf>,
        #[arg(long, conflicts_with = "cache_dir")]
        staged: bool,
        #[arg(long, requires = "staged")]
        profile: Option<String>,
    },
    Evaluate {
        #[arg(long)]
        input: PathBuf,
    },
    DecisionsCandidates {
        #[arg(long)]
        module: String,
        #[arg(long, default_value_t = 3)]
        limit: usize,
    },
    DecisionsPreview {
        #[arg(long)]
        input: PathBuf,
    },
    DecisionsRun {
        #[arg(long)]
        input: PathBuf,
        #[arg(long)]
        confirm: String,
    },
    ReviewPackage {
        #[arg(long)]
        audit: PathBuf,
        #[arg(long)]
        module: String,
    },
    ReviewMerge {
        #[arg(long, required = true)]
        result: Vec<PathBuf>,
        #[arg(long)]
        package: Vec<PathBuf>,
    },
    GradleGraph {
        #[arg(long)]
        offline: bool,
    },
    MarkReviewed {
        #[arg(long)]
        module: String,
        #[arg(long)]
        snapshot: String,
        #[arg(long)]
        reviewer: String,
        #[arg(long, required = true)]
        file: Vec<String>,
        #[arg(long)]
        cache_dir: Option<PathBuf>,
    },
    Audit {
        #[arg(long)]
        profile: Option<String>,
        #[arg(long, default_value_t = 20)]
        limit: usize,
        #[arg(long)]
        cache_dir: Option<PathBuf>,
        #[arg(long)]
        module: Option<String>,
        #[arg(long, default_value_t = 0)]
        offset: usize,
        #[arg(long)]
        gradle_graph: Option<PathBuf>,
        #[arg(long)]
        component_query: Option<String>,
        #[arg(long, value_parser = ["component", "screen", "root", "preview"])]
        component_kind: Option<String>,
        #[arg(long, conflicts_with = "gradle_graph")]
        commit: Option<String>,
        #[arg(long, conflicts_with_all = ["commit", "gradle_graph"])]
        staged: bool,
    },
    Prepare {
        #[arg(long, default_value_t = 8)]
        limit: usize,
        #[arg(long)]
        profile: Option<String>,
        #[arg(long)]
        staged_snapshot: bool,
    },
    Find {
        query: String,
        #[arg(long, default_value_t = 12)]
        limit: usize,
    },
    Inspect {
        path: String,
        #[arg(long, default_value_t = 1)]
        line: usize,
        #[arg(long, default_value_t = 40)]
        lines: usize,
    },
}
