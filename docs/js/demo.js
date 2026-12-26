// All sample data and actions stay in memory for this visit.
const library = [
  {
    title: "Alpine Escape · Above the clouds",
    channel: "Atlas Films",
    scene: 0,
    lines: [
      "Our trail starts beside the pines.",
      "The clouds open over the valley.",
      "Look for the reflection below.",
      "We stop at the ridge to catch the light.",
      "The lake turns turquoise in the sun.",
      "Time to head back to camp.",
    ],
  },
  {
    title: "Wind study · Mountain air",
    channel: "Field Notes",
    scene: 1,
    lines: [
      "A gentle breeze",
      "Wind through the trees",
      "A gust rolls in",
      "The forest settles",
      "Soft wind over snow",
      "The last echoes",
    ],
  },
  {
    title: "Nightfall · The last light",
    channel: "Atlas Films",
    scene: 2,
    lines: [
      "Dusk falls over the lake.",
      "The peaks slip into shadow.",
      "The first stars appear.",
      "We wait in the quiet.",
      "Snow falls in the dark.",
      "The night sky takes over.",
    ],
  },
  {
    title: "Polar glow · Aurora study",
    channel: "Light Lab",
    scene: 2,
    tone: "polar",
    lines: [
      "The northern sky",
      "A ribbon of green",
      "Light above the ridge",
      "The sky shimmers",
      "A quiet valley",
      "The glow fades",
    ],
  },
  {
    title: "Sunset · The golden hour",
    channel: "Field Notes",
    scene: 0,
    tone: "gold",
    lines: [
      "Evening light",
      "Warm reflections",
      "The final climb",
      "Shadows grow longer",
      "Amber skies",
      "After sunset",
    ],
  },
  {
    title: "Sound waves · Violet spectrum",
    channel: "Light Lab",
    scene: 1,
    tone: "purple",
    lines: ["Air", "Pulse", "Spectrum", "Resonance", "Motion", "Rest"],
  },
];
const savedVideos = new Set(),
  liked = new Set(),
  subscriptions = new Set();
let activeVideo = 0,
  order = library.map((_, i) => i),
  savedOnly = false;
const views = all(".views button");
function panel(index) {
  stage.classList.remove("theater");
  $("#wide").setAttribute("aria-pressed", false);
  select(views, index);
  all(".panel").forEach((el, i) => (el.hidden = i !== index));
  if (index === 0) $("#messages").scrollTop = $("#messages").scrollHeight;
}
views.forEach((button, i) => (button.onclick = () => panel(i)));
$("#wide").onclick = () =>
  $("#wide").setAttribute("aria-pressed", stage.classList.toggle("theater"));
