use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;

use anstream::{eprintln, println};
use clap::{Parser, Subcommand};
use rotenfels_core::kernel;
use rotenfels_core::kernel::syntax::Level;
use rotenfels_core::report::DiagnosticReport;
use rotenfels_core::{Dialect, Options, Severity, Sources, Style};

#[derive(Parser)]
#[command(
    name = "rotenfels",
    version,
    about = "Check, run, prove and compile Esterel programs"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Parse a program and report every problem found
    Check {
        /// The Esterel source files. Their modules form one program, as with
        /// `esterel a.strl b.strl`
        #[arg(required = true)]
        files: Vec<PathBuf>,

        /// The Esterel dialect the files are written in
        #[arg(long, default_value = Dialect::V5.name(), value_parser = parse_dialect)]
        dialect: Dialect,

        /// Fail if there are warnings
        #[arg(long)]
        deny_warnings: bool,

        /// `text` for people, `json` for other programs. JSON goes to standard
        /// output
        #[arg(long, value_enum, default_value_t = Format::Text)]
        format: Format,
    },
    /// Show a kernel term at both levels: compact, with the lecture's
    /// abbreviations, and expanded to the kernel
    Kernel {
        /// A file with one kernel term. Esterel files follow in milestone M2
        #[arg(required_unless_present = "term")]
        file: Option<PathBuf>,

        /// The term itself, instead of a file
        #[arg(long, conflicts_with = "file")]
        term: Option<String>,

        /// Show each step of the expansion, one definition at a time
        #[arg(long)]
        steps: bool,

        /// Write the operators in ASCII: `:>` `^` `>>` `=>` `.`
        #[arg(long)]
        ascii: bool,

        /// Which terms to accept: `compact` allows the abbreviations,
        /// `kernel` does not
        #[arg(long, value_enum, default_value_t = KernelLevel::Compact)]
        level: KernelLevel,
    },
    /// Explain a diagnostic code such as E0101, or list all codes
    Explain {
        /// The code to explain
        code: Option<String>,
    },
}

#[derive(Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
enum KernelLevel {
    Compact,
    Kernel,
}

#[derive(Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
enum Format {
    Text,
    Json,
}

/// The program had problems.
const EXIT_PROBLEMS: u8 = 1;
/// The command could not run at all. Matches clap's own usage-error code.
const EXIT_FAILURE: u8 = 2;

fn main() -> ExitCode {
    match Cli::parse().command {
        Command::Check {
            files,
            dialect,
            deny_warnings,
            format,
        } => check(&files, dialect, deny_warnings, format),
        Command::Kernel {
            file,
            term,
            steps,
            ascii,
            level,
        } => kernel(file, term, steps, ascii, level),
        Command::Explain { code } => explain(code.as_deref()),
    }
}

fn parse_dialect(name: &str) -> Result<Dialect, String> {
    Dialect::from_name(name).ok_or_else(|| {
        let names: Vec<&str> = Dialect::ALL.iter().map(|d| d.name()).collect();
        format!("unknown dialect; known: {}", names.join(", "))
    })
}

fn check(files: &[PathBuf], dialect: Dialect, deny_warnings: bool, format: Format) -> ExitCode {
    let mut sources: Option<Sources> = None;
    for file in files {
        let text = match fs::read_to_string(file) {
            Ok(text) => text,
            Err(error) => {
                eprintln!("error: cannot read {}: {error}", file.display());
                return ExitCode::from(EXIT_FAILURE);
            }
        };
        let name = file.display().to_string();
        match &mut sources {
            Some(sources) => {
                sources.add(name, &text);
            }
            None => sources = Some(Sources::new(name, text)),
        }
    }
    let Some(sources) = sources else {
        eprintln!("error: no file given");
        return ExitCode::from(EXIT_FAILURE);
    };

    let analysis = rotenfels_core::analyze_files(sources, &Options { dialect });
    let count = |severity| {
        analysis
            .diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.severity == severity)
            .count()
    };
    let (errors, warnings) = (count(Severity::Error), count(Severity::Warning));

    match format {
        Format::Text => {
            for diagnostic in &analysis.diagnostics {
                eprintln!(
                    "{}\n",
                    diagnostic.render_in(&analysis.sources, Style::Colored)
                );
            }
            if errors + warnings > 0 {
                eprintln!("{errors} error(s), {warnings} warning(s)");
            }
        }
        Format::Json => {
            let report = serde_json::json!({
                "files": files.iter().map(|file| file.display().to_string()).collect::<Vec<_>>(),
                "diagnostics": DiagnosticReport::all(&analysis.diagnostics, &analysis.sources),
            });
            println!("{report:#}");
        }
    }

    if errors > 0 || (deny_warnings && warnings > 0) {
        ExitCode::from(EXIT_PROBLEMS)
    } else {
        ExitCode::SUCCESS
    }
}

fn kernel(
    file: Option<PathBuf>,
    term: Option<String>,
    steps: bool,
    ascii: bool,
    level: KernelLevel,
) -> ExitCode {
    let (name, text) = match (file, term) {
        (_, Some(term)) => ("<term>".to_owned(), term),
        (Some(file), None) => {
            if file
                .extension()
                .is_some_and(|extension| extension == "strl")
            {
                eprintln!(
                    "error: expanding Esterel to the kernel comes in milestone M2; \
                     for now, give a kernel term in a file or with --term"
                );
                return ExitCode::from(EXIT_FAILURE);
            }
            match fs::read_to_string(&file) {
                Ok(text) => (file.display().to_string(), text),
                Err(error) => {
                    eprintln!("error: cannot read {}: {error}", file.display());
                    return ExitCode::from(EXIT_FAILURE);
                }
            }
        }
        (None, None) => unreachable!("clap requires a file or --term"),
    };
    let level = match level {
        KernelLevel::Compact => Level::Compact,
        KernelLevel::Kernel => Level::Kernel,
    };

    let read = kernel::syntax::read(&name, &text, level);
    for diagnostic in &read.diagnostics {
        eprintln!("{}\n", diagnostic.render_in(&read.sources, Style::Colored));
    }
    let Some(term) = read.term else {
        return ExitCode::from(EXIT_PROBLEMS);
    };

    let write = |term: &kernel::Compact| {
        if ascii {
            term.ascii().to_string()
        } else {
            term.to_string()
        }
    };
    let expansion = term.expansion();
    println!("compact  {}", write(&term));
    if steps {
        for step in &expansion[1..expansion.len().saturating_sub(1)] {
            println!("       →  {}", write(step));
        }
    }
    let kernel = expansion.last().unwrap_or(&term);
    println!("kernel   {}", write(kernel));
    ExitCode::SUCCESS
}

fn explain(code: Option<&str>) -> ExitCode {
    let Some(code) = code else {
        for explanation in rotenfels_core::explanations() {
            println!("{}  {}", explanation.code, explanation.summary);
        }
        return ExitCode::SUCCESS;
    };
    match rotenfels_core::explain(code) {
        Some(explanation) => {
            println!("{}: {}\n", explanation.code, explanation.summary);
            println!("{}", explanation.text.trim_end());
            ExitCode::SUCCESS
        }
        None => {
            eprintln!(
                "error: `{code}` is not a diagnostic code; run `rotenfels explain` for the list"
            );
            ExitCode::from(EXIT_FAILURE)
        }
    }
}
