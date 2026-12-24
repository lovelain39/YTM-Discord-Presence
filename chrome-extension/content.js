(() => {
  let lastIdentity = "";
  let lastSentAt = 0;
  let lastPosition = -Infinity;
  let cachedTrackKey = "";
  let cachedPosition = 0;
  let cachedDuration = 0;
  let previousClock = null;
  let timer;

  function playerClock() {
    const label = document.querySelector("ytmusic-player-bar .time-info")?.textContent || "";
    const pair = label.match(/(\d+(?::\d{2}){1,2})\s*\/\s*(\d+(?::\d{2}){1,2})/);
    if (!pair) return null;
    const seconds = value => value.split(":").reduce((n, part) => n * 60 + Number(part), 0);
    const position = seconds(pair[1]);
    const duration = seconds(pair[2]);
    return duration > 0 && position <= duration ? { position, duration } : null;
  }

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
      "ytmusic-player-bar img.image, ytmusic-player-bar img.thumbnail-image, ytmusic-player-bar .thumbnail-image img"
    );
    const artwork = image?.currentSrc || image?.src || "";
    const media = document.querySelector("#movie_player video.html5-main-video") || document.querySelector("video, audio");
    const playButton = document.querySelector("ytmusic-player-bar #play-pause-button");
    const label = playButton?.getAttribute("aria-label")?.toLowerCase() || "";
    const playing = media
      ? !media.paused && !media.ended
      : label.includes("pause") || label.includes("пауза") || label.includes("приостановить");
    const trackKey = `${title}\u0000${artist}`;
    if (!title || media?.ended) return null;
    if (trackKey !== cachedTrackKey) {
      previousClock = cachedDuration > 0
        ? { position: cachedPosition, duration: cachedDuration }
        : null;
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

    // The displayed clock is relative to the song even when gapless
    // playback keeps the underlying media timeline running.
    const clock = playerClock() || { position: mediaPosition, duration: mediaDuration };
    if (clock.position === null || clock.duration === null) return null;
    // The title can change one render before the player clock.
    if (previousClock && previousClock.position > 2 &&
        clock.duration === previousClock.duration &&
        clock.position >= previousClock.position - 1 &&
        clock.position <= previousClock.position + 1) return null;
    previousClock = null;
    cachedDuration = clock.duration;
    if (playing || clock.position > 0 || cachedPosition === 0) cachedPosition = clock.position;
    const currentTime = Math.min(cachedPosition, cachedDuration);
    const duration = cachedDuration;
    return { title, artist, album, artwork, playing, currentTime, duration };
  }

  function clearTrack() {
    if (!lastIdentity) return;
    lastIdentity = "";
    chrome.runtime.sendMessage({ type: "track-update", track: null });
  }

  function sendTrack(force = false) {
    const track = readTrack();
    if (!track) {
      // Allow the title and player clock to settle during track changes.
      if (Date.now() - lastSentAt > 1500) clearTrack();
      return;
    }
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

  window.addEventListener("pagehide", clearTrack);
  setInterval(sendTrack, 1000);
  sendTrack();
})();
