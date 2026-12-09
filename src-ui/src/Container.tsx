import { listen } from "@tauri-apps/api/event";
import { createSignal, onCleanup, onMount, Show, type Component } from "solid-js";
import { getMiniMode } from "./lib/player";
import MiniPlayer from "./MiniPlayer";

export const Container: Component = () => {
    const [mini, setMini] = createSignal(false);

    onMount(() => {
        let alive = true;
        let unlisten: (() => void) | undefined;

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
            } catch (error) {
                console.error("Could not initialize mini-player mode", error);
            }
        })();

        onCleanup(() => {
            alive = false;
            unlisten?.();
        });
    });

    return (
        <main class="overlay-root" classList={{ "is-mini": mini() }} aria-label="SoundCloud overlay">
            <Show when={mini()}>
                <MiniPlayer/>
            </Show>
            <div class="overlay-stage"/>
        </main>
    );
};

export default Container;
