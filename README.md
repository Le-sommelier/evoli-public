# Evoli

**A private net-worth tracker for macOS. Local, encrypted, no bank connection.**

*Evoli* is a play on *évolution*, and on Eevee's French name: each section of the app has its own companion, drawn in code. Once a month you type in your balances, and the app shows what you own, how it changed and where it could go. The interface is in French and covers French products such as the Livret A, PEA, assurance vie and nue-propriété.

![Overview, with fictional data](docs/images/overview.png)

## Why

Net-worth apps usually ask for your bank credentials and keep your finances on their servers. Evoli does neither: it has no account, no bank API and no online service.

## What it does

- **Monthly statement:** one screen, one balance per account, with drafts saved as you go.
- **Savings vs. performance:** a gain is shown only when the deposits behind it are known.
- **Property:** ownership shares, rental yield, and bare ownership valued with the French tax scale (art. 669 CGI).
- **Simulations:** compare "what if" scenarios, plus a 2,000-path projection.
- **Import and export:** reads Excel and CSV, writes Excel, CSV and PDF.
- **Companions:** nine little characters and matching colour themes, one per kind of page. You can switch to a classic look.
- **Privacy:** Touch ID lock and a shortcut that hides everything.

| Property, with Phyllali | Simulations, with Mentali |
|---|---|
| ![Property](docs/images/property.png) | ![Simulations](docs/images/simulations.png) |

## Try it

You need a Mac with macOS 13 or later, stable Rust and the Xcode command line tools.

```sh
cargo run --locked -p evoli -- --demo
```

The demo uses fictional data and saves nothing unless you export a file. To build the full app:

```sh
bash scripts/bundle.sh
open target/Evoli.app
```

There is a [user guide in French](docs/guide.md).

### Use your own companion images

Create `assets/perso/` and add any of these PNG files: `voltali`, `aquali`, `phyllali`, `pyroli`, `noctali`, `givrali`, `mentali`, `nymphali`. An optional `icone.svg` replaces the app icon. Any missing image falls back to the built-in drawing.

Git ignores this folder, and the demo build and screenshots leave it out. Do not share an `Evoli.app` built with images you have no right to distribute.

## How it works

| Crate | Role |
|---|---|
| `crates/core` | Accounts, valuation and calculations. No UI, no storage. |
| `crates/store` | SQLite held in memory, encrypted on disk. Swift bridge to CryptoKit and the Keychain. |
| `crates/app` | Interface in Rust and egui, with an Objective-C bridge for Touch ID, notifications and PDF. |
| `crates/icone` | Renders the SVG icon to `.icns`. |

A few choices:

- **Money is stored as integer cents**, never as floating-point balances.
- **Only encrypted data is written to the database file.** It is sealed with AES-256-GCM, written to a temporary file, synced, then swapped in.
- **Backups are read back and checked** before older ones are rotated out.
- **Missing data stays visible.** The app does not invent a value for a month you skipped.

Exports are not encrypted. The key lives in the macOS Keychain as "Evoli — clé de sauvegarde". Keep a separate copy in a password manager: without it, neither the database nor its backups can be recovered.

## Checks

```sh
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
```

## Status

Version 0.2, a personal project. The app is signed locally and not notarized by Apple. It is not financial advice.

## Licence

[PolyForm Noncommercial 1.0.0](LICENSE.md). You can read, run, change and share the code for noncommercial purposes. Selling it or using it commercially is not allowed. This makes the project source-available rather than open source.

Pokémon names and character designs are not covered by this licence: they belong to their owners.

## Credits

An unofficial, non-commercial fan project, not affiliated with or endorsed by Nintendo, Creatures, GAME FREAK or The Pokémon Company. Pokémon names and characters belong to their owners. The repository contains no official artwork.
