# BootDeck

> A lightweight, open-source startup manager for Windows. Enable, disable and add apps and scripts in a couple of clicks. Built with Rust.

## Features

- Lists the registry `Run` keys (current user and all users, 64 and 32-bit) and the Startup folders in one place.
- Enables or disables entries without deleting them, just like Task Manager.
- Adds apps and scripts (`exe`, `lnk`, `bat`, `cmd`, `ps1`, `vbs`, `js`, `py`, `pyw`, `jar`) by picking or dropping a file, with optional arguments.
- Deletes user entries, always with confirmation.
- Searches by name or command and filters by enabled or disabled.
- Follows the system light or dark theme.
- No telemetry and no network access.

## Requirements

- Windows 10 or 11.
- A recent stable [Rust](https://rustup.rs) toolchain to build.
- Python or Java installed for `py`, `pyw` and `jar` files respectively.

## Download

Get the latest `.zip` from the [Releases](https://github.com/pablitoh08/BootDeck/releases) page, extract it and run `bootdeck.exe`.

## Build and run

```sh
cargo run --release
```

The executable is written to `target/release/bootdeck.exe`.

## Permissions

User entries can be managed without privileges. To enable or disable machine-wide entries, run BootDeck as administrator. Machine-wide entries cannot be deleted from the app.

PowerShell scripts run with the `RemoteSigned` policy: an unsigned script downloaded from the internet will not start until you unblock it.

## Limitations

Scheduled tasks, services, `RunOnce` keys and Microsoft Store apps are not managed.

## Development

```sh
cargo test                # unit tests
cargo test -- --ignored   # integration test (writes to your registry and cleans up)
cargo clippy --all-targets
cargo fmt
```

| File | Responsibility |
|---|---|
| `src/startup.rs` | Reading and writing startup entries |
| `src/command.rs` | Building the command for each file type |
| `src/ui.rs` | Graphical interface (egui) |
| `src/widgets.rs` | Style and visual components |

Contributions are welcome: open an issue or a pull request.

## Releasing

Bump `version` in `Cargo.toml`, run `cargo check` to update `Cargo.lock`, and push both to `main`. GitHub Actions tests, builds and publishes the release. Pushes that keep the version only run the checks.

## License

[MIT](LICENSE)
