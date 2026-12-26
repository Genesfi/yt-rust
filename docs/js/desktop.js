// Layout and control order follow topbar.rs, sidebar.rs and ui/watch.
const historyIds = new Set([0]),
  offlineIds = new Set(),
  downvotes = new Set();
let openTabs = [0, 1, 2],
  currentTab = 0,
  noticeTimer,
  sleepTimer;
function toast(text) {
  const el = $("#toast");
  el.textContent = text;
  clearTimeout(noticeTimer);
  noticeTimer = setTimeout(() => (el.textContent = ""), 3000);
}
function popup(title, content = "") {
  $("#popup strong").textContent = title;
  $("#settings").hidden = true;
  $("#popupBody").replaceChildren();
  $("#popupBody").append(content);
  $("#popup").hidden = false;
}
$("#closePopup").onclick = () => ($("#popup").hidden = true);
stage.addEventListener("keydown", (e) => {
  if (e.key === "Escape") {
    $("#closePopup").click();
    $("#playerPopup").hidden = true;
  }
});
function showTabs() {
  const container = $("#tabs");
  container.replaceChildren();
  openTabs.forEach((id, i) => {
    const tab = document.createElement("div");
    tab.className = "demoTab";
    tab.classList.toggle("selected", i === currentTab);
    const title = document.createElement("button");
    title.textContent = title.title = library[id].title;
    title.onclick = () => {
      if (i === currentTab) {
        $("#dismiss").click();
        return;
      }
      currentTab = i;
      openVideo(id);
    };
    tab.append(title);
    if (i !== currentTab) {
      const listen = document.createElement("button");
      listen.className = "glyph";
      listen.textContent = "\ue13c";
      listen.title = "Play in preview";
      listen.onclick = title.onclick;
      tab.append(listen);
    }
    if (openTabs.length > 1) {
      const close = document.createElement("button");
      close.textContent = "×";
      close.title = "Close tab";
      close.onclick = () => {
        openTabs.splice(i, 1);
        if (i < currentTab) currentTab--;
        else if (i === currentTab) {
          currentTab = Math.min(currentTab, openTabs.length - 1);
          openVideo(openTabs[currentTab]);
        }
        showTabs();
      };
      tab.append(close);
    }
    tab.draggable = true;
    tab.ondragstart = (e) => e.dataTransfer.setData("text/plain", String(i));
    tab.ondragover = (e) => e.preventDefault();
    tab.ondrop = (e) => {
      e.preventDefault();
      const from = Number(e.dataTransfer.getData("text/plain"));
      if (!Number.isInteger(from) || openTabs[from] === undefined) return;
      const active = openTabs[currentTab];
      openTabs.splice(i, 0, openTabs.splice(from, 1)[0]);
      currentTab = openTabs.indexOf(active);
      showTabs();
    };
    container.append(tab);
  });
  $("#plusTab").hidden = openTabs.length === library.length;
  const active = $(".demoTab.selected");
  if (
    active.offsetLeft < container.scrollLeft ||
    active.offsetLeft + active.offsetWidth >
      container.scrollLeft + container.clientWidth
  )
    container.scrollLeft = active.offsetLeft;
}
$("#plusTab").onclick = () => {
  const next = order.find((id) => !openTabs.includes(id));
  if (next === undefined) return;
  currentTab = openTabs.push(next) - 1;
  openVideo(next);
};
function syncDesktop(id) {
  if ($("#private").getAttribute("aria-pressed") !== "true") historyIds.add(id);
  if (openTabs.includes(id)) currentTab = openTabs.indexOf(id);
  else openTabs[currentTab] = id;
  showTabs();
  $("#suggested").replaceChildren(
    ...order.filter((n) => n !== id).map(videoCard),
  );
  $("#dislike").setAttribute("aria-pressed", downvotes.has(id));
  $("#audioToggle span").textContent = mode === 1 ? "On ›" : "Off ›";
  $("#playerPopup").hidden = true;
  $("#stats").hidden = true;
  $("#statsToggle span").textContent = "Off ›";
}
syncDesktop(0);
$("#hamburger").onclick = () => stage.classList.toggle("expanded");
$("#logoDemo").onclick = () => $("#homeDemo").click();
$("#demoBack").onclick = () =>
  stage.classList.contains("homeView")
    ? $("#dismiss").click()
    : $("#homeDemo").click();
