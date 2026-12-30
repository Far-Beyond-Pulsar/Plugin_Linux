//! What building for Linux needs: the Rust target, and a C compiler and
//! linker for it.

use std::path::PathBuf;

use pulsar_platforms::{BuildSettings, Requirement, TargetContext, TargetPlatform, std_target};

/// What a game's program and libraries are linked with: each searches its own
/// folder for the libraries beside it, and the engine's shared libraries link
/// (as in the engine's `.cargo/config.toml`, which a game does not see).
const LINK_FLAGS: [&str; 2] = [
    "-Clink-arg=-Wl,-rpath,$ORIGIN",
    "-Clink-arg=-Wl,--allow-multiple-definition",
];
/// GNU ld refuses the shared libraries' version scripts. x86_64 already links
/// with lld; arm64 has to name it.
const LLD: &str = "-Clink-arg=-fuse-ld=lld";

pub(crate) fn build_settings(context: &TargetContext<'_>) -> Result<BuildSettings, String> {
    BuildSettings::with_rust_flags(context.platform, &link_flags(context.platform))
}

fn link_flags(platform: TargetPlatform) -> Vec<&'static str> {
    let mut flags = LINK_FLAGS.to_vec();
    if platform == TargetPlatform::LinuxAarch64Gnu {
        flags.push(LLD);
    }
    flags
}

pub(crate) fn requirements(context: &TargetContext<'_>) -> Vec<Requirement> {
    let mut found = vec![std_target(context.platform, context.project_root)];
    if cfg!(target_os = "linux") && Some(context.platform) == TargetPlatform::host() {
        found.push(native("C compiler", "cc", "Install gcc or clang"));
        found.push(native(
            "pkg-config",
            "pkg-config",
            "Install pkg-config and the development packages the engine links (on Debian and \
             Ubuntu: libasound2-dev libudev-dev libfontconfig-dev libxkbcommon-x11-dev)",
        ));
        if context.platform == TargetPlatform::LinuxAarch64Gnu {
            found.push(native("lld", "ld.lld", "Install lld"));
        }
    } else if let Some(triple) = context.platform.triple() {
        let linker = format!(
            "CARGO_TARGET_{}_LINKER",
            triple.replace('-', "_").to_uppercase()
        );
        found.push(cross(std::env::var(linker).ok(), triple, on_path));
    }
    found
}

fn on_path(program: &str) -> Option<PathBuf> {
    let file = format!("{program}{}", std::env::consts::EXE_SUFFIX);
    let path = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&path)
        .map(|folder| folder.join(&file))
        .find(|candidate| {
            #[allow(clippy::disallowed_methods)]
            candidate.is_file()
        })
}

fn native(name: &str, program: &str, remedy: &str) -> Requirement {
    match on_path(program) {
        Some(found) => Requirement::met(name, found.display().to_string()),
        None => Requirement::missing(name, format!("{program} is not on PATH"), remedy),
    }
}

/// The linker for another machine's Linux. Many tools can be one (a GNU cross
/// toolchain, zig, a linker named in `.cargo/config.toml`), so not finding the
/// usual one does not stop a build.
fn cross(
    named: Option<String>,
    triple: &str,
    find: impl Fn(&str) -> Option<PathBuf>,
) -> Requirement {
    let name = "Cross linker";
    if let Some(linker) = named {
        return Requirement::met(name, linker);
    }
    // GNU names its tools without the vendor part of the triple.
    let gcc = format!("{}-gcc", triple.replace("-unknown", ""));
    match find(&gcc) {
        Some(found) => Requirement::met(name, found.display().to_string()),
        None => Requirement::unknown(
            name,
            format!(
                "{gcc} is not on PATH; the build needs a linker for {triple}, named in \
                 .cargo/config.toml or CARGO_TARGET_<TRIPLE>_LINKER"
            ),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_arm64_names_its_linker() {
        let flags = link_flags(TargetPlatform::LinuxX86_64Gnu);
        assert!(
            flags.contains(&"-Clink-arg=-Wl,-rpath,$ORIGIN"),
            "{flags:?}"
        );
        assert!(!flags.contains(&LLD), "{flags:?}");
        assert!(link_flags(TargetPlatform::LinuxAarch64Gnu).contains(&LLD));
    }

    #[test]
    fn a_cross_linker_that_is_not_found_does_not_stop_a_build() {
        let triple = "aarch64-unknown-linux-gnu";
        let gcc = |name: &str| (name == "aarch64-linux-gnu-gcc").then(|| PathBuf::from(name));
        assert!(!cross(None, triple, gcc).is_missing());
        assert!(!cross(None, triple, |_| None).is_missing());
        assert_eq!(
            cross(Some("zig".into()), triple, |_| None),
            Requirement::met("Cross linker", "zig")
        );
    }
}
