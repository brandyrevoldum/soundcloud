// Injected into soundcloud.com (main frame only) at document start.
// __SCX_DARK__ and __SCX_CSS__ are filled in by lib.rs.
(() => {
    if (window.top !== window || window.__scx) return;

    const invoke = (cmd, args) => {
        const ipc = window.__TAURI_INTERNALS__;
        return ipc ? ipc.invoke(cmd, args).catch(() => {}) : Promise.resolve();
    };
    const $ = (selector) => document.querySelector(selector);

    // ---- Theme -------------------------------------------------------------
    let dark = __SCX_DARK__;
    const style = document.createElement("style");
    style.id = "scx-theme";
    style.textContent = __SCX_CSS__;

    const applyTheme = () => {
        const root = document.documentElement;
        if (!root) return false;
        if (!style.isConnected) (document.head || root).appendChild(style);
        root.classList.toggle("scx-dark", dark);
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
        };
    };

    let last = "";
    const report = () => {
        applyTheme();
        const state = readState();
        const json = JSON.stringify(state);
        if (json === last) return;
        last = json;
        invoke("report_player_state", { player: state });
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
            applyTheme();
        },
        control(action) {
            if (action === "toggle") click(".playControl");
            else if (action === "next") click(".skipControl__next");
            else if (action === "previous") click(".skipControl__previous");
            else if (action === "like") click(".playbackSoundBadge__like");
            setTimeout(report, 150);
            setTimeout(report, 600);
        },
    };
})();