$("#searchDemo").onsubmit = (e) => {
  e.preventDefault();
  browse(false);
};
$("#playing").onclick = () => $("#dismiss").click();
function feedView(title, ids, empty) {
  $("#homeDemo").click();
  $("#browse b").textContent = title;
  $("#feed").replaceChildren(...ids.map(videoCard));
  if (!ids.length) $("#feed").textContent = empty || "No videos yet.";
}
$("#subs").onclick = () =>
  feedView(
    "Subscriptions",
    order.filter((id) => subscriptions.has(library[id].channel)),
    "Subscribe to a demo channel to populate this feed.",
  );
$("#shortFeed").onclick = () => feedView("Shorts", order.slice(0, 3));
$("#explore").onclick = () => feedView("Trending", order.slice().reverse());
$("#recent").onclick = () => feedView("History", [...historyIds].reverse());
$("#lists").onclick = () => feedView("Playlists · Current queue", order);
$("#likes").onclick = () => feedView("Liked videos", [...liked]);
$("#offline").onclick = () =>
  feedView(
    "Downloads · Simulated",
    [...offlineIds],
    "Try Download below the player.",
  );
const chips = all("#filters button");
chips.forEach(
  (btn, i) =>
    (btn.onclick = () => {
      const ids = [
        order,
        order.slice(0, 3),
        order.filter((id) => !historyIds.has(id)),
        order.slice(1),
        order.slice().reverse(),
        [0, 2],
      ][i];
      feedView(btn.textContent, ids);
      select(chips, i);
    }),
);
select(chips, 0);
$("#homeDemo").addEventListener("click", () => select(chips, 0));
$("#prefs").onclick = () => {
  popup("Settings");
  $("#settings").hidden = false;
};
$("#account").onclick = () =>
  popup(
    "Demo account",
    "You are using a local guest profile. Changes reset when you reload the page.",
  );
$("#bell").onclick = () =>
  popup("Notifications", "Atlas Films is live · Alpine Escape");
$("#private").onclick = (e) => {
  const on = e.currentTarget.getAttribute("aria-pressed") !== "true";
  e.currentTarget.setAttribute("aria-pressed", on);
  toast(on ? "Incognito · watch history paused" : "Watch history resumed");
};
$("#pin").onclick = () => {
  const on = stage.classList.toggle("pinned");
  $("#pin").setAttribute("aria-pressed", on);
  toast(on ? "Mini player pinned to this page" : "Unpinned");
};
$("#skip").onclick = () =>
  openVideo(order[(order.indexOf(activeVideo) + 1) % order.length]);
$("#dislike").onclick = () => {
  if (downvotes.has(activeVideo)) downvotes.delete(activeVideo);
  else {
    downvotes.add(activeVideo);
    liked.delete(activeVideo);
  }
  $("#dislike").setAttribute("aria-pressed", downvotes.has(activeVideo));
  updateActions();
};
$("#like").addEventListener("click", () => {
  downvotes.delete(activeVideo);
  $("#dislike").setAttribute("aria-pressed", false);
});
$("#share").onclick = async () => {
  const url = location.href.split("#")[0] + "#demo";
  try {
    await navigator.clipboard.writeText(url);
    toast("Demo link copied");
  } catch {
    popup("Share demo", url);
  }
};
$("#downloadDemo").onclick = () => {
  const btn = document.createElement("button");
  btn.textContent = "Add to demo downloads · MP4";
  btn.onclick = () => {
    offlineIds.add(activeVideo);
    $("#closePopup").click();
    toast("Added to Offline · simulation only");
  };
  popup("Download · Demo", btn);
};
$("#moreDemo").onclick = () => panel(3);
$("#gear").onclick = () =>
  ($("#playerPopup").hidden = !$("#playerPopup").hidden);
