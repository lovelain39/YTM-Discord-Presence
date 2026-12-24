const endpoint = "http://127.0.0.1:8765/track";

chrome.runtime.onMessage.addListener((message, sender, sendResponse) => {
  if (message?.type !== "track-update") return;

  fetch(endpoint, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({
      title: message.track?.title || "",
      artist: message.track?.artist || "",
      album: message.track?.album || "",
      artwork: message.track?.artwork || "",
      playing: Boolean(message.track?.playing),
      current_time: Number(message.track?.currentTime) || 0,
      duration: Number(message.track?.duration) || 0,
      url: sender.tab?.url || ""
    })
  })
    .then((response) => sendResponse({ ok: response.ok }))
    .catch(() => sendResponse({ ok: false, error: "Could not reach the desktop companion." }));

  return true;
});

chrome.action.onClicked.addListener(async (tab) => {
  if (tab.id && tab.url?.startsWith("https://music.youtube.com/")) {
    chrome.tabs.sendMessage(tab.id, { type: "refresh-track" });
  }
});
