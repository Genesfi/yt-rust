// Demo chat is entirely local. Render messages as text, never HTML.
const logBox = $("#messages"),
  message = $("#message"),
  picker = $("#picker");
const reactions = ["❤️", "🔥", "😂", "👏", "😍", "💯"];
const emojiList = [
  ["🏔️", "mountain gunung"],
  ["⛺", "camp tent"],
  ["🌲", "pine tree"],
  ["🌄", "sunrise"],
  ["🌊", "wave"],
  ["🌌", "sky night"],
  ["❄️", "snow"],
  ["🦊", "fox"],
  ["❤️", "love heart cinta"],
  ["🔥", "fire api"],
  ["😂", "laugh haha"],
  ["👏", "clap"],
  ["😍", "heart eyes"],
  ["💯", "100"],
  ["🥹", "tears"],
  ["🤣", "lol laugh"],
  ["😁", "grin"],
  ["😊", "smile"],
  ["🥰", "love"],
  ["😎", "cool"],
  ["💙", "blue heart"],
  ["🤩", "star"],
  ["🤯", "mind blown"],
  ["😢", "cry"],
  ["👍", "thumb up"],
  ["🙌", "hands"],
  ["🙏", "thanks"],
  ["🫶", "heart hands"],
  ["🚀", "rocket"],
  ["✨", "sparkles"],
  ["🎉", "party"],
  ["🌈", "rainbow"],
  ["🎧", "headphones"],
  ["🐈", "cat"],
  ["🦋", "butterfly"],
  ["🌻", "sunflower"],
  ["🍿", "popcorn"],
  ["☕", "coffee"],
  ["😴", "sleep"],
  ["👋", "wave hello"],
];
const sampleChat = [
  ["naya", "That light on the ridge 😍"],
  ["rio", "Anyone watching from Jakarta?"],
  ["mae", "The reflection is unreal 🏔️"],
  ["kai", "Headphones on 🎧"],
  ["dev", "Try the night tab!"],
  ["luna", "Hello from Bandung 👋"],
  ["noah", "This is my new study break."],
  ["bea", "💙💙💙"],
  ["tari", "Can we stay here a little longer?"],
  ["sam", "I love the colors ✨"],
  ["nico", "Watch the sky at 0:42"],
  ["arin", "That view 🔥"],
];
const historyRows = [],
  recent = [];
let category = 0,
  cursor = 0,
  paused = false;
const filter = $(".chatHead select");
function burst(symbol) {
  if (reduced.matches) return;
  const el = document.createElement("span");
  el.textContent = symbol;
  el.style.left = 55 + Math.random() * 35 + "%";
  $("#bursts").append(el);
  el.onanimationend = () => el.remove();
}
function appendRow([name, body]) {
  const row = document.createElement("div"),
    badge = document.createElement("b"),
    avatar = document.createElement("span");
  avatar.textContent = name[0].toUpperCase();
  avatar.style.background =
    "hsl(" + ((name.charCodeAt(0) * 39) % 360) + " 42% 39%)";
  badge.textContent = "@" + name;
  const content = document.createElement("div");
  content.append(badge, " ", body);
  row.append(avatar, content);
  logBox.append(row);
}
function permitted(row) {
  return (
    filter.selectedIndex === 1 ||
    row[0] === "you" ||
    (filter.selectedIndex === 0 && row[0] !== "bea")
  );
}
function addMessage(row) {
  const follow =
    logBox.scrollHeight - logBox.clientHeight - logBox.scrollTop < 45 ||
    row[0] === "you";
  historyRows.push(row);
  if (historyRows.length > 100) {
    const removed = historyRows.shift();
    if (permitted(removed)) logBox.firstChild?.remove();
  }
  if (permitted(row)) appendRow(row);
  if (follow) logBox.scrollTop = logBox.scrollHeight;
}
filter.onchange = () => {
  logBox.replaceChildren();
  historyRows.filter(permitted).forEach(appendRow);
  logBox.scrollTop = logBox.scrollHeight;
};
$("#hold").onclick = () => {
  paused = !paused;
  $("#hold").textContent = paused ? "Resume" : "Pause";
  $("#hold").setAttribute("aria-pressed", paused);
};
for (let i = 0; i < 7; i++) addMessage(sampleChat[cursor++]);
let visible = false;
new IntersectionObserver(
  (entries) => (visible = entries[0].isIntersecting),
).observe($("#chat"));
setInterval(() => {
  if (
    !visible ||
    paused ||
    document.hidden ||
    !picker.hidden ||
    (!playing && reduced.matches)
  )
    return;
  addMessage(sampleChat[cursor++ % sampleChat.length]);
  if (playing && cursor % 2 === 0) burst(reactions[cursor % reactions.length]);
}, 3600);
function refreshComposer() {
  $("#count").textContent = message.value.length + "/200";
  $("#send").disabled = !message.value.trim();
}
message.oninput = refreshComposer;
function showPicker(show) {
  picker.hidden = !show;
  $("#smile").setAttribute("aria-expanded", show);
  if (show) $("#findEmoji").focus({ preventScroll: true });
}
$("#smile").onclick = () => showPicker(picker.hidden);
document.addEventListener("pointerdown", (e) => {
  if (!e.target.closest("#compose")) showPicker(false);
});
$("#compose").onkeydown = (e) => {
  if (e.key === "Escape") {
    showPicker(false);
    message.focus();
  }
};
function send(body) {
  addMessage(["you", body]);
  const symbol = emojiList.find(([symbol]) => body.includes(symbol));
  if (symbol) burst(symbol[0]);
}
$("#compose").onsubmit = (e) => {
  e.preventDefault();
  if (!message.value.trim() || !picker.hidden) return;
  send(message.value.trim());
  message.value = "";
  refreshComposer();
  message.focus({ preventScroll: true });
};
function emojiButton(symbol, description, action) {
  const button = document.createElement("button");
  button.type = "button";
  button.title = description;
  button.textContent = symbol;
  button.onclick = action;
  return button;
}
reactions.forEach((symbol) =>
  $("#quick").append(emojiButton(symbol, "Send " + symbol, () => send(symbol))),
);
const categories = all(".categories button");
function populate() {
  select(categories, category);
  const choices = $("#choices");
  choices.replaceChildren();
  const query = $("#findEmoji").value.toLowerCase();
  const entries = [
    emojiList,
    emojiList.slice(0, 8),
    emojiList.slice(8),
    recent,
  ][category];
  entries
    .filter((item) => item.join(" ").includes(query))
    .forEach((item) => {
      const [symbol, label] = item;
      choices.append(
        emojiButton(symbol, label, () => {
          if (message.value.length + symbol.length > 200) return;
          message.setRangeText(
            symbol,
            message.selectionStart,
            message.selectionEnd,
            "end",
          );
          if (recent.includes(item)) recent.splice(recent.indexOf(item), 1);
          recent.unshift(item);
          refreshComposer();
          showPicker(false);
          populate();
          message.focus({ preventScroll: true });
        }),
      );
    });
  if (!choices.childElementCount)
    choices.textContent = category === 3 ? "No recent emoji" : "No results";
}
categories.forEach(
  (button, i) =>
    (button.onclick = () => {
      category = i;
      populate();
    }),
);
$("#findEmoji").oninput = populate;
populate();
