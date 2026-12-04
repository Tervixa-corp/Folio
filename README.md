<p align="center">
  <img src="assets/brand/folio-logo.svg" alt="Folio by Tervixa Forge" width="380" />
</p>

<h3 align="center">Modern Pure-Rust Native Desktop Word Processor</h3>

<p align="center">
  <strong>100% Native Rust · Zero Electron · Zero WebView · Full Word Feature Parity</strong><br />
  Crafted by <a href="https://tervixa.in"><strong>Tervixa Forge</strong></a> · <a href="https://tervixa.in"><strong>Tervixa Corp</strong></a>
</p>

---

## Overview

**Folio** is a complete, fast, 100% pure-Rust native desktop word processor engineered for Windows, macOS, and Linux — with **zero Electron, zero Chromium WebView, and zero HTML/CSS chrome**. It renders pages directly with native GPU graphics (`eframe`/`egui` + `wgpu` + `vello_cpu` + `harfrust` + `skrifa`) and implements **510+ live Word commands (97.7% feature-catalog parity)**.

### Modern Folio UI Design

- **Folio Modern Theme (`tervixa.folio`)**: Alabaster Light & Obsidian Dark palettes with cobalt-indigo (`#2b57e7` / `#6e92ff`) accents, generous rounded controls (`8px`), elevated containers (`12px`), and crisp display typography.
- **Floating Quick-Action Glass Dock**: An anchored rounded floating dock above the bottom-center of the canvas giving instant one-click access to Command Search, Bold/Italic/Underline/Highlight, Lists, Tables, Pictures, Equations, Comments, Track Changes, Navigation Pane, Spelling & Grammar, PDF Export, and Dark Page mode. Toggle anytime via **View › Show › Quick Dock**, **File › Options › General**, or Command Search (`Toggle Quick Dock`).
- **Command Search Dock (`Ctrl+K` / Title Bar Search)**: Instant live fuzzy search across all 510+ commands, styles, tools, and document text, paired with a quick **Export** accent pill in the title bar.
- **Dedicated Workspace Folders**: Automatically creates and manages `%APPDATA%\Folio\{Templates,Dictionaries,AutoRecover,Themes,Logs}` plus `<InstallDir>\{Templates,Dictionaries,Plugins,Themes}`.

---

## Full Word Tool & Feature Parity

| Category | Capabilities Included |
| :--- | :--- |
| **File Formats** | Native OOXML `.docx`, `.docm`, `.dotx`, `.dotm`, legacy binary `.doc` / `.dot`, `.rtf`, OpenDocument `.odt`, `.html`, Markdown `.md`, LaTeX `.tex`, plain `.txt`, encrypted/password-protected `.docx`, and native vector `.pdf` & `.png` export |
| **Typography & Layout** | Full HarfBuzz (`harfrust`) complex-script & RTL shaping, OpenType features, ligatures, kerning, drop caps, multi-column sections, page borders, watermarks, headers/footers (first/odd/even), continuous/next-page breaks, line numbers, hyphenation, rulers & tab stops |
| **Styles & Templates** | Style gallery, inheritance & inspector, document themes & color/font sets, Quick Parts, building blocks, cover pages, custom `.dotx` templates |
| **Tables & Graphics** | Full tables (merge/split cells, nested tables, repeating header rows, table styles, borders/shading, formulas), inline & floating pictures with text wrapping & crop, drawing shapes, SmartArt/diagrams, charts, freehand ink & Ink Replay, OMML/LaTeX math equations |
| **References & Long Docs** | Table of Contents, Footnotes & Endnotes, Cross-References, Captions & Table of Figures, Bookmarks, Hyperlinks, Index & Table of Authorities, Citations & Bibliography, Zotero live integration |
| **Review & Collaboration** | Full Track Changes (insertions/deletions/formatting revisions, Accept/Reject, Simple/All/No Markup), threaded Comments, Document Compare & Combine, Document Protection & Read-Only restrictions, Hunspell Spell Check, Grammar, Word Count, Read Aloud TTS |
| **Mailings & Automation** | Mail Merge (CSV, TSV, XLSX, ODS, XLS recipients, merge fields, preview, batch generate), Find & Replace with regex/wildcards & formatting, Navigation Pane, Headless CLI (`folio-cli`), JSON control channel, and built-in MCP server (`folio-cli mcp`) |

---

## Windows Installation

Folio ships with native Windows installers that install `folio.exe` and `folio-cli.exe` with statically linked CRT (zero extra DLLs required), create Folio's dedicated application folders, create Start Menu & Desktop shortcuts (`System.AppUserModel.ID = Tervixa.Folio`), and register Folio in Windows **Open With** and **Settings › Default apps** for `.docx`, `.docm`, `.dotx`, `.dotm`, `.doc`, `.dot`, `.rtf`, `.odt`, `.md`, and `.txt`.

