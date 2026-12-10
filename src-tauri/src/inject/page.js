// Injected into soundcloud.com (main frame only) at document start.
// Theme and preference placeholders are filled in by lib.rs.
(() => {
    if (window.top !== window || window.__scx) return;

    const invoke = (cmd, args) => {
        const ipc = window.__TAURI_INTERNALS__;
        return ipc ? ipc.invoke(cmd, args).catch(() => {}) : Promise.resolve();
    };
    const $ = (selector) => document.querySelector(selector);

    // ---- Theme -------------------------------------------------------------
    let dark = __SCX_DARK__;
    let autoTheme = __SCX_AUTO_THEME__;
    let notifications = __SCX_NOTIFICATIONS__;
    let accent = __SCX_ACCENT__;
    const systemTheme = window.matchMedia && window.matchMedia("(prefers-color-scheme: dark)");
    const style = document.createElement("style");
    style.id = "scx-theme";
    style.textContent = __SCX_CSS__;

    const applyTheme = () => {
        const root = document.documentElement;
        if (!root) return false;
        if (!style.isConnected) (document.head || root).appendChild(style);
        root.style.setProperty("--scx-accent", accent);
        root.classList.toggle("scx-dark", autoTheme ? !!systemTheme?.matches : dark);
        return true;
    };
    // At document start <html> may not exist yet; apply as soon as it does so
    // there's no white flash.
    if (!applyTheme()) {
        const observer = new MutationObserver(() => {
            if (applyTheme()) observer.disconnect();
        });
        observer.observe(document, { childList: true });
    }
    document.addEventListener("DOMContentLoaded", applyTheme);
    document.addEventListener("DOMContentLoaded", () => invoke("report_page_ready", { ready: true }));
    systemTheme?.addEventListener("change", applyTheme);

    // ---- Outside links -> default browser -----------------------------------
    // Plain clicks on non-SoundCloud links become window.open, which the app
    // turns into "open in browser" (see links.rs).
    const isSoundCloud = (host) => host === "soundcloud.com" || host.endsWith(".soundcloud.com");
    document.addEventListener("click", (event) => {
        if (event.defaultPrevented || event.button !== 0) return;
        const link = event.target instanceof Element ? event.target.closest("a[href]") : null;
        if (!link) return;
        let url;
        try {
            url = new URL(link.href, location.href);
        } catch {
            return;
        }
        if (!/^https?:$/.test(url.protocol) || isSoundCloud(url.hostname)) return;
        event.preventDefault();
        event.stopImmediatePropagation();
        window.open(url.href, "_blank");
    }, true);

    // ---- Now playing -------------------------------------------------------
    const artworkUrl = () => {
        const meta = navigator.mediaSession && navigator.mediaSession.metadata;
        let src = meta && meta.artwork && meta.artwork.length
            ? meta.artwork[meta.artwork.length - 1].src
            : null;
        if (!src) {
            const art = $(".playbackSoundBadge .sc-artwork, .playbackSoundBadge__avatar span[style]");
            const match = art && /url\(["']?(.*?)["']?\)/.exec(art.style.backgroundImage || "");
            src = match ? match[1] : null;
        }
        return src ? src.replace(/-t\d+x\d+\./, "-t300x300.") : null;
    };

    const readState = () => {
        const meta = navigator.mediaSession && navigator.mediaSession.metadata;
        const titleLink = $(".playbackSoundBadge__titleLink");
        const artistLink = $(".playbackSoundBadge__lightLink");
        const progress = $(".playbackTimeline__progressWrapper[aria-valuemax]");
        const audio = $("audio");
        const queue = [...document.querySelectorAll(".queueItemView, .queueItem")].slice(0, 50).map((item) => ({
            title: item.querySelector(".queueItemView__title, .queueItem__title, a")?.textContent?.trim() || "Queued track",
            artist: item.querySelector(".queueItemView__user, .queueItem__artist")?.textContent?.trim() || "",
        }));
        const now = progress ? Number(progress.getAttribute("aria-valuenow")) : NaN;
        const max = progress ? Number(progress.getAttribute("aria-valuemax")) : NaN;
        const title = (meta && meta.title)
            || (titleLink && (titleLink.getAttribute("title") || titleLink.textContent.trim()))
            || "";
        return {
            url: location.href,
            title,
            artist: (meta && meta.artist)
                || (artistLink && (artistLink.getAttribute("title") || artistLink.textContent.trim()))
                || "",
            artwork: artworkUrl(),
            playing: !!$(".playControl.playing"),
            liked: !!$(".playbackSoundBadge__like.sc-button-selected"),
            hasTrack: !!title,
            progress: max > 0 && now >= 0 ? Math.min(now / max, 1) : null,
            volume: audio ? audio.volume : 1,
            shuffle: !!$(".shuffleControl.sc-button-selected"),
            repeat: !!$(".repeatControl.sc-button-selected"),
            queue,
        };
    };

    let last = "";
    let lastTrack = "";
    const report = () => {
        applyTheme();
        const state = readState();
        const json = JSON.stringify(state);
        if (json === last) return;
        last = json;
        invoke("report_player_state", { player: state });
        if (state.title && state.title !== lastTrack) {
            if (notifications && lastTrack && document.visibilityState === "hidden" && window.Notification?.permission === "granted") {
                new Notification(state.title, { body: state.artist || "SoundCloud", icon: state.artwork || undefined });
            }
            lastTrack = state.title;
        }
    };
    setInterval(report, 1000);

    // ---- Controls (called from the app with webview.eval) -------------------
    const click = (selector) => {
        const el = $(selector);
        if (el) el.click();
    };
    window.__scx = {
        setDark(value) {
            dark = !!value;
            autoTheme = false;
            applyTheme();
        },
        setAutoTheme(value) {
            autoTheme = !!value;
            applyTheme();
        },
        setNotifications(value) {
            notifications = !!value;
        },
        requestNotifications() {
            if (window.Notification && Notification.permission === "default") {
                Notification.requestPermission().catch(() => {});
            }
        },
        setAccent(value) {
            if (typeof value === "string" && /^#[0-9a-f]{6}$/i.test(value)) {
                accent = value;
                applyTheme();
            }
        },
        control(action) {
            if (action === "toggle") click(".playControl");
            else if (action === "next") click(".skipControl__next");
            else if (action === "previous") click(".skipControl__previous");
            else if (action === "like") click(".playbackSoundBadge__like");
            else if (action === "shuffle") click(".shuffleControl");
            else if (action === "repeat") click(".repeatControl");
            setTimeout(report, 150);
            setTimeout(report, 600);
        },
        seek(value) {
            const audio = $("audio");
            if (audio && Number.isFinite(audio.duration)) audio.currentTime = audio.duration * Math.max(0, Math.min(1, value));
            else click(".playbackTimeline__progressWrapper");
            setTimeout(report, 100);
        },
        setVolume(value) {
            const audio = $("audio");
            if (audio) audio.volume = Math.max(0, Math.min(1, value));
            setTimeout(report, 100);
        },
    };

    if (navigator.mediaSession?.setActionHandler) {
        const actions = {
            play: () => window.__scx.control("toggle"),
            pause: () => window.__scx.control("toggle"),
            nexttrack: () => window.__scx.control("next"),
            previoustrack: () => window.__scx.control("previous"),
        };
        for (const [action, handler] of Object.entries(actions)) {
            try { navigator.mediaSession.setActionHandler(action, handler); } catch {}
        }
    }
})();
