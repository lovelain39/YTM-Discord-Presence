"""Discord Rich Presence service shared by the tray and console launchers."""

import json
import logging
import sys
import threading
import time
from http.server import BaseHTTPRequestHandler, HTTPServer
from pathlib import Path

from pypresence import Presence
from pypresence.types import ActivityType, StatusDisplayType
from pypresence import baseclient as _pypresence_baseclient

DEFAULT_CLIENT_ID = "1536147344884629594"
CONFIG_PATH = Path(__file__).with_name("config.json")


def _load_client_id():
    try:
        client_id = str(json.loads(CONFIG_PATH.read_text(encoding="utf-8")).get("client_id", ""))
        if client_id.isdigit() and 17 <= len(client_id) <= 20:
            return client_id
    except (OSError, ValueError, TypeError):
        pass
    return DEFAULT_CLIENT_ID


CLIENT_ID = _load_client_id()
PORT = 8765
RPC_REFRESH_SECONDS = 15
RPC_RECONNECT_COOLDOWN_SECONDS = 30
logger = logging.getLogger("ytm_discord_presence")


_original_get_ipc_path = _pypresence_baseclient.get_ipc_path


def _get_ipc_path_with_windows_fallback(pipe=None):
    if sys.platform == "win32":
        # Try the documented pipe names directly. Directory enumeration can
        # miss Phoenix or additional account pipes on some Windows installs.
        pipe_number = 0 if pipe is None else pipe
        return rf"\\?\pipe\discord-ipc-{pipe_number}"
    return _original_get_ipc_path(pipe)


_pypresence_baseclient.get_ipc_path = _get_ipc_path_with_windows_fallback


def _connect_discord_rpc():
    last_error = None
    pipe_numbers = range(10) if sys.platform == "win32" else (None,)
    for pipe_number in pipe_numbers:
        rpc = Presence(CLIENT_ID, pipe=pipe_number)
        try:
            rpc.connect()
            return rpc
        except Exception as exc:
            last_error = exc
            try:
                rpc.close()
            except Exception:
                pass

    raise RuntimeError(
        "Не найден локальный канал Discord Rich Presence. Открой настольный "
        "Discord, дождись полной загрузки и перезапусти компаньон. Discord в браузере не подходит."
    ) from last_error


class PresenceService:
    def __init__(self):
        self.rpc = None
        self.server = None
        self.server_thread = None
        self.lock = threading.RLock()
        self.active = False
        self.last_error = ""
        self._last_logged_track = None
        self._last_activity_identity = None
        self._last_playing = None
        self._last_rpc_start = None
        self._last_paused_position = None
        self._last_rpc_update_at = 0.0
        self._rpc_retry_after = 0.0

    def update_rpc(self, payload):
        """Publish an activity, reconnecting once if Discord restarted."""
        with self.lock:
            if not self.active:
                return False
            now = time.monotonic()
            if now < self._rpc_retry_after:
                return False
            rpc = self.rpc
            if rpc is None:
                raise RuntimeError("Discord RPC is not connected")
            try:
                rpc.update(**payload)
                self._rpc_retry_after = 0.0
                return True
            except Exception:
                logger.warning("Discord RPC connection was lost; reconnecting")
                try:
                    rpc.close()
                except Exception:
                    pass

            replacement = _connect_discord_rpc()
            try:
                replacement.update(**payload)
            except Exception:
                self._rpc_retry_after = time.monotonic() + RPC_RECONNECT_COOLDOWN_SECONDS
                logger.exception("Could not reconnect to Discord RPC")
                try:
                    replacement.close()
                except Exception:
                    pass
                return False
            self.rpc = replacement
            self._rpc_retry_after = 0.0
            return True

    def start(self):
        with self.lock:
            if self.active:
                return True
            if not CLIENT_ID:
                self.last_error = "Не задан ID приложения Discord"
                return False

            try:
                rpc = _connect_discord_rpc()
                server = HTTPServer(("127.0.0.1", PORT), TrackHandler)
                server.service = self
                server_thread = threading.Thread(
                    target=server.serve_forever,
                    name="ytm-presence-http",
                    daemon=True,
                )
                server_thread.start()
            except Exception as exc:
                self.last_error = str(exc)
                try:
                    rpc.close()
                except Exception:
                    pass
                logger.exception("Не удалось включить компаньон")
                return False

            self.rpc = rpc
            self.server = server
            self.server_thread = server_thread
            self.active = True
            self.last_error = ""
            self._last_logged_track = None
            self._last_activity_identity = None
            self._last_playing = None
            self._last_rpc_start = None
            self._last_paused_position = None
            self._last_rpc_update_at = 0.0
            self._rpc_retry_after = 0.0
            logger.info("Компаньон включён, HTTP-порт %s", PORT)
            return True

    def stop(self):
        with self.lock:
            server = self.server
            thread = self.server_thread
            rpc = self.rpc
            self.active = False
            self.server = None
            self.server_thread = None
            self.rpc = None

        if server is not None:
            try:
                server.shutdown()
            finally:
                server.server_close()
            if thread is not None and thread.is_alive():
                thread.join(timeout=3)

        if rpc is not None:
            try:
                rpc.clear()
            except Exception:
                logger.exception("Не удалось очистить Discord Presence")
            try:
                rpc.close()
            except Exception:
                logger.exception("Не удалось закрыть Discord RPC")
        logger.info("Компаньон выключен")


