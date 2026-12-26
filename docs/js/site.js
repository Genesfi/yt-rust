const $ = (selector) => document.querySelector(selector);
const all = (selector) => [...document.querySelectorAll(selector)];
const icons = {
  menu: "M3 6h18M3 12h18M3 18h18",
  github:
    "M9 22v-4c-4 1-4-2-6-3m12 7v-4q0-1-1-2c7-1 8-7 5-10q.6-2 0-4l-4 2q-3-1-6 0L5 2q-.6 2 0 4c-3 3-2 9 5 10q-1 1-1 2",
  down: "M5 9l7 7 7-7",
  right: "M9 6l6 6-6 6",
  download: "M12 3v12m-5-5 5 5 5-5M4 16v4h16v-4",
  play: "M6 3l14 9-14 9Z",
  pause: "M6 4h4v16H6zM14 4h4v16h-4z",
  mountain: "M2 19 9 5l4 8 3-5 6 11zM7 9l2 2 2-2",
  wave: "M3 10v4m4-8v12m5-16v20m5-15v10m4-7v4",
  moon: "M20 15A9 9 0 0 1 9 3a9 9 0 1 0 11 12Z",
  sun: "M16 12a4 4 0 1 1-8 0 4 4 0 0 1 8 0M12 2v2m0 16v2M2 12h2m16 0h2M5 5l1 1m12 12 1 1M5 19l1-1M18 6l1-1",
  expand: "M3 9V3h6m6 0h6v6m0 6v6h-6m-6 0H3v-6",
  mute: "M3 9h4l5-4v14l-5-4H3zM16 10l5 5m0-5-5 5",
  volume: "M3 9h4l5-4v14l-5-4H3zM16 9q3 3 0 6m3-9q6 6 0 12",
  window: "M2 4h20v16H2zM11 11h8v6h-8z",
  text: "M4 5h16M4 10h12M4 15h16M4 20h9",
  chat: "M3 4h18v13H8l-5 4z",
};
function icon(name) {
  const fill = ["play", "pause"].includes(name) ? "currentColor" : "none";
  return `<svg aria-hidden="true" viewBox="0 0 24 24" fill="${fill}" stroke="currentColor" stroke-width="1.8" stroke-linejoin="round" stroke-linecap="round"><path d="${icons[name]}"/></svg>`;
}
all("[data-icon]").forEach((el) => (el.innerHTML = icon(el.dataset.icon)));
function select(group, index) {
  group.forEach((button, i) =>
    button.setAttribute("aria-pressed", i === index),
  );
}
function menu(open) {
  $("#nav").classList.toggle("open", open);
  $("#menu").setAttribute("aria-expanded", open);
}
$("#menu").onclick = () => menu(!$("#nav").classList.contains("open"));
$("#nav").onclick = () => menu(false);
const shots = {
  "watch-ambilight": "Watch with Ambilight",
  "audio-visualizer": "Audio visualizer",
  "playlists-hero": "Playlists",
  "settings-appearance": "Appearance",
  "shorts-reel": "Shorts",
  "player-settings": "Player settings",
  "live-chat": "Live chat",
  "home-mini-player": "Mini player",
  "transcript-ai-cut": "Transcript and AI Cut",
  "windows-floating-pip": "Floating player",
  "settings-diagnostics": "Diagnostics",
};
const keys = Object.keys(shots);
const gallery = $("#gallery");
const viewer = $("dialog");
let current = 0;
function showShot(index) {
  current = (index + keys.length) % keys.length;
  const key = keys[current];
  $("dialog img").src = "media/" + key + ".jpg";
  $("dialog img").alt = shots[key];
  $("dialog span").textContent = shots[key];
  if (!viewer.open) viewer.showModal();
}
keys.forEach((key, i) => {
  const card = document.createElement("button");
  card.innerHTML = `<img loading="lazy" alt="" src="media/${key}.jpg">${shots[key]} ↗`;
  card.onclick = () => showShot(i);
  gallery.append(card);
});
function slide(dir) {
  const end = gallery.scrollWidth - gallery.clientWidth;
  let left = gallery.scrollLeft + dir * (gallery.firstChild.offsetWidth + 20);
  if (dir > 0 && gallery.scrollLeft >= end - 1) left = 0;
  if (dir < 0 && gallery.scrollLeft <= 1) left = end;
  gallery.scrollTo({
    left,
    behavior: matchMedia("(prefers-reduced-motion: reduce)").matches
      ? "auto"
      : "smooth",
  });
}
$("#prev").onclick = () => slide(-1);
$("#next").onclick = () => slide(1);
const [closeViewer, back, forward] = all("dialog button");
closeViewer.onclick = () => viewer.close();
back.onclick = () => showShot(current - 1);
forward.onclick = () => showShot(current + 1);
document.addEventListener("keydown", (e) => {
  if (e.key === "Escape") menu(false);
  if (!viewer.open) return;
  if (e.key === "ArrowRight") forward.click();
  if (e.key === "ArrowLeft") back.click();
});
const options = all("#options button");
options.forEach(
  (button, i) =>
    (button.onclick = () => {
      select(options, i);
      const key = button.dataset.shot;
      $("#featureShot img").src = "media/" + key + ".jpg";
      $("#featureShot img").alt = shots[key];
    }),
);
$("#featureShot").onclick = () =>
  showShot(keys.indexOf($("#options [aria-pressed=true]").dataset.shot));
if (location.hash === "#visualizer") $("#visualizer").click();
const samples = all("#samples button");
samples.forEach(
  (button, i) =>
    (button.onclick = () => {
      select(samples, i);
      $(".meter strong").textContent = ["223", "200–300", "356"][i] + " MB";
      $(".track div").style.width = [37, 50, 59][i] + "%";
      $("#measure").textContent = [
        "Idle working set",
        "Typical working set",
        "Average working set · 529 MB peak",
      ][i];
    }),
);