stage.addEventListener("pointerdown", (e) => {
  if (!e.target.closest("#gear,#playerPopup")) $("#playerPopup").hidden = true;
});
$("#audioToggle").onclick = () => {
  mode = mode === 1 ? 0 : 1;
  screenBox.className = mode === 1 ? "audio" : "";
  $("#audioToggle span").textContent = mode === 1 ? "On ›" : "Off ›";
  draw();
};
$("#aspect").onclick = () => {
  const fit = stage.classList.toggle("fit");
  $("#aspect span").textContent = fit ? "Fit ›" : "Original ›";
};
$("#ambient").addEventListener(
  "click",
  () =>
    ($("#ambient span").textContent = stage.classList.contains("off")
      ? "Off ›"
      : "On ›"),
);
$("#loop").onclick = () => $("#repeat").click();
$("#repeat").onchange = () =>
  ($("#loop span").textContent = $("#repeat").checked ? "On ›" : "Off ›");
$("#autoSwitch").onclick = () => $("#autoplay").click();
$("#autoplay").onchange = () =>
  $("#autoSwitch").setAttribute("aria-pressed", $("#autoplay").checked);
$("#reset").addEventListener("click", () => {
  $("#autoplay").onchange();
  $("#repeat").onchange();
});
$("#statsToggle").onclick = () => {
  $("#stats").hidden = !$("#stats").hidden;
  $("#stats").textContent =
    "Canvas preview · " + canvas.width + " × " + canvas.height;
  $("#statsToggle span").textContent = $("#stats").hidden ? "Off ›" : "On ›";
};
$("#pip").onclick = () => $("#homeDemo").click();
$("#capture").onclick = () => {
  const shot = document.createElement("canvas");
  shot.width = canvas.width;
  shot.height = canvas.height;
  const paint = shot.getContext("2d"),
    img = $("#screen img");
  paint.filter = getComputedStyle(img).filter;
  const scale = Math.max(
    shot.width / img.naturalWidth,
    shot.height / img.naturalHeight,
  );
  paint.drawImage(
    img,
    (shot.width - img.naturalWidth * scale) * 0.29,
    (shot.height - img.naturalHeight * scale) / 2,
    img.naturalWidth * scale,
    img.naturalHeight * scale,
  );
  paint.filter = "none";
  paint.drawImage(canvas, 0, 0);
  try {
    const link = document.createElement("a");
    link.href = shot.toDataURL();
    link.download = "yt-rust-demo.png";
    link.click();
  } catch {
    popup("Screenshot", "Use your browser screenshot tool for local files.");
  }
};
$("#sleep").onclick = () => {
  const choices = document.createElement("div");
  for (const minutes of [1, 5, 15, 30, 0]) {
    const btn = document.createElement("button");
    btn.textContent = minutes ? minutes + " min" : "Off";
    btn.onclick = () => {
      clearTimeout(sleepTimer);
      if (minutes)
        sleepTimer = setTimeout(() => setPlaying(false), minutes * 60000);
      $("#closePopup").click();
      toast(minutes ? "Sleep timer · " + minutes + " min" : "Timer off");
    };
    choices.append(btn);
  }
  popup("Sleep timer", choices);
};

$("#vol").oninput = () => {
  if ($("#sound").getAttribute("aria-pressed") !== "true") $("#sound").click();
  updateSound();
};
// Use the same crop and animation as the moving scene, flipped at the seam.
function positionReflection() {
  const selected = $(".demoTab.selected");
  if (!selected) return;
  const rect = screenBox.getBoundingClientRect();
  selected.style.setProperty(
    "--mirror-offset",
    rect.left - selected.getBoundingClientRect().left + "px",
  );
  selected.style.setProperty("--mirror-width", rect.width + "px");
  selected.style.setProperty("--mirror-height", rect.height + "px");
}
new ResizeObserver(positionReflection).observe(screenBox);
new MutationObserver(positionReflection).observe($("#tabs"), {
  childList: true,
});
$("#tabs").addEventListener("scroll", positionReflection);
