// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The hand-rolled CLI surface: no clap, no suggestions crate — the
//! parser is exact, tested, and boring. The grammar:
//!
//!   zyclanium [COMMAND] [FLAGS] [ARGS]
//!
//! Commands: sig, --check-update, doctor, status, attach, detach,
//! show-process <PID>, show-cgroup <ID>, list-available-cgroups,
//! help [TOPIC]/-h/--help, -V/--version. No command = the default run
//! (the stat table, or the interactive viewport on a terminal).
//!
//! Flags are global and ride any position around the command (the
//! family spelling: `zyclanium status --print-json`):
//!   -v/--verbose, --realtime <1..30>, --depth <1..6>,
//!   --no-color, --force-color <rgb256|oklab|legacy>,
//!   --reset-terminal, --print-json, --expect-b3 <64-hex> (sig only),
//!   --theme-colors <name>, --theme-framework <name>
//!
//! One command per invocation; a second word is a usage error.
//!
//! Unknown anything = usage error, exit 2, with a message that
//! names the token and the near-miss if one exists.

use crate::error::{Error, Result};

/// The parsed command line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cli {
    /// The subcommand (None = the default run).
    pub command: Option<Command>,
    /// -v/--verbose
    pub verbose: bool,
    /// --realtime seconds (default 1, range 1..=30).
    pub realtime: u64,
    /// --depth (default 6, range 1..=6).
    pub depth: u8,
    /// --no-color
    pub no_color: bool,
    /// --force-color was given explicitly (beats NO_COLOR).
    pub color_forced: bool,
    /// --force-color mode (default oklab).
    pub color_mode: ColorMode,
    /// --reset-terminal
    pub reset_terminal: bool,
    /// --print-json
    pub print_json: bool,
    /// --expect-b3: the published release hash the sig command's D3
    /// row compares the running image against (lowercase hex).
    pub expect_b3: Option<String>,
    /// --theme-colors (default spaceship).
    pub theme_colors: String,
    /// --theme-framework (default deepsea).
    pub theme_framework: String,
    /// -h/--help/help was present (short-circuits everything).
    pub help_requested: bool,
    /// The help door's topic: `help status` and `status -h` both name
    /// the status block. None = the whole reference.
    pub help_topic: Option<String>,
    /// -V/--version was present (short-circuits everything).
    pub version_requested: bool,
}

/// The subcommand surface.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// `sig` — the provenance report.
    Sig,
    /// `--check-update`
    CheckUpdate,
    /// `doctor`
    Doctor,
    /// `status`
    Status,
    /// `attach` (root)
    Attach,
    /// `detach` (root)
    Detach,
    /// `show-process <PID>`
    ShowProcess { pid: u32 },
    /// `show-cgroup <CGROUP_ID>`
    ShowCgroup { cgroup_id: u64 },
    /// `list-available-cgroups`
    ListAvailableCgroups,
}

/// The color pipeline mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ColorMode {
    /// 256-color palette
    Rgb256,
    /// oklab perceptual blending (the default)
    #[default]
    Oklab,
    /// 16-color legacy
    Legacy,
}

/// The legal theme-color names (8, the owner's locked set; the
/// brand mark `oQs` opens it - the lowercase law's capital-Q
/// exception, by the owner's brand law).
pub const THEME_COLORS: [&str; 8] = [
    "oQs",
    "nightrunner",
    "neon-purple",
    "cyberneon",
    "netrunner",
    "caffee",
    "deepsea",
    "mono",
];

/// The legal theme-framework names (4, the owner's locked set).
pub const THEME_FRAMEWORKS: [&str; 4] = ["oQs", "spaceship", "focus", "cyberblade"];

/// The words `help <topic>` and `<topic> -h` accept (the reference's
/// per-command doors). The default run has no word of its own, so it
/// rides the whole reference.
pub const HELP_TOPICS: [&str; 9] = [
    "attach",
    "detach",
    "status",
    "doctor",
    "sig",
    "show-process",
    "show-cgroup",
    "list-available-cgroups",
    "--check-update",
];

