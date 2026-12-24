// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The -V version report and --help reference: the single
//! authority for both, rendered from the same constants the rest
//! of the crate uses (no drift between -V, help, and docs).

/// The crate version (Cargo's stamp).
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The LTS description (the owner's exact text, lowercase law).
pub const DESCRIPTION: &str = env!("CARGO_PKG_DESCRIPTION");

/// The architecture and eBPF engine name — one identifier, the
/// owner's law: oxyzenQ-77ADC (Adaptive Dynamic Curiosity).
pub const ARCHITECTURE: &str = "oxyzenQ-77ADC (Adaptive Dynamic Curiosity)";

/// The source URL.
pub const SOURCE_URL: &str = "https://github.com/oxyzenQ-systems/zyclanium";

/// Render the -V report. Lowercase law: the name renders
/// lowercase; oxyzenQ-77ADC keeps its exact spelling.
pub fn version_report() -> String {
    let hash = option_env!("ZYCLANIUM_GIT_HASH").unwrap_or("unknown");
    let build_time = option_env!("ZYCLANIUM_BUILD_TIME").unwrap_or("unknown");
    let lane = crate::ebpf::lane_stamp();
    format!(
        "zyclanium {VERSION}\n\
         {DESCRIPTION}\n\
         Architecture: {ARCHITECTURE}\n\
         Build: {hash}\n\
         Build-time: {build_time}\n\
         eBPF lane: {lane}\n\
         License: AGPL-3.0-only OR LicenseRef-Commercial\n\
         Source: {SOURCE_URL}"
    )
}

/// Render --help. The full M0a surface, honest about what is not
/// implemented yet (the stub family's wording matches the runtime
/// refusals).
pub fn help_text() -> String {
    let themes_colors = crate::cli::THEME_COLORS.join("|");
    let frameworks = crate::cli::THEME_FRAMEWORKS.join("|");
    format!(
        "zyclanium {VERSION} - {DESCRIPTION}\n\
         \n\
         usage: zyclanium [flags] [command]\n\
         \n\
         the default run (no command) streams process exec events from\n\
         the kernel tap until Ctrl-C.\n\
         \n\
         commands:\n\
         \x20 attach                      plant the eBPF tap (root, once)\n\
         \x20 detach                      sweep the tap (root)\n\
         \x20 status                      pin state, counters, loss certificate\n\
         \x20 doctor                      environment verdicts (kernel, BTF, bpffs, caps)\n\
         \x20 sig                         provenance report\n\
         \x20 --check-update              check for a newer release (pending: honest stub)\n\
         \x20 show-process <PID>          focused view (M0b: not implemented)\n\
         \x20 show-cgroup <CGROUP_ID>     focused view (M0b: not implemented)\n\
         \x20 list-available-cgroups      cgroup listing (M0b: not implemented)\n\
         \x20 help | -h | --help          this reference\n\
         \x20 -V | --version              version report\n\
         \n\
         flags:\n\
         \x20 -v, --verbose              verbose traces\n\
         \x20 --realtime <1..30>         refresh seconds (default 1, M0b)\n\
         \x20 --depth <1..6>             tree depth (default 6, M0b)\n\
         \x20 --no-color                 disable color\n\
         \x20 --force-color <mode>       rgb256|oklab|legacy (default oklab)\n\
         \x20 --reset-terminal           emergency 5-layer terminal recovery (immediate)\n\
         \x20 --print-json               JSON output for one-shot commands\n\
         \x20 --theme-colors <name>      {themes_colors} (default spaceship)\n\
         \x20 --theme-framework <name>   {frameworks} (default deepsea)\n\
         \n\
         exit codes: 0 ok, 1 runtime failure, 2 usage error\n\
         source: {SOURCE_URL}"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_report_carries_the_contract() {
        let report = version_report();
        assert!(
            report.contains("zyclanium 1"),
            "the name and version: {report}"
        );
        assert!(
            report.contains("oxyzenQ-77ADC"),
            "the architecture: {report}"
        );
        assert!(
            report.contains("AGPL-3.0-only OR LicenseRef-Commercial"),
            "the license: {report}"
        );
    }

    // name-case-law: this file names the illegal forms (the test
    // below must be able to spell them to assert their absence)
    #[test]
    fn version_report_never_capitalizes_the_name() {
        // the lowercase law: 'Zyclanium' must not appear in any render
        let report = version_report();
        assert!(!report.contains("Zyclanium"));
        assert!(!report.contains("ZYCLANIUM"));
        let help = help_text();
        assert!(!help.contains("Zyclanium") && !help.contains("ZYCLANIUM"));
    }

    #[test]
    fn help_names_every_m0a_surface() {
        let help = help_text();
        for token in [
            "attach",
            "detach",
            "status",
            "doctor",
            "sig",
            "--check-update",
            "show-process",
            "show-cgroup",
            "list-available-cgroups",
            "--realtime",
            "--depth",
            "--no-color",
            "--force-color",
            "--reset-terminal",
            "--print-json",
            "--theme-colors",
            "--theme-framework",
            "-v",
            "--verbose",
        ] {
            assert!(help.contains(token), "help must name {token}");
        }
    }
}
