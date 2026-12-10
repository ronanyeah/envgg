use crate::{
    EnvLine, add_secret_to_keyring, delete_secret_from_keyring, export_secrets, fill_env_file,
    get_env_var_names_from_file, get_secret_from_keyring, is_valid_env_var_name,
    list_secret_labels, read_env_file,
};
use anyhow::Context;
use clap::{Args, Parser, Subcommand, ValueEnum};
use std::collections::HashMap;
use std::io::{self, IsTerminal, Read, Write};
use std::path::PathBuf;
use std::process::{Command, ExitCode};
use std::str::FromStr;

/// Opens the GUI manager, for builds that include one
pub type OpenGui = fn() -> anyhow::Result<()>;

#[derive(Parser)]
#[command(
    name = "envgg",
    version,
    about,
    args_conflicts_with_subcommands = true,
    subcommand_negates_reqs = true,
    arg_required_else_help = true,
    after_help = "Examples:
  envgg -- npm start                            # .env
  envgg development -- npm start                # .env.development
  envgg p -- tsx src/index.ts                   # .env.production
  envgg --env-file .my-unique-env -- npm start  # a specific env file
  envgg -l MY_SECRET -- npm build               # a secret from the keyring (no .env file)
  envgg -l DB_URL=PROD_DB_URL -- npm build      # a keyring secret under another name
  envgg run p -- tsx src/index.ts               # same as without `run`

Exit codes when running a command:
  its own    the command ran
  125        envgg failed before running it
  126        the command was found but could not be run
  127        the command was not found"
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Cmd>,

    #[command(flatten)]
    run: RunArgs,
}

#[derive(Args)]
struct RunArgs {
    /// Environment to load from .env.<ENV>, also as d, s, p, t or l [default: .env]
    env: Option<Env>,

    /// Load this env file instead of .env or .env.<ENV>
    #[arg(long, value_name = "FILE", conflicts_with = "env")]
    env_file: Option<PathBuf>,

    /// Load a secret from the keyring instead of a .env file (repeatable)
    #[arg(
        short,
        long,
        value_name = "NAME[=SECRET]",
        conflicts_with_all = ["env", "env_file"]
    )]
    load: Vec<LoadSpec>,

    /// Command and arguments to run (after `--`)
    #[arg(last = true, required = true)]
    cmd: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct LoadSpec {
    key: String,
    secret: String,
}

impl FromStr for LoadSpec {
    type Err = anyhow::Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let (key, secret) = match s.split_once('=') {
            Some((key, secret)) => (key, secret),
            None => (s, s),
        };
        anyhow::ensure!(
            is_valid_env_var_name(key),
            "'{key}' is not a valid name, use UPPER_SNAKE_CASE"
        );
        anyhow::ensure!(
            is_valid_env_var_name(secret),
            "'{secret}' is not a valid secret name, use UPPER_SNAKE_CASE"
        );
        Ok(Self {
            key: key.to_string(),
            secret: secret.to_string(),
        })
    }
}

#[derive(Args)]
struct FillArgs {
    /// Environment to fill .env.<ENV>, also as d, s, p, t or l [default: .env]
    env: Option<Env>,

    /// Fill this env file instead of .env or .env.<ENV>
    #[arg(long, value_name = "FILE", conflicts_with = "env")]
    env_file: Option<PathBuf>,
}

#[derive(Subcommand)]
enum Cmd {
    /// Run a command with the variables from a .env file (same as omitting `run`)
    Run(RunArgs),

    /// List the secrets stored in the `envgg` namespace of the system keyring
    Secrets,

    /// Add or update a secret (the value is prompted for, or read from stdin if piped)
    Set {
        /// Secret name, in UPPER_SNAKE_CASE
        name: String,
    },

    /// Delete a secret
    Delete {
        /// Name of the secret to delete
        name: String,

        /// Delete without asking for confirmation
        #[arg(short, long)]
        yes: bool,
    },