impl Default for Cli {
    fn default() -> Self {
        Self {
            command: None,
            verbose: false,
            realtime: 1,
            depth: 6,
            no_color: false,
            color_forced: false,
            color_mode: ColorMode::default(),
            reset_terminal: false,
            print_json: false,
            expect_b3: None,
            theme_colors: "oQs".to_string(),
            theme_framework: "oQs".to_string(),
            help_requested: false,
            help_topic: None,
            version_requested: false,
        }
    }
}

impl Cli {
    /// Parse argv (argv[1..]). Every error is a usage error that
    /// names itself.
    pub fn parse<I, S>(args: I) -> Result<Self>
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        let mut cli = Self::default();
        let args: Vec<String> = args.into_iter().map(Into::into).collect();

        // help/version short-circuit before flag validation: -h,
        // --help, help work with any other tokens present (the
        // universal convention). A command word riding along names
        // the door's topic (`help status`, `status -h`).
        if args
            .iter()
            .any(|a| a == "-h" || a == "--help" || a == "help")
        {
            cli.command = None;
            cli.help_requested = true;
            cli.help_topic = args
                .iter()
                .find(|a| HELP_TOPICS.contains(&a.as_str()))
                .cloned();
            return Ok(cli);
        }
        if args.iter().any(|a| a == "-V" || a == "--version") {
            cli.command = None;
            cli.version_requested = true;
            return Ok(cli);
        }

        // Global flags ride any position (before or after the command
        // - the family's `zyclanium status --print-json` spelling).
        // A flag that takes a value consumes TWO tokens; the loop
        // advances past them explicitly. A word that is not a flag
        // is the command (once) or the command's own positional.
        let mut idx = 0;
        while idx < args.len() {
            let token = args[idx].clone();
            let value_of = |flag: &str, idx: usize| -> Result<(String, usize)> {
                let next = idx + 1;
                if next >= args.len() {
                    return Err(Error::usage(format!("{flag}: missing value")));
                }
                Ok((args[next].clone(), next))
            };
            match token.as_str() {
                "-v" | "--verbose" => cli.verbose = true,
                "--no-color" => cli.no_color = true,
                "--reset-terminal" => cli.reset_terminal = true,
                "--print-json" => cli.print_json = true,
                "--expect-b3" => {
                    let (value, next) = value_of("--expect-b3", idx)?;
                    idx = next;
                    let lower = value.to_ascii_lowercase();
                    if lower.len() != 64 || !lower.bytes().all(|b| b.is_ascii_hexdigit()) {
                        return Err(Error::usage(
                            "--expect-b3: the value is not a 64-hex-digit BLAKE3 digest",
                        ));
                    }
                    cli.expect_b3 = Some(lower);
                }
                "--realtime" => {
                    let (value, next) = value_of("--realtime", idx)?;
                    cli.realtime = crate::util::parse_bounded(&value, "--realtime", 1, 30)
                        .map_err(Error::usage)?;
                    idx = next;
                }
                "--depth" => {
                    let (value, next) = value_of("--depth", idx)?;
                    cli.depth = crate::util::parse_bounded(&value, "--depth", 1, 6)
                        .map_err(Error::usage)? as u8;
                    idx = next;
                }
                "--force-color" => {
                    let (value, next) = value_of("--force-color", idx)?;
                    idx = next;
                    cli.color_mode = match value.as_str() {
                        "rgb256" => ColorMode::Rgb256,
                        "oklab" => ColorMode::Oklab,
                        "legacy" => ColorMode::Legacy,
                        other => {
                            return Err(Error::usage(format!(
                                "--force-color: '{other}' is not one of rgb256|oklab|legacy"
                            )));
                        }
                    };
                    cli.color_forced = true;
                }
                "--theme-colors" => {
                    let (value, next) = value_of("--theme-colors", idx)?;
                    idx = next;
                    if !THEME_COLORS.contains(&value.as_str()) {
                        return Err(Error::usage(format!(
                            "--theme-colors: '{value}' is not one of {}",
                            THEME_COLORS.join("|")
                        )));
                    }
                    cli.theme_colors = value;
                }
                "--theme-framework" => {
                    let (value, next) = value_of("--theme-framework", idx)?;
                    idx = next;
                    if !THEME_FRAMEWORKS.contains(&value.as_str()) {
                        return Err(Error::usage(format!(
                            "--theme-framework: '{value}' is not one of {}",
                            THEME_FRAMEWORKS.join("|")
                        )));
                    }
                    cli.theme_framework = value;
                }
                "--check-update" => {
                    ensure_no_command(&cli)?;
                    cli.command = Some(Command::CheckUpdate);
                }
                _ => {
                    if cli.command.is_some() {
                        let extra = args[idx..].join(" ");
                        return Err(Error::usage(format!(
                            "unexpected extra argument(s): {extra}"
                        )));
                    }
                    let (command, positional) = command_from(&token, args.get(idx + 1))?;
                    cli.command = Some(command);
                    idx += positional;
                }
            }
            idx += 1;
        }

