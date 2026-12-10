import { listen } from "@tauri-apps/api/event";
import { createSignal, onCleanup, onMount, Show, type Component } from "solid-js";
import { getMiniMode } from "./lib/player";
import { invoke } from "@tauri-apps/api/core";
import MiniPlayer from "./MiniPlayer";

export const Container: Component = () => {
    const [mini, setMini] = createSignal(false);
    const [pageReady, setPageReady] = createSignal(false);
    const [pageError, setPageError] = createSignal(false);

    onMount(() => {
        let alive = true;
        let unlisten: (() => void) | undefined;
        let unlistenReady: (() => void) | undefined;
        let unlistenError: (() => void) | undefined;
        const timeout = window.setTimeout(() => {
            if (!pageReady() && !mini()) {
                setPageError(true);
                void invoke("show_page_error").catch(console.error);
            }
        }, 10000);
        const modePoll = window.setInterval(() => {
            void getMiniMode().then(setMini).catch(() => {});
        }, 250);

        void (async () => {
            try {
                const cleanup = await listen<boolean>("mini-mode", (event) => {
                    if (alive) setMini(event.payload);
                });
                if (!alive) {
                    cleanup();
                    return;
                }
                unlisten = cleanup;
                setMini(await getMiniMode());
                unlistenReady = await listen<boolean>("page-ready", (event) => {
                    setPageReady(event.payload);
                    setPageError(false);
                });
                unlistenError = await listen<boolean>("page-error", (event) => setPageError(event.payload));
                setPageReady(await invoke<boolean>("get_page_ready"));
            } catch (error) {
                console.error("Could not initialize mini-player mode", error);
            }
        })();

        onCleanup(() => {
            alive = false;
            unlisten?.();
            unlistenReady?.();
            unlistenError?.();
            window.clearTimeout(timeout);
            window.clearInterval(modePoll);
        });
    });

    const retry = () => {
        setPageError(false);
        setPageReady(false);
        void invoke("reload_soundcloud").catch((error) => {
            console.error("Could not reload SoundCloud", error);
            setPageError(true);
        });
    };

    return (
        <main class="overlay-root" classList={{ "is-mini": mini(), "is-error": pageError() && !mini() }} aria-label="SoundCloud overlay">
            <Show when={pageError() && !mini()}>
                <section class="page-error" role="alert">
                    <h1>SoundCloud is unavailable</h1>
                    <p>Check your connection and try again.</p>
                    <button type="button" onClick={retry}>Retry</button>
                </section>
            </Show>
            <Show when={mini()}>
                <MiniPlayer/>
            </Show>
            <div class="overlay-stage"/>
        </main>
    );
};

export default Container;
