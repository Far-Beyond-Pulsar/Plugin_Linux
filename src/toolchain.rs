//! What building for Linux needs: the Rust target, and a C compiler and
//! linker for it.

use std::ffi::OsString;
use std::path::PathBuf;
use std::time::Duration;

use pulsar_platforms::{
    BuildSettings, Install, Requirement, TargetContext, TargetPlatform, std_target, tool,
};

/// Packages from a slow mirror.
const INSTALL_LIMIT: Duration = Duration::from_secs(3600);

/// The package managers an install is offered for, with what they are asked
/// for: a compiler and linker, pkg-config and the development packages the
/// engine links.
const PACKAGES: [(&str, &[&str]); 3] = [
    (
        "apt-get",
        &[
            "install",
            "-y",
            "build-essential",
            "pkg-config",
            "libasound2-dev",
            "libudev-dev",
            "libfontconfig-dev",
            "libxkbcommon-x11-dev",
        ],
    ),
    (
        "dnf",
        &[
            "install",
            "-y",
            "gcc",
            "gcc-c++",
            "pkgconf-pkg-config",
            "alsa-lib-devel",
            "systemd-devel",
            "fontconfig-devel",
            "libxkbcommon-x11-devel",
        ],
    ),
    (
        "pacman",
        &[
            "-S",
            "--needed",
            "--noconfirm",
            "base-devel",
            "alsa-lib",
            "systemd-libs",
            "fontconfig",
            "libxkbcommon-x11",
        ],
    ),
];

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
    settings(context.platform, |name| std::env::var_os(name))
}

fn settings(
    platform: TargetPlatform,
    set: impl Fn(&str) -> Option<OsString>,
) -> Result<BuildSettings, String> {
    let triple = platform
        .triple()
        .ok_or_else(|| format!("{} names no Rust target", platform.label()))?;
    let mut ours: Vec<&str> = LINK_FLAGS.to_vec();
    if platform == TargetPlatform::LinuxAarch64Gnu {
        ours.push(LLD);
    }
    let text = |name: &str| set(name).map(|value| value.to_string_lossy().into_owned());
    // Cargo reads the target's own variable only when no general one is set.
    let general: Option<Vec<String>> = match (text("CARGO_ENCODED_RUSTFLAGS"), text("RUSTFLAGS")) {
        (Some(encoded), _) => Some(encoded.split('').map(str::to_owned).collect()),
        (None, Some(plain)) => Some(plain.split(' ').map(str::to_owned).collect()),
        (None, None) => None,
    };
    let variable = match general {
        Some(mut flags) => {
            flags.retain(|flag| !flag.is_empty());
            flags.extend(ours.iter().map(|flag| (*flag).to_owned()));
            ("CARGO_ENCODED_RUSTFLAGS".to_owned(), flags.join(""))
        }
        // Cargo joins this with what the project's own configuration says.
        // What the user's environment already holds in it stays.
        None => {
            let variable = format!(
                "CARGO_TARGET_{}_RUSTFLAGS",
                triple.replace('-', "_").to_uppercase()
            );
            let mut flags = ours.join(" ");
            if let Some(theirs) = text(&variable).filter(|theirs| !theirs.trim().is_empty()) {
                flags = format!("{} {flags}", theirs.trim());
            }
            (variable, flags)
        }
    };
    Ok(BuildSettings {
        env: vec![variable],
    })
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
        if found.iter().skip(1).any(Requirement::is_missing)
            && let Some(offer) = packages_offer(on_path)
        {
            found = found
                .into_iter()
                .map(|requirement| {
                    // Not the standard library's, or lld, which the offer lacks.
                    if requirement.is_missing()
                        && matches!(requirement.name.as_str(), "C compiler" | "pkg-config")
                    {
                        requirement.with_install(offer.clone())
                    } else {
                        requirement
                    }
                })
                .collect();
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

/// Installing the packages with this distribution's package manager, which
/// asks for an administrator's password (`pkexec`).
fn packages_offer(find: impl Fn(&str) -> Option<PathBuf>) -> Option<Install> {
    let pkexec = find("pkexec")?;
    let (manager, args, program) = PACKAGES
        .iter()
        .find_map(|(manager, args)| Some((*manager, *args, find(manager)?)))?;
    Some(Install::new(
        "a C compiler, pkg-config and the development packages the engine links",
        format!("pkexec {manager} {}", args.join(" ")),
        0,
        "each package's own",
        move |_| {
            let program = program.to_string_lossy().into_owned();
            let mut all = vec![program.as_str()];
            all.extend_from_slice(args);
            smol::block_on(tool::run_ok(&pkexec, &all, INSTALL_LIMIT))
                .map(drop)
                .map_err(|error| error.to_string())
        },
    ))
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
    fn a_game_finds_the_libraries_beside_it() {
        let found = settings(TargetPlatform::LinuxX86_64Gnu, |_| None).unwrap();
        let (name, flags) = &found.env[0];
        assert_eq!(name, "CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUSTFLAGS");
        assert!(flags.contains("-rpath,$ORIGIN"), "{flags}");
        assert!(!flags.contains("lld"), "{flags}");
        let user = |name: &str| (name == "RUSTFLAGS").then(|| OsString::from("-Cdebuginfo=0"));
        let found = settings(TargetPlatform::LinuxAarch64Gnu, user).unwrap();
        let (name, flags) = &found.env[0];
        assert_eq!(name, "CARGO_ENCODED_RUSTFLAGS");
        assert!(flags.starts_with("-Cdebuginfo=0"), "{flags}");
        assert!(flags.ends_with(LLD), "{flags}");
    }

    #[test]
    fn flags_the_user_set_for_the_target_stay() {
        let theirs = |name: &str| {
            (name == "CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUSTFLAGS")
                .then(|| OsString::from("-Ctarget-cpu=native"))
        };
        let found = settings(TargetPlatform::LinuxX86_64Gnu, theirs).unwrap();
        let flags = &found.env[0].1;
        assert!(flags.starts_with("-Ctarget-cpu=native "), "{flags}");
        assert!(flags.contains("-rpath,$ORIGIN"), "{flags}");
    }

    #[test]
    fn packages_are_offered_where_they_can_be_installed() {
        let has = |tools: &'static [&str]| {
            move |name: &str| tools.contains(&name).then(|| PathBuf::from(name))
        };
        let offer = packages_offer(has(&["pkexec", "dnf"])).expect("an offer");
        assert!(
            offer.source.starts_with("pkexec dnf install"),
            "{}",
            offer.source
        );
        assert!(packages_offer(has(&["pkexec"])).is_none());
        assert!(packages_offer(has(&["apt-get"])).is_none());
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