        if cli.expect_b3.is_some() && cli.command != Some(Command::Sig) {
            return Err(Error::usage("--expect-b3 rides the sig command"));
        }

        Ok(cli)
    }
}

/// Resolve one command word with its optional positional (the PID of
/// show-process, the id of show-cgroup). Returns the command and how
/// many tokens AFTER the word it consumed.
fn command_from(token: &str, next: Option<&String>) -> Result<(Command, usize)> {
    let command = match token {
        "sig" => Command::Sig,
        "doctor" => Command::Doctor,
        "status" => Command::Status,
        "attach" => Command::Attach,
        "detach" => Command::Detach,
        "show-process" => {
            let pid = next.ok_or_else(|| Error::usage("show-process: missing PID argument"))?;
            let pid = pid
                .parse::<u32>()
                .map_err(|_| Error::usage(format!("show-process: '{pid}' is not a PID")))?;
            Command::ShowProcess { pid }
        }
        "show-cgroup" => {
            let id = next.ok_or_else(|| Error::usage("show-cgroup: missing CGROUP_ID argument"))?;
            let id = id
                .parse::<u64>()
                .map_err(|_| Error::usage(format!("show-cgroup: '{id}' is not a cgroup id")))?;
            Command::ShowCgroup { cgroup_id: id }
        }
        "list-available-cgroups" => Command::ListAvailableCgroups,
        other => {
            return Err(Error::usage(format!(
                "unknown command '{other}'{}",
                near_miss(other)
            )));
        }
    };
    let positional = usize::from(matches!(
        command,
        Command::ShowProcess { .. } | Command::ShowCgroup { .. }
    ));
    Ok((command, positional))
}

fn ensure_no_command(cli: &Cli) -> Result<()> {
    if cli.command.is_some() {
        return Err(Error::usage("only one command per invocation"));
    }
    Ok(())
}

/// The near-miss helper: names the closest command/flag when one is
/// close enough to be helpful (edit distance <= 2 on the command
/// set, hand-rolled — no suggestions crate).
fn near_miss(token: &str) -> String {
    let candidates = [
        "sig",
        "doctor",
        "status",
        "attach",
        "detach",
        "show-process",
        "show-cgroup",
        "list-available-cgroups",
        "--check-update",
    ];
    for candidate in candidates {
        if edit_distance(token, candidate) <= 2 {
            return format!(", did you mean '{candidate}'?");
        }
    }
    String::new()
}

