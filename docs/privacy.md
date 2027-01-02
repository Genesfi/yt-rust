---
title: YT-Rust Privacy Policy
layout: default
permalink: /privacy.html
---

# YT-Rust Privacy Policy

Updated January 2, 2027

This policy covers the [YT-Rust project](https://github.com/Genesfi/yt-rust), its desktop and Android apps, and its [website](https://genesfi.github.io/yt-rust/). YT-Rust is an independent YouTube client. Features vary by platform and version.

You can watch public videos without signing in. Your device still contacts YouTube and other services to load content. Each service can receive your IP address, request time, client information and the data needed for the request.

## YouTube and your account

- Browsing, searching and playback send requests to Google and YouTube. These can include partial search terms for suggestions, language and region, channel and video IDs, and playback details. Loading feeds, thumbnails and previews can request information about videos before you play them.
- Signing in lets the app access personalized feeds, subscriptions, playlists and history. The app uses session cookies or tokens to keep you signed in and may refresh them in the background. Signed-in actions such as likes and comments go to YouTube. Playback and watch time can update your YouTube history.
- On desktop, Incognito pauses local history and resume tracking and suppresses watch-time reporting. YouTube can still receive content requests. Manage account activity separately in [Google My Activity](https://myactivity.google.com/product/youtube). See [Google’s Privacy Policy](https://policies.google.com/privacy).

## What stays on your device

YT-Rust stores settings, caches, session data, open tabs, search and viewing history, playback positions and diagnostic logs as applicable. Local data can include account identifiers, video titles, file paths and URLs. Downloads, screenshots, transcripts and exported backups can contain personal information.

Desktop builds use the operating system credential store where available. If unavailable, the app can save session data in local files. Embedded sign-in windows can also store cookies. The desktop app may pass session cookies to the local yt-dlp tool using a temporary file to resolve playback. Keep your app data folder, including any portable data folder, private.

## Other services and integrations

Check the settings on your device. Some integrations may be enabled by default.

- **Video information.** SponsorBlock segment lookups send part of a hash of the video ID and requested categories. DeArrow and Return YouTube Dislike can receive video IDs. DeArrow thumbnail requests may also include a timestamp. See [SponsorBlock](https://sponsor.ajay.app/), [DeArrow](https://dearrow.ajay.app/) and [Return YouTube Dislike](https://returnyoutubedislike.com/).
- **AI and transcription.** Cloud features can send audio, captions, transcript text, prompts and related video information to the configured provider. Providers may include Google Gemini, OpenAI, Groq, DeepSeek, OpenRouter or a custom endpoint. API keys are stored locally and sent to the configured endpoint for authentication. Check the endpoint and its retention policy before sending sensitive material. Use local processing where available or leave these features unused.
- **Updates and downloads.** Version checks and downloads of tools, libraries or models can contact GitHub, Hugging Face and their hosting providers. The project website is hosted on GitHub Pages and requests release information from GitHub. See the [GitHub Privacy Statement](https://docs.github.com/en/site-policy/privacy-policies/github-general-privacy-statement) and [Hugging Face Privacy Policy](https://huggingface.co/privacy).
- **Desktop sharing.** Screenshot actions may send an image and title to DropBoard on the same device or copy the image to the clipboard. If you select YT-Rust Links as your Windows web handler, Windows can pass all external HTTP and HTTPS links to the app. The app forwards unsupported URLs to your selected browser. Restore your browser as the default for both protocols to stop this routing.

## Retention and deletion

Use the history and cache controls available in your version. Sign out of each account before removing the app. To remove remaining local data, close the desktop app and remove its app data and any portable data folder, or clear app storage in Android settings. Check the OS credential store for remaining YT-Rust entries. Delete saved downloads and backups separately if you no longer need them.

Local records may remain until cleared, overwritten or removed. Deleting local files does not delete data held by YouTube or other services. Use each provider’s account controls to manage those records and revoke access or API keys.

## Questions and diagnostics

Contact the maintainers through [GitHub Issues](https://github.com/Genesfi/yt-rust/issues) for general questions or corrections. Issues are public. Before sharing a diagnostic report, remove personal details, account identifiers, cookies, tokens, API keys, IP addresses and private URLs. Never post raw session files.

We will update the date on this page when the policy changes.