### Building Locally on Windows (x64 or arm64)

Prerequisites:
- Rust **1.95+** (`rustup toolchain install 1.95`)
- Visual Studio C++ Build Tools (MSVC)
- [WiX Toolset v5](https://wixtoolset.org/) (`dotnet tool install --global wix --version 5.* && wix extension add -g WixToolset.UI.wixext/5.0.2`) for `.msi`
- [Inno Setup 6](https://jrsoftware.org/isinfo.php) (optional) for `Setup.exe`

```powershell
# Build folio.exe + folio-cli.exe and produce MSI, Setup.exe, Portable ZIP & SHA256SUMS
.\packaging\windows\package.ps1 -Arch x64
```

Output artifacts in `dist\`:
- `Folio-3.0.0-x64.msi` — Dual-scope Windows Installer (Per-User default `%LOCALAPPDATA%\Programs\Tervixa\Folio` or Per-Machine `%ProgramFiles%\Tervixa\Folio`)
- `Folio-3.0.0-x64-Setup.exe` — Interactive Inno Setup wizard
- `Folio-3.0.0-x64-portable.zip` — Self-contained portable folder with `Templates/`, `Dictionaries/`, `Plugins/`, `Themes/`
- `SHA256SUMS-x64.txt` — SHA-256 verification hashes

### Running from Source

```bash
# Desktop application
cargo run --release -p folio

# CLI converter, validator & MCP server
cargo run --release -p folio-cli -- convert report.docx report.pdf
cargo run --release -p folio-cli -- parity
```

---

## Architecture

```text
Folio/
├── apps/
│   ├── folio/          # Native GPU desktop app (eframe / egui / wgpu) + Windows icon/VERSIONINFO
│   ├── folio-cli/      # Headless converter, renderer, validator, batch runner & MCP server
│   └── folio-web/      # Optional WebGPU/WebGL2 WASM runner
├── crates/             # 15 pure-Rust engine, layout, rendering, format & UI crates
│   ├── ui-egui/        # Folio Modern theme, floating Quick Dock, ribbon, dialogs, Backstage
│   ├── engine/         # 510+ Word commands, undo/redo, track changes, mail merge, styles
│   ├── layout/         # Multi-page pagination, tables, floats, columns, footnotes, OMML math
│   ├── render/         # vello_cpu vector rasterizer & PDF/PNG painter
│   ├── docx/ docbin/ formats/ pdf/   # Full OOXML, legacy .doc, ODT, RTF, HTML, MD, LaTeX, PDF
│   ├── fonts/ geom/ doc/ mcp/ zotero/ control-key/ validate/
├── assets/
│   ├── app-icon/       # Original Folio icons (folio.ico, folio.icns, PNGs, SVGs, hicolor)
│   ├── brand/          # Folio + Tervixa Forge wordmark lockup
│   └── fonts/          # Embedded OFL 1.1 fonts (Inter, Source Sans 3, Source Serif 4, JetBrains Mono)
└── packaging/
    ├── windows/        # WiX v5 dual-scope MSI, Inno Setup EXE wizard, banner/dialog art, package.ps1
    └── linux/          # Freedesktop .desktop & Flatpak manifests
```

---

## License & Attribution

Copyright (c) 2026 **Tervixa Corp** ([tervixa.in](https://tervixa.in)).  
Original Folio branding, icons, themes, modern dock UI, and Windows packaging are crafted by **Tervixa Forge**.

Folio is dual-licensed under the **MIT License** (`LICENSE-MIT`) and **Apache License, Version 2.0** (`LICENSE-APACHE`). See `NOTICE` and `ATTRIBUTION.md` for complete third-party copyright and license notices.

## References & Credits

Folio is an independent Tervixa product. The following names appear **only here, as references** — they are not used in the app's interface, code, file names, or documentation:

- **WordCraft** (by the ArtCraft Team) — the open-source pure-Rust word-processing engine Folio was originally derived from, dual-licensed MIT OR Apache-2.0. Its copyright notice is preserved in `LICENSE-MIT` / `LICENSE-APACHE` as the licences require.
- **Microsoft Word** — the reference application for document-format compatibility. Folio reads and writes Word formats (`.docx`, `.doc`, `.rtf`, templates) and keeps Word's conventional format names in file dialogs (e.g. "Word Document (.docx)") so users recognise their files.
- **LibreOffice Writer** — an interoperability reference: Folio exchanges OpenDocument (`.odt`) files with it and matches its behaviour where documents require it.
- **ArtCraft** — the original upstream project organisation; its brand assets are **not** included. All Folio brand assets are original Tervixa work, generated from scratch by `cargo xtask brand` (pure Rust).