/// Levenshtein distance, the classic DP, lowercase-compare.
fn edit_distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.to_lowercase().chars().collect();
    let b: Vec<char> = b.to_lowercase().chars().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    let mut curr = vec![0usize; b.len() + 1];
    for (i, ca) in a.iter().enumerate() {
        curr[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            curr[j + 1] = (prev[j + 1] + 1)
                .min(curr[j] + 1)
                .min(prev[j] + (*ca != *cb) as usize);
        }
        core::mem::swap(&mut prev, &mut curr);
    }
    prev[b.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_the_locked_set() {
        let cli = Cli::parse(Vec::<String>::new()).unwrap();
        assert_eq!(cli.realtime, 1);
        assert_eq!(cli.depth, 6);
        assert_eq!(cli.theme_colors, "oQs");
        assert_eq!(cli.theme_framework, "oQs");
        assert_eq!(cli.color_mode, ColorMode::Oklab);
        assert!(cli.command.is_none());
    }

    #[test]
    fn flags_parse_in_order() {
        let cli = Cli::parse(["--verbose", "--realtime", "5", "--depth", "3"]).unwrap();
        assert!(cli.verbose);
        assert_eq!(cli.realtime, 5);
        assert_eq!(cli.depth, 3);
    }

    #[test]
    fn realtime_bounds_enforced() {
        let e = Cli::parse(["--realtime", "31"]).unwrap_err();
        assert_eq!(e.exit_code(), 2);
        assert!(e.message().contains("out of range"));
        assert!(Cli::parse(["--realtime", "0"]).is_err());
        assert!(Cli::parse(["--realtime", "30"]).is_ok());
    }

    #[test]
    fn depth_bounds_enforced() {
        assert!(Cli::parse(["--depth", "6"]).is_ok());
        assert!(Cli::parse(["--depth", "7"]).is_err());
        assert!(Cli::parse(["--depth", "0"]).is_err());
    }

    #[test]
    fn force_color_modes() {
        assert_eq!(
            Cli::parse(["--force-color", "rgb256"]).unwrap().color_mode,
            ColorMode::Rgb256
        );
        assert_eq!(
            Cli::parse(["--force-color", "legacy"]).unwrap().color_mode,
            ColorMode::Legacy
        );
        assert!(Cli::parse(["--force-color", "nope"]).is_err());
    }

    #[test]
    fn theme_names_validated() {
        assert!(Cli::parse(["--theme-colors", "caffee"]).is_ok());
        assert!(Cli::parse(["--theme-colors", "coffee"]).is_err());
        assert!(Cli::parse(["--theme-colors", "oQs"]).is_ok());
        assert!(Cli::parse(["--theme-colors", "oqs"]).is_err());
        assert!(Cli::parse(["--theme-framework", "oQs"]).is_ok());
        assert!(Cli::parse(["--theme-framework", "focus"]).is_ok());
        assert!(Cli::parse(["--theme-framework", "cyberblade"]).is_ok());
        // The retired set refuses (the old names are gone).
        assert!(Cli::parse(["--theme-framework", "deepsea"]).is_err());
        assert!(Cli::parse(["--theme-framework", "sci-fi"]).is_err());
        assert!(Cli::parse(["--theme-framework", "boring"]).is_err());
    }

    #[test]
    fn commands_parse() {
        assert_eq!(
            Cli::parse(["doctor"]).unwrap().command,
            Some(Command::Doctor)
        );
        assert_eq!(Cli::parse(["sig"]).unwrap().command, Some(Command::Sig));
        assert_eq!(
            Cli::parse(["status"]).unwrap().command,
            Some(Command::Status)
        );
        assert_eq!(
            Cli::parse(["attach"]).unwrap().command,
            Some(Command::Attach)
        );
        assert_eq!(
            Cli::parse(["detach"]).unwrap().command,
            Some(Command::Detach)
        );
        assert_eq!(
            Cli::parse(["show-process", "42"]).unwrap().command,
            Some(Command::ShowProcess { pid: 42 })
        );
        assert_eq!(
            Cli::parse(["show-cgroup", "1234"]).unwrap().command,
            Some(Command::ShowCgroup { cgroup_id: 1234 })
        );
        assert_eq!(
            Cli::parse(["list-available-cgroups"]).unwrap().command,
            Some(Command::ListAvailableCgroups)
        );
        assert_eq!(
            Cli::parse(["--check-update"]).unwrap().command,
            Some(Command::CheckUpdate)
        );
    }

    #[test]
    fn flags_may_ride_commands() {
        let cli = Cli::parse(["-v", "--print-json", "status"]).unwrap();
        assert!(cli.verbose && cli.print_json);
        assert_eq!(cli.command, Some(Command::Status));
    }

    #[test]
    fn missing_values_and_args_are_usage_errors() {
        assert!(Cli::parse(["--realtime"]).is_err());
        assert!(Cli::parse(["show-process"]).is_err());
        assert!(Cli::parse(["show-cgroup"]).is_err());
        assert!(Cli::parse(["show-process", "notanumber"]).is_err());
    }

    #[test]
    fn unknown_command_named_with_near_miss() {
        let e = Cli::parse(["docter"]).unwrap_err();
        assert!(
            e.message().contains("did you mean 'doctor'"),
            "{}",
            e.message()
        );
        let e2 = Cli::parse(["zzzzzzzz"]).unwrap_err();
        assert!(e2.message().starts_with("unknown command"));
    }

    #[test]
    fn help_and_version_short_circuit() {
        let cli = Cli::parse(["-h"]).unwrap();
        assert!(cli.help_requested);
        let cli = Cli::parse(["--help", "--realtime", "garbage"]).unwrap();
        assert!(cli.help_requested);
        let cli = Cli::parse(["-V"]).unwrap();
        assert!(cli.version_requested);
        let cli = Cli::parse(["help"]).unwrap();
        assert!(cli.help_requested);
    }

    #[test]
    fn extra_arguments_rejected() {
        assert!(Cli::parse(["doctor", "extra"]).is_err());
        assert!(Cli::parse(["show-process", "1", "2"]).is_err());
        assert!(
            Cli::parse(["status", "doctor"]).is_err(),
            "one command only"
        );
        assert!(
            Cli::parse(["doctor", "--bogus"]).is_err(),
            "unknown flag named"
        );
    }

    /// The family spelling: global flags ride after the command too.
    #[test]
    fn flags_ride_after_the_command() {
        let cli = Cli::parse(["status", "--print-json"]).unwrap();
        assert!(cli.print_json);
        assert_eq!(cli.command, Some(Command::Status));
        let cli = Cli::parse(["doctor", "--verbose", "--depth", "2"]).unwrap();
        assert!(cli.verbose && cli.depth == 2);
        assert_eq!(cli.command, Some(Command::Doctor));
        // Around the command's own positional.
        let cli = Cli::parse(["show-process", "42", "--print-json"]).unwrap();
        assert!(cli.print_json);
        assert_eq!(cli.command, Some(Command::ShowProcess { pid: 42 }));
        let cli = Cli::parse(["--print-json", "show-cgroup", "7"]).unwrap();
        assert_eq!(cli.command, Some(Command::ShowCgroup { cgroup_id: 7 }));
        // A flag value never doubles as the positional.
        assert!(Cli::parse(["show-process", "--depth", "3"]).is_err());
    }

    /// The published-hash witness: 64 hex digits of either case,
    /// lowercased; anything else is a usage error, and the flag rides
    /// the sig command only.
    #[test]
    fn expect_b3_is_a_digest_on_sig() {
        let cli = Cli::parse(["sig", "--expect-b3", &"AB".repeat(32)]).unwrap();
        assert_eq!(cli.expect_b3.as_deref(), Some("ab".repeat(32).as_str()));
        assert!(Cli::parse(["sig", "--expect-b3", "abc"]).is_err());
        assert!(Cli::parse(["--expect-b3", &"0".repeat(64)]).is_err());
        assert!(Cli::parse(["status", "--expect-b3", &"0".repeat(64)]).is_err());
    }

    /// The help doors: `help <topic>` and `<topic> -h` name the same
    /// block; bare help carries no topic.
    #[test]
    fn help_doors_name_their_topic() {
        assert_eq!(Cli::parse(["help"]).unwrap().help_topic, None);
        assert_eq!(Cli::parse(["-h"]).unwrap().help_topic, None);
        assert_eq!(
            Cli::parse(["help", "status"])
                .unwrap()
                .help_topic
                .as_deref(),
            Some("status")
        );
        assert_eq!(
            Cli::parse(["status", "-h"]).unwrap().help_topic.as_deref(),
            Some("status")
        );
        assert_eq!(
            Cli::parse(["-h", "doctor"]).unwrap().help_topic.as_deref(),
            Some("doctor")
        );
        // An unknown topic still opens the whole reference (never an error).
        assert_eq!(Cli::parse(["help", "zzz"]).unwrap().help_topic, None);
    }
}