    /// Replace every `KEY` and `KEY=envgg:NAME` line in a .env file with its plaintext value from the keyring
    Fill(FillArgs),

    /// Open the GUI manager
    Gui,

    /// Print the variable names used by the .env files in the current folder
    Vars,

    /// Write all secrets as plaintext to a file
    Export {
        /// File to write
        #[arg(default_value = ".env.bak")]
        file: PathBuf,

        /// Overwrite the file if it already exists
        #[arg(short, long)]
        force: bool,
    },

    /// Print this CLI's help as Markdown, used to generate docs/CLI.md
    #[command(hide = true)]
    MarkdownHelp,
}

#[derive(Clone, Copy, ValueEnum)]
enum Env {
    #[value(alias = "d")]
    Development,
    #[value(alias = "s")]
    Staging,
    #[value(alias = "p")]
    Production,
    #[value(alias = "t")]
    Test,
    #[value(alias = "l")]
    Local,
}

impl Env {
    fn file(self) -> PathBuf {
        PathBuf::from(match self {
            Env::Development => ".env.development",
            Env::Staging => ".env.staging",
            Env::Production => ".env.production",
            Env::Test => ".env.test",
            Env::Local => ".env.local",
        })
    }
}

/// The command itself couldn't be started
#[derive(Debug)]
struct SpawnError(io::Error);

impl std::fmt::Display for SpawnError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(&self.0, f)
    }
}

impl std::error::Error for SpawnError {}

// Same convention as env(1) and timeout(1)
fn exit_code(error: &anyhow::Error, runs_command: bool) -> u8 {
    match error.downcast_ref::<SpawnError>() {
        Some(SpawnError(e)) if e.kind() == io::ErrorKind::NotFound => 127,
        Some(_) => 126,
        None if runs_command => 125,
        None => 1,
    }
}

/// Parses the command line and runs it. `open` is the GUI manager, or `None`
/// for a build without one.
pub fn run(open: Option<OpenGui>) -> ExitCode {
    let Cli { command, run } = Cli::parse();
    let runs_command = matches!(command, None | Some(Cmd::Run(_)));

    match dispatch(command, run, open) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Error: {error:?}");
            ExitCode::from(exit_code(&error, runs_command))
        }
    }
}

fn dispatch(command: Option<Cmd>, run_args: RunArgs, open: Option<OpenGui>) -> anyhow::Result<()> {
    match command {
        None => run_command(run_args),
        Some(Cmd::Run(args)) => run_command(args),
        Some(Cmd::Secrets) => {
            for label in list_secret_labels().context("failed to list secrets")? {
                println!("{label}");
            }
            Ok(())
        }
        Some(Cmd::Set { name }) => set_secret(&name),
        Some(Cmd::Delete { name, yes }) => delete_secret(&name, yes),
        Some(Cmd::Fill(FillArgs { env, env_file })) => {
            let path = existing_env_path(env_file, env)?;
            let count = fill_env_file(&path)?;
            println!("Filled {count} secret(s) in {}", path.display());
            Ok(())
        }
        Some(Cmd::Gui) => match open {
            Some(open) => open(),
            None => anyhow::bail!(
                "this build has no GUI manager, install the full `envgg` package to use `gui`"
            ),
        },
        Some(Cmd::Vars) => {
            print_vars();
            Ok(())
        }
        Some(Cmd::Export { file, force }) => {
            let count = export_secrets(&file, force)?;
            println!("Exported {count} secret(s) to {}", file.display());
            Ok(())
        }
        Some(Cmd::MarkdownHelp) => {
            let options = clap_markdown::MarkdownOptions::new()
                .title("envgg".to_string())
                .show_footer(false);
            print!("{}", clap_markdown::help_markdown_custom::<Cli>(&options));
            Ok(())
        }
    }
}

