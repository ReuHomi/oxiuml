# Install oxiuml

oxiuml is a UML editor. It uses Mermaid code. It runs as one executable. It does not need Java or Node.js.

## Download and run

1. Open the GitHub Releases page for oxiuml.
2. Download the package for your operating system.
3. Extract the ZIP or TAR.GZ file.
4. Run `oxiuml.exe` on Windows. Run `oxiuml` on macOS or Linux.
5. To open a diagram, use **File > Open**. You can also pass a file name to the program from a terminal.

On macOS, the package also contains `oxiuml.app`. You can move this app to Applications. The package is not signed or notarized. macOS may ask you to confirm that you want to open it.

## Fonts

oxiuml uses fonts that are installed on your system. On Windows, it uses Arial and Malgun Gothic when available. On macOS and Linux, it uses available system fonts as fallbacks. Install a suitable font if text does not display as expected.

## Settings

oxiuml saves settings in the operating system's standard configuration directory. The file is named `settings.toml`. The exact directory follows the platform conventions provided by the operating system; the program creates the directory when it saves settings.

- Windows: `%APPDATA%\\oxiuml\\oxiuml\\config\\settings.toml`.
- macOS: `~/Library/Application Support/com.oxiuml.oxiuml/settings.toml`.
- Linux: `$XDG_CONFIG_HOME/oxiuml/settings.toml`, or `~/.config/oxiuml/settings.toml` when `XDG_CONFIG_HOME` is not set.

The `recovery` folder in the same directory holds copies of unsaved Mermaid code. If oxiuml does not close correctly, it offers to recover this code at the next start. It removes a copy when you save the file, close the tab, or discard the code.

## Build from source

Install the Rust toolchain and the native development libraries required by your operating system. Then run these commands from the repository root:

```sh
cargo build -p oxiuml --release
```

The executable is in `target/release/`. To make a release archive, run `scripts/package.ps1` in PowerShell on Windows, or `bash scripts/package.sh` on macOS or Linux.
