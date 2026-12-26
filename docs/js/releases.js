const repo = "https://github.com/Genesfi/yt-rust/releases";
const platforms = [
  [
    "On first launch, open Settings → Downloads & Engine to install libmpv if prompted.",
    ["Windows x64 · EXE", "windows-x86_64.exe"],
    ["ZIP", "windows-x86_64.zip"],
  ],
  [
    "Choose Apple silicon for M-series Macs or Intel for older Macs. Install mpv with Homebrew.",
    ["Apple silicon · DMG", "macos-aarch64.dmg"],
    ["Intel · DMG", "macos-x86_64.dmg"],
  ],
  [
    "For AppImage, allow execution in file properties. The archive requires mpv and yt-dlp.",
    ["Linux x64 · AppImage", "linux-x86_64.AppImage"],
    ["tar.gz", "linux-x86_64.tar.gz"],
  ],
  [
    "Android 8.0 or later. Supports arm64-v8a and x86_64.",
    ["Android · APK", ".apk"],
  ],
];
const systems = all("#systems button");
const agent = navigator.userAgent;
let platform = /Android/.test(agent)
  ? 3
  : /Macintosh/.test(agent)
    ? 1
    : /Linux/.test(agent)
      ? 2
      : 0;
let assets = [];
function packages(index) {
  platform = index;
  $(".guide").href = "install.html#" + systems[index].textContent.toLowerCase();
  select(systems, index);
  const [hint, ...formats] = platforms[index];
  const container = $("#packages");
  container.replaceChildren();
  for (const [label, suffix] of formats) {
    const file = assets.find((item) => item.name.endsWith(suffix));
    if (!file) continue;
    const link = document.createElement("a");
    link.href = file.browser_download_url;
    link.className = "pill primary";
    link.innerHTML = icon("download") + label;
    container.append(link);
  }
  if (!container.childElementCount) {
    const link = document.createElement("a");
    link.href = repo + "/latest";
    link.className = "pill primary";
    link.textContent = "Find " + systems[index].textContent + " on GitHub ↗";
    container.append(link);
  }
  const note = document.createElement("p");
  note.textContent = hint;
  container.append(note);
}
systems.forEach((button, i) => (button.onclick = () => packages(i)));
packages(platform);
fetch("https://api.github.com/repos/Genesfi/yt-rust/releases/latest", {
  signal: AbortSignal.timeout(6500),
})
  .then((response) => (response.ok ? response.json() : Promise.reject()))
  .then((data) => {
    assets = data.assets.filter((file) =>
      file.browser_download_url.startsWith(repo + "/download/"),
    );
    $("[data-version]").textContent = data.tag_name;
    packages(platform);
  })
  .catch(() => {
    /* The GitHub release link stays available offline or on rate limits. */
  });