$("#prefs").onclick = () => panel(3);
function updateActions() {
  const channel = library[activeVideo].channel;
  for (const [selector, set, key, yes, no] of [
    ["#like", liked, activeVideo, "♥ Liked", "♡ Like"],
    ["#save", savedVideos, activeVideo, "✓ Saved", "+ Save"],
    ["#subscribe", subscriptions, channel, "Subscribed", "Subscribe"],
  ]) {
    const el = $(selector);
    el.textContent = set.has(key) ? yes : no;
    el.setAttribute("aria-pressed", set.has(key));
    el.onclick = () => {
      if (set.has(key)) set.delete(key);
      else set.add(key);
      updateActions();
      if (selector === "#like" && set.has(key)) burst("❤️");
    };
  }
}
function videoCard(id) {
  const video = library[id],
    card = document.createElement("button");
  card.className = "videoCard";
  card.dataset.tone = video.tone || ["day", "audio", "night"][video.scene];
  card.innerHTML = `<span class="thumb"><img src="media/alpine.webp" alt=""><b>1:00</b></span><span>${video.title}<small>${video.channel}</small></span>`;
  card.onclick = () => openVideo(id);
  return card;
}
function renderQueue() {
  const list = $("#queue");
  list.replaceChildren();
  order.forEach((id, i) => {
    const row = document.createElement("div");
    row.className = "queueItem";
    const card = videoCard(id);
    card.setAttribute("aria-current", id === activeVideo);
    row.append(card);
    for (const dir of [-1, 1]) {
      const move = document.createElement("button");
      move.textContent = dir < 0 ? "↑" : "↓";
      move.setAttribute(
        "aria-label",
        "Move " + library[id].title + (dir < 0 ? " up" : " down"),
      );
      move.disabled = order[i + dir] === undefined;
      move.onclick = () => {
        [order[i], order[i + dir]] = [order[i + dir], order[i]];
        renderQueue();
      };
      row.append(move);
    }
    list.append(row);
  });
}
function browse(saved) {
  savedOnly = saved;
  const watch = $(".watch");
  if (!watch.classList.contains("browsing"))
    watch.style.minHeight = watch.offsetHeight + "px";
  watch.classList.add("browsing");
  $("#browse").hidden = false;
  $("#browse b").textContent = saved ? "Saved" : "Home";
  const feed = $("#feed");
  feed.replaceChildren();
  const term = $("#query").value.trim().toLowerCase();
  library.forEach((v, id) => {
    if (
      (!saved || savedVideos.has(id)) &&
      (v.title + " " + v.channel).toLowerCase().includes(term)
    )
      feed.append(videoCard(id));
  });
  if (!feed.childElementCount)
    feed.textContent =
      saved && !savedVideos.size
        ? "Save a video to see it here."
        : "No results. Try “Atlas” or “Wind”.";
}
$("#homeDemo").onclick = () => {
  $("#query").value = "";
  browse(false);
};
$("#saved").onclick = () => {
  $("#query").value = "";
  browse(true);
};
$("#query").oninput = () => browse(savedOnly);
$("#dismiss").onclick = () => {
  $(".watch").classList.remove("browsing");
  $(".watch").style.minHeight = "";
  $("#browse").hidden = true;
  $("#query").value = "";
  savedOnly = false;
};
function syncTranscript() {
  const line = Math.min(5, Math.floor(position / 10));
  $("#subtitles").textContent = library[activeVideo].lines[line];
  all("#words button").forEach((el) =>
    el.setAttribute("aria-current", Number(el.dataset.line) === line),
  );
}
function transcript() {
  const list = $("#words div");
  list.replaceChildren();
  library[activeVideo].lines.forEach((line, i) => {
    if (!line.toLowerCase().includes($("#words input").value.toLowerCase()))
      return;
    const entry = document.createElement("button");
    entry.dataset.line = i;
    entry.innerHTML = `<time>0:${i}0</time>${line}`;
    entry.onclick = () => {
      position = i * 10;
      draw();
      setPlaying(true);
      syncTranscript();
    };
    list.append(entry);
  });
  if (!list.childElementCount) list.textContent = "No matching lines.";
  syncTranscript();
}
$("#words input").oninput = transcript;
function openVideo(id) {
  $("#dismiss").click();
  activeVideo = id;
  const v = library[id];
  mode = v.scene;
  select(scenes, mode);
  stage.dataset.tone = v.tone || "";
  screenBox.className = ["", "audio", "night"][mode];
  $("#now").textContent = v.title;
  $("#channel").textContent = v.channel;
  $(".portrait").textContent = v.channel[0];
  $("#words input").value = "";
  position = 0;
  updateActions();
  renderQueue();
  transcript();
  draw();
  setPlaying(true);
}
scenes.forEach((button, i) => (button.onclick = () => openVideo(i)));
function ended() {
  if ($("#repeat").checked) {
    position = 0;
    setPlaying(true);
  } else if ($("#autoplay").checked)
    openVideo(order[(order.indexOf(activeVideo) + 1) % order.length]);
}
$("#cc").onclick = () => {
  $("#subtitles").hidden = !$("#subtitles").hidden;
  $("#cc").setAttribute("aria-pressed", !$("#subtitles").hidden);
  $("#captions").checked = !$("#subtitles").hidden;
  syncTranscript();
};
$("#captions").onchange = () => $("#cc").click();
$("#glow").onchange = () => $("#ambient").click();
$("#ambient").addEventListener(
  "click",
  () => ($("#glow").checked = !stage.classList.contains("off")),
);
$("#strength").oninput = (e) =>
  stage.style.setProperty("--strength", e.target.value / 100);
$("#accent").oninput = (e) => stage.style.setProperty("--sky", e.target.value);
$("#reset").onclick = () => {
  if (!$("#glow").checked) $("#ambient").click();
  if ($("#captions").checked) $("#cc").click();
  $("#autoplay").checked = $("#repeat").checked = false;
  for (const el of all("#strength,#accent")) {
    el.value = el.defaultValue;
    el.dispatchEvent(new Event("input"));
  }
};
screenBox.onclick = (e) => {
  if (e.target === canvas) setPlaying(!playing);
};
stage.addEventListener("keydown", (e) => {
  if (e.target.matches("input,select,textarea")) return;
  if (e.key.toLowerCase() === "k") setPlaying(!playing);
  if (e.key.toLowerCase() === "m") $("#sound").click();
  if (["ArrowLeft", "ArrowRight"].includes(e.key)) {
    e.preventDefault();
    position = Math.max(
      0,
      Math.min(60, position + (e.key === "ArrowLeft" ? -5 : 5)),
    );
    draw();
    syncTranscript();
  }
});
$("#try").onclick = () => {
  openVideo(0);
  panel(0);
};
renderQueue();
transcript();
updateActions();
if (!reduced.matches) {
  const observer = new IntersectionObserver(
    (entries) => {
      for (const entry of entries)
        if (entry.isIntersecting) {
          entry.target.classList.add("entered");
          observer.unobserve(entry.target);
        }
    },
    { threshold: 0.08 },
  );
  all(".block").forEach((el) => observer.observe(el));
}

$("#restore").onclick = () => $("#dismiss").click();
