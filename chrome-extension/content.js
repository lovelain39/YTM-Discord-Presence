(() => {
  let lastIdentity = "";
  let lastSentAt = 0;
  let lastPosition = -Infinity;
  let cachedTrackKey = "";
  let cachedPosition = 0;
  let cachedDuration = 0;
  let timer;

  function textFrom(selectors) {
    for (const selector of selectors) {
      const element = document.querySelector(selector);
      const value = element?.textContent?.trim();
      if (value) return value;
    }
    return "";
  }

  function readTrack() {
    const title = textFrom([
      "ytmusic-player-bar .title",
      "ytmusic-player-bar [aria-label='Song']",
      "ytmusic-player-bar .content-info-wrapper .title"
    ]);
    const artist = textFrom([
      "ytmusic-player-bar .byline a",
      "ytmusic-player-bar .byline"
    ]);
    const album = textFrom(["ytmusic-player-bar .album"]);
    const image = document.querySelector(
      "ytmusic-player-bar img.image, ytmusic-player-bar .thumbnail-image"
    );
    const artwork = image?.src || "";
    const media = document.querySelector("video, audio");
    const playButton = document.querySelector("ytmusic-player-bar #play-pause-button");
    const label = playButton?.getAttribute("aria-label")?.toLowerCase() || "";
    const playing = media
      ? !media.paused && !media.ended
      : label.includes("pause") || label.includes("пауза") || label.includes("приостановить");
    const trackKey = `${title}\u0000${artist}`;
    if (trackKey !== cachedTrackKey) {
      cachedTrackKey = trackKey;
      cachedPosition = 0;
      cachedDuration = 0;
    }

    const mediaPosition = Number.isFinite(media?.currentTime)
      ? Math.max(0, Math.floor(media.currentTime))
      : null;
    const mediaDuration = Number.isFinite(media?.duration) && media.duration > 0
      ? Math.floor(media.duration)
      : null;

    if (mediaDuration !== null) cachedDuration = mediaDuration;
    if (mediaPosition !== null && (playing || mediaPosition > 0 || cachedPosition === 0)) {
      cachedPosition = mediaPosition;
    }

    // Some YTM player builds briefly report 0/NaN after pausing or replacing
    // their media element. Keep the last valid paused position and duration.
    const currentTime = cachedPosition;
    const duration = cachedDuration;

    if (!title) return null;
    return { title, artist, album, artwork, playing, currentTime, duration };
  }

  function sendTrack(force = false) {
    const track = readTrack();
    if (!track) return;
    const identity = JSON.stringify({
      title: track.title,
      artist: track.artist,
      album: track.album,
      artwork: track.artwork,
      playing: track.playing
    });
    const now = Date.now();
    const identityChanged = identity !== lastIdentity;
    const positionAdvanced = Math.abs(track.currentTime - lastPosition) >= 1;
    if (!force && !identityChanged && !positionAdvanced && now - lastSentAt < 900) return;

    lastIdentity = identity;
    lastSentAt = now;
    lastPosition = track.currentTime;
    chrome.runtime.sendMessage({ type: "track-update", track });
  }

  function scheduleRead() {
    clearTimeout(timer);
    timer = setTimeout(sendTrack, 250);
  }

  new MutationObserver(scheduleRead).observe(document.documentElement, {
    subtree: true,
    childList: true,
    characterData: true,
    attributes: true,
    attributeFilter: ["aria-label", "src"]
  });

  chrome.runtime.onMessage.addListener((message) => {
    if (message?.type === "refresh-track") {
      lastIdentity = "";
      sendTrack(true);
    }
  });

  setInterval(sendTrack, 1000);
  sendTrack();
})();
