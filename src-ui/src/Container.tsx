import { listen } from "@tauri-apps/api/event";
import { createSignal, onCleanup, onMount, Show, type Component } from "solid-js";
import { getMiniMode } from "./lib/player";
import MiniPlayer from "./MiniPlayer";

export const Container: Component = () => {
    const [mini, setMini] = createSignal(false);

    onMount(async () => {
        const unlisten = await listen<boolean>("mini-mode", (event) => setMini(event.payload));
        onCleanup(unlisten);
        setMini(await getMiniMode());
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
