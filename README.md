# Linux

Build your Pulsar game for Linux. The plugin checks for the compiler, linker and libraries a build needs, and makes a folder with the game and the libraries beside it.

## Getting started

1. Open your project in the Pulsar editor.
2. Open the arrow beside the build button, choose **Edit Configurations...** and select the Linux platform.
3. Build and run. Builds run on the machine that makes them.

## What you need

- [Pulsar-Native](https://github.com/Far-Beyond-Pulsar/Pulsar-Native). The plugin comes with its source (`plugins/vendor/platform_linux`), so there is nothing else to download. It is on by default. To turn it off for a project, add `"pulsar.platform_linux" = false` under `[plugins]` in the project's `Pulsar.toml`.
- The Rust target for Linux.
- A C compiler and linker (gcc or clang) and `pkg-config`.
- The development packages the engine links: ALSA, udev, fontconfig and xkbcommon-x11. The build requirements name what is missing, and can install it with `apt-get`, `dnf` or `pacman`.

Linux x64 support is a **preview**: it is written, but has not been verified from end to end.

## For developers

`pulsar.platform_linux` is a target platform plugin. Pulsar-Native vendors this repository as a git submodule at `plugins/vendor/platform_linux`. It builds only inside a Pulsar-Native checkout.
