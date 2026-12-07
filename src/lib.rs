//! The `pulsar.platform_linux` plugin: Linux as a build target.
//!
//! [`toolchain`] checks what a Linux build needs. Linux builds run here: there
//! is no device to find, and a Run starts the program.

mod toolchain;

use pulsar_platforms::{PlatformFamily, PlatformSupport, TargetPlatform};

pulsar_plugins::installed!("pulsar-plugin.toml", build);

/// A game here is a program of its own.
const ENTRY: pulsar_platforms::entry::Entry = pulsar_platforms::entry::Entry {
    platform: "linux",
    kind: pulsar_platforms::entry::EntryKind::Program,
    attributes: "",
    main: pulsar_platforms::entry::standalone_main,
};

/// How the files of a build are named.
const NAMING: pulsar_platforms::folder::Naming = pulsar_platforms::folder::Naming {
    program_suffix: "",
    library_prefix: "lib",
    library_suffix: ".so",
    any_case: false,
};

pub fn build(p: &mut pulsar_plugins::PluginBuilder) {
    p.add(pulsar_plugins::PluginIcon {
        origin: p.origin(),
        format: pulsar_plugins::IconFormat::Svg,
        bytes: include_bytes!("../icon.svg"),
    });
    p.add(PlatformSupport {
        origin: p.origin(),
        id: "linux",
        label: "Linux",
        handles,
        requirements: toolchain::requirements,
        build_settings: toolchain::build_settings,
        devices: None,
        prepare: Some(|context| pulsar_platforms::entry::prepare(context, &ENTRY)),
        package: Some(|request| Box::pin(pulsar_platforms::folder::package(request, NAMING))),
        ship: Some(pulsar_platforms::ship_here),
    });
}

fn handles(platform: TargetPlatform) -> bool {
    platform.family() == PlatformFamily::Linux
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_handles_linux_and_nothing_else() {
        assert!(handles(TargetPlatform::LinuxX86_64Gnu));
        assert!(!handles(TargetPlatform::AndroidAarch64));
    }
}

#[cfg(feature = "dll")]
plugin_editor_api::export_library_plugin!();
