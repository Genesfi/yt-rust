// A self-contained scene preview. Audio is filtered wind noise generated on demand.
const stage = $("#stage"),
  screenBox = $("#screen"),
  canvas = $("canvas");
const ctx = canvas.getContext("2d"),
  timeline = $("#timeline");
const scenes = all(".scene");
let position = 15,
  speed = 1,
  mode = 0,
  playing = false,
  frame,
  last,
  audio,
  volume;
const reduced = matchMedia("(prefers-reduced-motion: reduce)");
function draw() {
  const w = canvas.width,
    h = canvas.height;
  ctx.clearRect(0, 0, w, h);
  const t = (position * Math.PI) / 30;
  $("#screen img").style.transform = reduced.matches
    ? "none"
    : "scale(" + (1.04 + 0.04 * Math.sin(t)) + ")";
  if (mode === 1) {
    const step = w / 92;
    for (let i = 6; i < 86; i++) {
      const amp =
        0.12 +
        0.48 * Math.abs(Math.sin(i * 0.18 + t * 4)) +
        0.4 * Math.abs(Math.cos(i * 0.7 + t * 9));
      const size = h * 0.43 * amp * Math.sin(((i - 5) * Math.PI) / 82);
      ctx.fillStyle = "hsl(" + (176 + i * 0.8) + " 88% 75%)";
      ctx.fillRect(i * step, h / 2 - size / 2, step * 0.56, size);
    }
  } else {
    ctx.fillStyle = "#fff9";
    for (let i = 1; i <= 100; i++) {
      const x = w * ((i * 0.618 + Math.sin(t + i) * 0.02) % 1);
      const y = h * ((i * 0.317 + (position / 60) * (1 + (i % 3))) % 1);
      ctx.beginPath();
      ctx.arc(x, y, 0.6 + (i % 3) * 0.45, 0, Math.PI * 2);
      ctx.fill();
    }
  }
  timeline.value = position;
  $("output").textContent =
    (position >= 60
      ? "1:00"
      : "0:" + String(Math.floor(position)).padStart(2, "0")) + " / 1:00";
}
new ResizeObserver(() => {
  canvas.width = canvas.clientWidth * 2;
  canvas.height = canvas.clientHeight * 2;
  draw();
}).observe(screenBox);
function tick(now) {
  position = Math.min(60, position + ((now - last) * speed) / 1000);
  last = now;
  draw();
  if (position >= 60) setPlaying(false);
  else frame = requestAnimationFrame(tick);
}
function setPlaying(value) {
  playing = value;
  cancelAnimationFrame(frame);
  if (playing) {
    if (position >= 60) position = 0;
    last = performance.now();
    frame = requestAnimationFrame(tick);
  }
  $("#center").hidden = playing;
  $("#play").innerHTML = icon(playing ? "pause" : "play");
  $("#play").setAttribute(
    "aria-label",
    playing ? "Pause preview" : "Play preview",
  );
  updateSound();
}
$("#try").onclick = () => setPlaying(true);
$("#center").onclick = $("#play").onclick = () => setPlaying(!playing);
timeline.oninput = () => {
  position = Number(timeline.value);
  draw();
};
$("#speed").onclick = () => {
  speed = { 1: 1.5, 1.5: 2, 2: 0.5, 0.5: 1 }[speed];
  $("#speed").textContent = speed + "×";
};
scenes.forEach(
  (button, i) =>
    (button.onclick = () => {
      mode = i;
      select(scenes, i);
      screenBox.className = ["", "audio", "night"][i];
      draw();
      if (i === 1 && !reduced.matches) setPlaying(true);
    }),
);
$("#ambient").onclick = () => {
  $("#ambient").setAttribute("aria-pressed", !stage.classList.toggle("off"));
};
$("#expand").onclick = async () => {
  if (document.fullscreenElement) return document.exitFullscreen();
  if (stage.classList.contains("big")) return stage.classList.remove("big");
  try {
    await stage.requestFullscreen();
  } catch {
    stage.classList.add("big");
  }
};
document.addEventListener("keydown", (e) => {
  if (e.key === "Escape") stage.classList.remove("big");
});
function updateSound() {
  if (!audio) return;
  const audible =
    playing && $("#sound").getAttribute("aria-pressed") === "true";
  volume.gain.setTargetAtTime(audible ? 0.18 : 0, audio.currentTime, 0.08);
}
$("#sound").onclick = () => {
  if (!audio) {
    audio = new AudioContext();
    const noise = audio.createBuffer(1, audio.sampleRate * 4, audio.sampleRate);
    const channel = noise.getChannelData(0);
    for (let i = 0; i < channel.length; i++) channel[i] = Math.random() * 2 - 1;
    const source = audio.createBufferSource();
    source.buffer = noise;
    source.loop = true;
    const filter = audio.createBiquadFilter();
    filter.frequency.value = 500;
    volume = audio.createGain();
    volume.gain.value = 0;
    source.connect(filter).connect(volume).connect(audio.destination);
    source.start();
  }
  audio.resume();
  const on = $("#sound").getAttribute("aria-pressed") !== "true";
  $("#sound").setAttribute("aria-pressed", on);
  $("#sound").setAttribute(
    "aria-label",
    on ? "Mute wind sound" : "Enable wind sound",
  );
  $("#sound").innerHTML = icon(on ? "volume" : "mute");
  if (on && !playing) setPlaying(true);
  updateSound();
};
document.addEventListener("visibilitychange", () => {
  if (document.hidden) setPlaying(false);
});