class TrackHandler(BaseHTTPRequestHandler):
    def log_message(self, _format, *_args):
        pass

    def do_OPTIONS(self):
        self.send_response(204)
        self.send_header("Access-Control-Allow-Origin", self.headers.get("Origin", "null"))
        self.send_header("Access-Control-Allow-Methods", "POST, OPTIONS")
        self.send_header("Access-Control-Allow-Headers", "Content-Type")
        self.end_headers()

    def do_POST(self):
        if self.path != "/track":
            self.send_error(404)
            return

        origin = self.headers.get("Origin", "")
        if not origin.startswith("chrome-extension://"):
            self.send_error(403, "Chrome extension origin required")
            return

        service = self.server.service
        try:
            size = int(self.headers.get("Content-Length", "0"))
            data = json.loads(self.rfile.read(min(size, 16_384)))
            title = str(data.get("title", ""))[:128]
            artist = str(data.get("artist", ""))[:128]
            album = str(data.get("album", ""))[:128]
            artwork = str(data.get("artwork", ""))
            playing = bool(data.get("playing", False))
            current_time = max(0, int(float(data.get("current_time", 0))))
            duration = max(0, int(float(data.get("duration", 0))))

            with service.lock:
                rpc = service.rpc
                if not service.active or rpc is None:
                    self.send_error(503, "Presence is disabled")
                    return
                if not title:
                    rpc.clear()
                    service._last_activity_identity = None
                    service._last_playing = None
                    service._last_rpc_start = None
                    service._last_paused_position = None
                else:
                    now = time.time()
                    identity = (title, artist, album, artwork, duration)
                    start = int(now) - current_time if duration > 0 else None
                    state = artist or None
                    if not playing:
                        position_text = _format_time(current_time)
                        duration_text = _format_time(duration) if duration > 0 else "?"
                        suffix = f" • Пауза {position_text} / {duration_text}"
                        state = (artist[: max(0, 128 - len(suffix))] + suffix)[:128]

                    activity_changed = (
                        identity != service._last_activity_identity
                        or playing != service._last_playing
                    )
                    if playing:
                        seeked = (
                            start is not None
                            and service._last_rpc_start is not None
                            and abs(start - service._last_rpc_start) >= 2
                        )
                        refresh_due = (
                            now - service._last_rpc_update_at >= RPC_REFRESH_SECONDS
                        )
                        should_update = activity_changed or seeked or refresh_due
                    else:
                        paused_seeked = (
                            service._last_paused_position is not None
                            and abs(current_time - service._last_paused_position) >= 2
                        )
                        should_update = activity_changed or paused_seeked

                    if should_update:
                        if not playing:
                            # Hide the entire activity while paused. If the
                            # activity stayed visible without timestamps,
                            # Discord would replace the track bar with its own
                            # elapsed timer. The activity returns on resume.
                            rpc.clear()
                            service._last_activity_identity = identity
                            service._last_playing = False
                            service._last_rpc_start = None
                            service._last_paused_position = current_time
                            service._last_rpc_update_at = now

                            log_identity = (title, artist, duration, playing)
                            if log_identity != service._last_logged_track:
                                logger.info("Пауза: %s — %s (%s с)",
                                            title, artist or "артист не найден", duration)
                                service._last_logged_track = log_identity

                            self.send_response(204)
                            self.send_header("Access-Control-Allow-Origin", origin)
                            self.end_headers()
                            return

                        payload = {
                            "activity_type": ActivityType.LISTENING,
                            "status_display_type": StatusDisplayType.DETAILS,
                            "name": "Youtube Music",
                            "details": title,
                            "state": state,
                        }

                        if duration > 0 and playing:
                            payload["start"] = start
                            payload["end"] = start + duration

                        if artwork.startswith("https://"):
                            payload["large_image"] = artwork
                            if album:
                                payload["large_text"] = album
                        if not service.update_rpc(payload):
                            self.send_response(204)
                            self.send_header("Access-Control-Allow-Origin", origin)
                            self.end_headers()
                            return
                        service._last_activity_identity = identity
                        service._last_playing = playing
                        service._last_rpc_start = start if playing else None
                        service._last_paused_position = current_time if not playing else None
                        service._last_rpc_update_at = now

                        log_identity = (title, artist, duration, playing)
                        if log_identity != service._last_logged_track:
                            logger.info("Трек: %s — %s (%s с), playing=%s",
                                        title, artist or "артист не найден", duration, playing)
                            service._last_logged_track = log_identity

            self.send_response(204)
            self.send_header("Access-Control-Allow-Origin", origin)
            self.end_headers()
        except Exception as exc:
            logger.exception("Не удалось обновить Discord Presence: %s", exc)
            self.send_error(400, "Invalid track update")


def _format_time(seconds):
    seconds = max(0, int(seconds))
    minutes, seconds = divmod(seconds, 60)
    if minutes >= 60:
        hours, minutes = divmod(minutes, 60)
        return f"{hours}:{minutes:02}:{seconds:02}"
    return f"{minutes}:{seconds:02}"


def main():
    logging.basicConfig(level=logging.INFO, format="%(message)s")
    service = PresenceService()
    if not service.start():
        raise SystemExit(service.last_error or "Не удалось подключиться к Discord")
    print(f"Компаньон запущен на http://127.0.0.1:{PORT}; Ctrl+C для остановки", flush=True)
    try:
        while service.active:
            time.sleep(1)
    except KeyboardInterrupt:
        pass
    finally:
        service.stop()


if __name__ == "__main__":
    main()


