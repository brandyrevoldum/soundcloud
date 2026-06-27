import { type Component } from "solid-js";

export const Container: Component = () => {
    return (
        <main class="overlay-root" aria-label="SoundCloud overlay">
            <div class="overlay-stage" />
        </main>
    );
};

export default Container;
