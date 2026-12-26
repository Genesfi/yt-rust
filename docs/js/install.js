const panels = [...document.querySelectorAll("details")];
function openPlatform() {
  const active =
    panels.find((panel) => panel.id === location.hash.slice(1)) || panels[0];
  panels.forEach((panel) => (panel.open = panel === active));
}
openPlatform();
window.addEventListener("hashchange", openPlatform);
panels.forEach((panel) =>
  panel.addEventListener("toggle", () => {
    if (!panel.open) return;
    panels.forEach((other) => {
      if (other !== panel) other.open = false;
    });
    history.replaceState(null, "", "#" + panel.id);
  }),
);
document.querySelectorAll("pre").forEach((block) => {
  const button = document.createElement("button");
  button.textContent = "Copy";
  block.append(button);
  button.onclick = async () => {
    try {
      await navigator.clipboard.writeText(
        block.querySelector("code").textContent,
      );
      button.textContent = "Copied";
    } catch {
      const range = document.createRange();
      range.selectNodeContents(block.querySelector("code"));
      getSelection().removeAllRanges();
      getSelection().addRange(range);
      button.textContent = "Selected";
    }
    setTimeout(() => (button.textContent = "Copy"), 1800);
  };
});