fn run_command(
    RunArgs {
        env,
        env_file,
        load,
        cmd,
    }: RunArgs,
) -> anyhow::Result<()> {
    let (program, args) = cmd
        .split_first()
        .context("no command specified, expected: envgg [ENV] -- <CMD>...")?;

    let env_vars = if !load.is_empty() {
        process_load_specs(load)?
    } else {
        let env_path = existing_env_path(env_file, env)?;
        process_env_file(&env_path)?
    };

    let mut command = Command::new(program);
    command.args(args).envs(env_vars);
    exec(command, program)
}

fn existing_env_path(env_file: Option<PathBuf>, env: Option<Env>) -> anyhow::Result<PathBuf> {
    let env_path = match (env_file, env) {
        (Some(path), _) => path,
        (None, Some(env)) => env.file(),
        (None, None) => PathBuf::from(".env"),
    };
    anyhow::ensure!(
        env_path.exists(),
        "env file '{}' not found",
        env_path.display()
    );
    Ok(env_path)
}

// Replaces this process, so signals and exit codes are the command's own
#[cfg(unix)]
fn exec(mut command: Command, program: &str) -> anyhow::Result<()> {
    use std::os::unix::process::CommandExt;
    // Only returns if the command couldn't be started
    Err(spawn_failure(program, command.exec()))
}

// No exec on this platform, so wait and pass the exit code through
#[cfg(not(unix))]
fn exec(mut command: Command, program: &str) -> anyhow::Result<()> {
    let status = command.status().map_err(|e| spawn_failure(program, e))?;
    std::process::exit(status.code().unwrap_or(1))
}

fn spawn_failure(program: &str, error: io::Error) -> anyhow::Error {
    anyhow::Error::new(SpawnError(error)).context(format!("failed to run '{program}'"))
}

// The value is never an argument, so it stays out of shell history and `ps`
fn set_secret(name: &str) -> anyhow::Result<()> {
    anyhow::ensure!(
        is_valid_env_var_name(name),
        "'{name}' is not a valid name, use UPPER_SNAKE_CASE"
    );

    let value = if io::stdin().is_terminal() {
        rpassword::prompt_password(format!("Value for {name}: "))?
    } else {
        let mut input = String::new();
        io::stdin().read_to_string(&mut input)?;
        // Piping adds one trailing newline that isn't part of the value
        let value = input.strip_suffix('\n').unwrap_or(&input);
        value.strip_suffix('\r').unwrap_or(value).to_string()
    };
    anyhow::ensure!(!value.is_empty(), "empty value, nothing stored");

    add_secret_to_keyring(name, &value).with_context(|| format!("failed to store '{name}'"))?;
    println!("Stored '{name}'");
    Ok(())
}

fn delete_secret(name: &str, yes: bool) -> anyhow::Result<()> {
    if !yes {
        anyhow::ensure!(
            io::stdin().is_terminal(),
            "not a terminal, pass --yes to delete without confirmation"
        );
        eprint!("Delete '{name}'? [y/N] ");
        io::stderr().flush()?;
        let mut answer = String::new();
        io::stdin().read_line(&mut answer)?;
        if !matches!(answer.trim(), "y" | "Y" | "yes") {
            println!("Aborted");
            return Ok(());
        }
    }

    delete_secret_from_keyring(name).with_context(|| format!("failed to delete '{name}'"))?;
    println!("Deleted '{name}'");
    Ok(())
}

fn print_vars() {
    let env_files: Vec<PathBuf> = [".env"]
        .map(PathBuf::from)
        .into_iter()
        .chain(Env::value_variants().iter().map(|env| env.file()))
        .filter(|path| path.exists())
        .collect();

    if env_files.is_empty() {
        println!("No .env files found in current directory");
        return;
    }

    println!("{} .env file(s) found", env_files.len());
    for path in env_files {
        let Some(name) = path.file_name().and_then(|f| f.to_str()) else {
            continue;
        };
        match get_env_var_names_from_file(&path) {
            Ok(var_names) if var_names.is_empty() => println!("\n{name}: No variables"),
            Ok(var_names) => {
                println!("\n{name}:");
                for var_name in var_names {
                    println!("{var_name}");
                }
            }
            Err(e) => eprintln!("Error reading {name}: {e}"),
        }
    }
}

