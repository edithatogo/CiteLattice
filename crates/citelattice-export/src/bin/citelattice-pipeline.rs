//! Unified offline end-to-end pipeline CLI for `CiteLattice`.
use std::collections::BTreeMap;
use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use citelattice_analysis::conceptual::analyze_conceptual;
use citelattice_analysis::cross_domain::analyze_cross_domain;
use citelattice_analysis::descriptive::analyze_corpus;
use citelattice_analysis::indices::analyze_extended_citations;
use citelattice_export::bundle::{FullBundleInput, write_full_research_bundle_transactional};
use citelattice_ingest::ExportApproval;
use citelattice_ingest::corpus::{
    CorpusLimits, IngestedCorpus, parse_csl_json, parse_searchright_jsonl,
    parse_searchright_pybibx_json,
};
use citelattice_ingest::formats::{parse_bibtex, parse_ris, parse_wos_tagged};
use citelattice_network::centrality::UndirectedEdge;
use citelattice_network::cooccurrence::{SimilarityMetric, build_cooccurrence};
use citelattice_visualize::scenes::{
    build_network_scene, build_rpys_scene, build_thematic_map_scene,
};
use clap::{Parser, Subcommand, ValueEnum};

#[derive(Debug, Clone, Copy, ValueEnum)]
enum InputFormat {
    Csl,
    Searchright,
    PybibxNeutral,
    Bibtex,
    Ris,
    Wos,
}

#[derive(Parser)]
#[command(
    name = "citelattice-pipeline",
    version,
    about = "Offline end-to-end scientometric pipeline (ingest -> analyze -> network -> visualize -> export)"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Run the full offline pipeline and write a transactional research bundle.
    RunAll {
        /// Path to the input bibliographic corpus file.
        #[arg(long)]
        input: PathBuf,
        /// Input corpus format.
        #[arg(long, value_enum)]
        format: InputFormat,
        /// Destination directory for the transactional research bundle.
        #[arg(long)]
        output: PathBuf,
        /// Explicit caller declaration allowing derived export.
        #[arg(long)]
        allow_export: bool,
        /// Explicit reference year for citation age / m-index calculations.
        #[arg(long, default_value_t = 2026)]
        reference_year: i32,
        /// Number of deterministic NMF topics to extract.
        #[arg(long, default_value_t = 5)]
        topics: usize,
    },
    /// Parse an input corpus and emit unified JSON to stdout.
    Ingest {
        /// Path to the input bibliographic corpus file.
        #[arg(long)]
        input: PathBuf,
        /// Input corpus format.
        #[arg(long, value_enum)]
        format: InputFormat,
    },
}

fn load_corpus(path: &PathBuf, format: InputFormat) -> Result<IngestedCorpus, String> {
    let bytes = fs::read(path).map_err(|_| "failed to read input file".to_owned())?;
    let limits = CorpusLimits::default();
    match format {
        InputFormat::Csl => parse_csl_json(&bytes, limits),
        InputFormat::PybibxNeutral => parse_searchright_pybibx_json(&bytes, limits),
        InputFormat::Searchright => parse_searchright_jsonl(Cursor::new(&bytes), limits),
        InputFormat::Bibtex => parse_bibtex(&bytes, limits),
        InputFormat::Ris => parse_ris(&bytes, limits),
        InputFormat::Wos => parse_wos_tagged(&bytes, limits),
    }
    .map_err(|e| e.to_string())
}

fn execute_run_all(
    input_path: &PathBuf,
    format: InputFormat,
    output: &Path,
    allow_export: bool,
    reference_year: i32,
    topics: usize,
) -> Result<(), String> {
    let approval = if allow_export {
        ExportApproval::Allowed
    } else {
        ExportApproval::Denied
    };
    let corpus = load_corpus(input_path, format)?;
    let profile = analyze_corpus(&corpus.records);
    let citations = analyze_extended_citations(
        &corpus.records,
        reference_year,
        &BTreeMap::new(),
        &BTreeMap::new(),
        &[],
    );
    let conceptual = analyze_conceptual(&corpus.records, topics, 100, &[]);
    let cross_domain = analyze_cross_domain(&corpus.records);

    let author_lists: Vec<Vec<String>> = corpus.records.iter().map(|r| r.authors.clone()).collect();
    let coauth = build_cooccurrence(
        "coauthorship",
        &author_lists,
        SimilarityMetric::RawCount,
        1,
        1_000_000,
    )
    .map_err(|e| e.to_string())?;
    let nodes: Vec<String> = coauth.nodes.into_iter().map(|n| n.id).collect();
    let edges: Vec<UndirectedEdge> = coauth
        .edges
        .into_iter()
        .map(|e| UndirectedEdge {
            a: e.a,
            b: e.b,
            weight: e.weight,
        })
        .collect();

    let mut scenes = Vec::new();
    if let Ok(s) = build_rpys_scene(&citations.rpys, approval) {
        scenes.push(("RPYS Spectroscopy".to_owned(), s));
    }
    if let Ok(s) = build_thematic_map_scene(&conceptual.thematic_map, approval) {
        scenes.push(("Callon Thematic Map".to_owned(), s));
    }
    if let Ok(s) = build_network_scene(&nodes, &edges, approval) {
        scenes.push(("Co-authorship Network".to_owned(), s));
    }

    let bundle = FullBundleInput {
        source_format: corpus.format,
        input_sha256: corpus.input_sha256,
        reference_year,
        profile,
        citations,
        conceptual,
        cross_domain,
        network_nodes: nodes,
        network_edges: edges,
        scenes,
    };
    let receipt = write_full_research_bundle_transactional(&bundle, output, approval)
        .map_err(|e| e.to_string())?;
    println!(
        "{}",
        serde_json::to_string_pretty(&receipt).map_err(|_| "manifest encode error".to_owned())?
    );
    Ok(())
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let res = match cli.command {
        Command::Ingest { input, format } => load_corpus(&input, format).and_then(|c| {
            serde_json::to_string_pretty(&c)
                .map(|j| println!("{j}"))
                .map_err(|_| "json encode error".to_owned())
        }),
        Command::RunAll {
            input,
            format,
            output,
            allow_export,
            reference_year,
            topics,
        } => execute_run_all(
            &input,
            format,
            &output,
            allow_export,
            reference_year,
            topics,
        ),
    };
    match res {
        Ok(()) => ExitCode::SUCCESS,
        Err(msg) => {
            eprintln!("citelattice-pipeline: {msg}");
            ExitCode::FAILURE
        }
    }
}
