// A self-contained scene preview. Audio is filtered wind noise generated on demand.
const stage = $("#stage"),
  screenBox = $("#screen"),
  canvas = $("canvas");
const ctx = canvas.getContext("2d"),
  timeline = $("#timeline");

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
  stage.style.setProperty(
    "--demo-scale",
    reduced.matches ? 1 : 1.04 + 0.04 * Math.sin(t),
  );
  if (mode === 1) {
    drawSpectrum(w, h, t);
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
  $(".controls output").textContent =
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
  const previousLine = Math.floor(position / 10);
  position = Math.min(60, position + ((now - last) * speed) / 1000);
  if (previousLine !== Math.floor(position / 10)) syncTranscript();
  last = now;
  draw();
  if (position >= 60) {
    setPlaying(false);
    ended();
  } else frame = requestAnimationFrame(tick);
}
function setPlaying(value) {
  playing = value;
  stage.classList.toggle("playing", playing);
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

$("#center").onclick = $("#play").onclick = () => setPlaying(!playing);
timeline.oninput = () => {
  position = Number(timeline.value);
  syncTranscript();
  draw();
};
$("#speed").onclick = () => {
  speed = { 1: 1.5, 1.5: 2, 2: 0.5, 0.5: 1 }[speed];
  $("#speed span").textContent = speed + "× ›";
};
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
  volume.gain.setTargetAtTime(
    audible ? (0.28 * $("#vol").value) / 100 : 0,
    audio.currentTime,
    0.08,
  );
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

// The demo contains no recorded track. Use the scene clock for a seekable spectrum.
function drawSpectrum(w, h, t) {
  const style = $("#spectrum").selectedIndex;
  const step = w / 92;
  ctx.save();
  if (style === 1 || style === 3) {
    ctx.shadowBlur = 14;
    ctx.shadowColor = "#8375ff";
  }
  if (style === 2 || style === 3) {
    for (let layer = 0; layer < (style === 2 ? 1 : 6); layer++) {
      ctx.beginPath();
      for (let i = 0; i <= 200; i++) {
        const u = i / 200;
        const y =
          Math.sin(18 * u + layer * 0.45 + 4 * t) *
            Math.sin(Math.PI * u) *
            0.16 +
          Math.cos(30 * u - 5 * t + layer * 0.27) * 0.05;
        ctx.lineTo(w * u, h * (0.5 + y));
      }
      ctx.strokeStyle = "hsl(" + (177 + layer * 16) + " 95% 68%)";
      ctx.lineWidth = 4;
      ctx.stroke();
    }
  } else {
    for (let i = 0; i < 80; i++) {
      const amp =
        0.12 +
        0.48 * Math.abs(Math.sin(i * 0.18 + t * 4)) +
        0.4 * Math.abs(Math.cos(i * 0.7 + t * 9));
      ctx.fillStyle =
        "hsl(" + (style === 5 ? 20 + i : 176 + i * 0.8) + " 88% 70%)";
      const size = h * 0.43 * amp * Math.sin(((i + 1) * Math.PI) / 81);
      const x = (i + 6) * step;
      if (style === 4) {
        ctx.save();
        ctx.translate(w / 2, h / 2);
        ctx.rotate((i * Math.PI) / 40 + t);
        ctx.fillRect(0, h * 0.125, h * 0.007, h * 0.13 * amp);
        ctx.restore();
      } else if (style === 5) {
        for (let y = 0; y < size; y += h * 0.025)
          ctx.fillRect(x, h * 0.7 - y, step * 0.75, h * 0.018);
      } else {
        ctx.fillRect(
          x,
          style === 1 ? h * 0.7 - size : h / 2 - size / 2,
          step * 0.56,
          size,
        );
      }
    }
  }
  ctx.restore();
}
$("#spectrum").onchange = draw;