// If duplicate labels exist, the last entry will take precedence
fn process_env_file(path: &PathBuf) -> anyhow::Result<Vec<(String, String)>> {
    let lines =
        read_env_file(path).with_context(|| format!("failed to read {}", path.display()))?;

    let env_map = lines
        .into_iter()
        .filter_map(|line| match line {
            EnvLine::Comment => None,
            EnvLine::Direct { key, value } => Some(Ok((key, value))),
            EnvLine::Alias { key, keyring_key } => Some(load_secret(key, &keyring_key)),
            EnvLine::Lookup { key } => {
                let secret_name = key.clone();
                Some(load_secret(key, &secret_name))
            }
        })
        .collect::<anyhow::Result<HashMap<_, _>>>()?;

    Ok(env_map.into_iter().collect())
}

// If duplicate keys exist, the last entry will take precedence
fn process_load_specs(specs: Vec<LoadSpec>) -> anyhow::Result<Vec<(String, String)>> {
    let env_map = specs
        .into_iter()
        .map(|spec| load_secret(spec.key, &spec.secret))
        .collect::<anyhow::Result<HashMap<_, _>>>()?;

    Ok(env_map.into_iter().collect())
}

fn load_secret(key: String, secret_name: &str) -> anyhow::Result<(String, String)> {
    let value = get_secret_from_keyring(secret_name)
        .with_context(|| format!("failed to load secret '{secret_name}' for '{key}'"))?;
    Ok((key, value))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(key: &str, secret: &str) -> LoadSpec {
        LoadSpec {
            key: key.to_string(),
            secret: secret.to_string(),
        }
    }

    #[test]
    fn load_single_and_aliased_secrets() {
        let cli = Cli::try_parse_from([
            "envgg",
            "-l",
            "MY_SECRET",
            "--load",
            "DB_URL=PROD_DB_URL",
            "--",
            "npm",
            "build",
        ])
        .unwrap();

        assert!(cli.command.is_none());
        assert_eq!(
            cli.run.load,
            vec![spec("MY_SECRET", "MY_SECRET"), spec("DB_URL", "PROD_DB_URL")]
        );
        assert_eq!(cli.run.cmd, vec!["npm", "build"]);
    }

    #[test]
    fn load_works_with_run_subcommand() {
        let cli = Cli::try_parse_from(["envgg", "run", "-l", "API_KEY", "--", "echo"]).unwrap();

        match cli.command {
            Some(Cmd::Run(args)) => {
                assert_eq!(args.load, vec![spec("API_KEY", "API_KEY")]);
                assert_eq!(args.cmd, vec!["echo"]);
            }
            _ => panic!("expected Run subcommand"),
        }
    }

    #[test]
    fn load_conflicts_with_env_and_env_file() {
        assert!(Cli::try_parse_from(["envgg", "p", "-l", "MY_SECRET", "--", "npm"]).is_err());
        assert!(Cli::try_parse_from(["envgg", "-l", "MY_SECRET", "l", "--", "npm"]).is_err());
        assert!(
            Cli::try_parse_from([
                "envgg",
                "--env-file",
                ".env",
                "-l",
                "MY_SECRET",
                "--",
                "npm"
            ])
            .is_err()
        );
    }

    #[test]
    fn load_rejects_invalid_specs() {
        for bad in [
            "",
            "lowercase",
            "1BAD",
            "GOOD=bad",
            "bad=GOOD",
            "=GOOD",
            "GOOD=",
            "A=B=C",
            "DB_URL=envgg:PROD_DB_URL",
        ] {
            assert!(
                bad.parse::<LoadSpec>().is_err(),
                "expected '{bad}' to be rejected"
            );
        }
    }
}
