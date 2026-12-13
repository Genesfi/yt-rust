# Translating yt-rust

Thank you for helping make **yt-rust** available in more languages!

Adding a new UI language requires **zero Rust code changes** — just submit a single Pull Request adding `assets/locales/<code>.json`.

---

## Quick 3-Step Workflow

### 1. Create Your Locale File

1. Copy [`assets/locales/en.json`](assets/locales/en.json) to `assets/locales/<code>.json` (use standard BCP-47 / ISO 639-1 codes, e.g. `ja.json`, `es.json`, `fr.json`, `pt-BR.json`, `zh-Hans.json`).
2. Update the `_meta` header at the top of the file:

```json
{
  "_meta": {
    "code": "ja",
    "name": "Japanese",
    "native_name": "日本語",
    "translators": ["your-github-handle"]
  },
  ...
}
```

- `code`: Filename base (must match `<code>.json`).
- `name`: English name of the language (shown as secondary context if needed).
- `native_name`: Language name written in its own script (shown in **Settings › General › Language**).
- `translators`: Array of contributor names or GitHub handles to credit.

### 2. Live Preview Without Compiling

You do **not** need a Rust toolchain to test your translation live in the app:

1. Open **yt-rust** and go to **Settings › General › Language**.
2. Click **Open folder** to open `<data_dir>/locales/` (`%LOCALAPPDATA%\yt-rust\yt-rust\locales\` on Windows).
3. Copy or edit your `<code>.json` file there (hot-reloading from disk).
4. Click **Reload** in **Settings › General › Language** and select your language from the dropdown — every screen, tab bar, tooltip, and popover updates immediately!

### 3. Open a Pull Request

1. Save your finished file at `assets/locales/<code>.json`.
2. Verify it passes the automated checks if you have Rust installed:

```powershell
cargo test --locked i18n
```

3. **No Issue required** — check open Pull Requests first to make sure nobody else is already translating the same language, then open a PR directly with **only `assets/locales/<code>.json`** (commit prefix: `i18n: add <Language> translation`). `build.rs` automatically discovers and embeds every `assets/locales/*.json` at compile time.

---

## Translation Guidelines

- **Keep `{placeholders}` intact**: Never translate, rename, or remove braced variables such as `{count}`, `{title}`, `{time}`, `{err}`, or `{progress}`. You may reorder them naturally inside the sentence to fit your language's grammar.
- **Partial translations are welcome**: Any missing keys automatically fall back to English at runtime, and the app calculates translation coverage (`coverage_pct`). Still, aim to translate all user-facing sections where possible so `en.json` stays close to 100% covered.
- **Keep standard media & YouTube terms natural**: Terms such as `Shorts`, `Playlist`, `Live`, `PiP`, `SponsorBlock`, `DeArrow`, `Auto-Cut`, `AI Cut`, `libmpv`, `yt-dlp`, `M4A`, and `MP4` may remain untranslated or lightly adapted depending on what feels natural to users of YouTube in your language.
- **Mind tight UI labels**: Tab pills, player chips, and action buttons expand dynamically in most places, but concise phrasing keeps narrow windows and compact popovers clean.
- **Zero Unicode emojis**: Keep strings text-only (UI icons are rendered via bundled `lucide.ttf` or custom painters).
- **Do not add extra keys**: Every key in `<code>.json` must exist in [`assets/locales/en.json`](assets/locales/en.json). Automated tests fail if unknown/orphan keys or mismatched `{placeholders}` are present.

---

## Automated Validation (`i18n::tests`)

On every pull request, `cargo test --locked i18n` checks:

1. Valid UTF-8 JSON syntax and required `_meta` fields (`code`, `name`, `native_name`, `translators`).
2. Exact `{placeholder}` parity against `en.json` for every translated key.
3. Zero orphan/unknown keys outside `en.json`.
4. All `i18n::t` / `i18n::tf` keys used in Rust source exist in `en.json`.
