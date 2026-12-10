import FavoriteIcon from "@suid/icons-material/Favorite";
import FavoriteBorderIcon from "@suid/icons-material/FavoriteBorder";
import OpenInFullIcon from "@suid/icons-material/OpenInFull";
import PauseIcon from "@suid/icons-material/Pause";
import PlayArrowIcon from "@suid/icons-material/PlayArrow";
import SkipNextIcon from "@suid/icons-material/SkipNext";
import SkipPreviousIcon from "@suid/icons-material/SkipPrevious";
import ShuffleIcon from "@suid/icons-material/Shuffle";
import RepeatIcon from "@suid/icons-material/Repeat";
import QueueMusicIcon from "@suid/icons-material/QueueMusic";
import VolumeOffIcon from "@suid/icons-material/VolumeOff";
import VolumeUpIcon from "@suid/icons-material/VolumeUp";
import { listen } from "@tauri-apps/api/event";
import { createSignal, onCleanup, onMount, For, Show, type Component, type JSX } from "solid-js";
import { getAccent, getPlayerState, playerControl, playerSeek, playerVolume, toggleMiniPlayer, type PlayerAction, type PlayerState } from "./lib/player";

const ControlButton: Component<{
    label: string;
    action?: PlayerAction;
    onClick?: () => void;
    disabled?: boolean;
    class?: string;
    children: JSX.Element;
}> = (props) => (
    <button
        type="button"
        class={`mini-button ${props.class ?? ""}`}
        title={props.label}
        aria-label={props.label}
        disabled={props.disabled}
        onClick={() => {
            if (props.onClick) {
                props.onClick();
            } else if (props.action) {
                void playerControl(props.action).catch((error) => {
                    console.error(`Mini-player action failed: ${props.action}`, error);
                });
            }
        }}
    >
        {props.children}
    </button>
);

export const MiniPlayer: Component = () => {
    const [player, setPlayer] = createSignal<PlayerState | null>(null);
    const [accent, setAccent] = createSignal("#ff5500");
    const [showQueue, setShowQueue] = createSignal(false);

    onMount(() => {
        let alive = true;
        let unlisten: (() => void) | undefined;

        void (async () => {
            try {
                const cleanup = await listen<PlayerState>("player-state", (event) => {
                    if (alive) setPlayer(event.payload);
                });
                if (!alive) {
                    cleanup();
                    return;
                }
                unlisten = cleanup;
                setPlayer(await getPlayerState());
                setAccent(await getAccent());
                const unlistenAccent = await listen<string>("accent-changed", (event) => setAccent(event.payload));
                onCleanup(unlistenAccent);
            } catch (error) {
                console.error("Could not initialize mini-player", error);
            }
        })();

        onCleanup(() => {
            alive = false;
            unlisten?.();
        });
    });

    const hasTrack = () => player()?.hasTrack ?? false;

    return (
        <section class="mini-player" style={{ "--accent": accent() }} data-tauri-drag-region>
            <div class="mini-cover" data-tauri-drag-region>
                <Show when={player()?.artwork} fallback={<div class="mini-cover-empty" data-tauri-drag-region/>}>
                    {(src) => <img src={src()} alt="" draggable={false} data-tauri-drag-region/>}
                </Show>
            </div>

            <div class="mini-body" data-tauri-drag-region>
                <div class="mini-text" data-tauri-drag-region>
                    <div class="mini-title" title={player()?.title} data-tauri-drag-region>
                        {hasTrack() ? player()!.title : "Nothing playing"}
                    </div>
                    <div class="mini-artist" title={player()?.artist} data-tauri-drag-region>
                        {hasTrack() ? player()!.artist : "Pick a track in SoundCloud"}
                    </div>
                </div>

                <div class="mini-controls">
                    <ControlButton label="Previous" action="previous" disabled={!hasTrack()}>
                        <SkipPreviousIcon fontSize="small"/>
                    </ControlButton>
                    <ControlButton
                        label={player()?.playing ? "Pause" : "Play"}
                        action="toggle"
                        disabled={!hasTrack()}
                        class="mini-play"
                    >
                        <Show when={player()?.playing} fallback={<PlayArrowIcon/>}>
                            <PauseIcon/>
                        </Show>
                    </ControlButton>
                    <ControlButton label="Next" action="next">
                        <SkipNextIcon fontSize="small"/>
                    </ControlButton>
                    <ControlButton label={player()?.shuffle ? "Disable shuffle" : "Enable shuffle"} action="shuffle" class={player()?.shuffle ? "is-active" : ""}>
                        <ShuffleIcon fontSize="small"/>
                    </ControlButton>
                    <ControlButton label={player()?.repeat ? "Disable repeat" : "Enable repeat"} action="repeat" class={player()?.repeat ? "is-active" : ""}>
                        <RepeatIcon fontSize="small"/>
                    </ControlButton>
                    <ControlButton label={showQueue() ? "Hide queue" : "Show queue"} onClick={() => setShowQueue(!showQueue())} class={showQueue() ? "is-active" : ""}>
                        <QueueMusicIcon fontSize="small"/>
                    </ControlButton>
                    <ControlButton
                        label={player()?.liked ? "Unlike" : "Like"}
                        action="like"
                        disabled={!hasTrack()}
                        class={player()?.liked ? "is-liked" : ""}
                    >
                        <Show when={player()?.liked} fallback={<FavoriteBorderIcon fontSize="small"/>}>
                            <FavoriteIcon fontSize="small"/>
                        </Show>
                    </ControlButton>
                </div>
                <div class="mini-extra-controls">
                    <label class="mini-range-label" title="Seek">
                        <input
                            class="mini-range"
                            type="range"
                            min="0"
                            max="1"
                            step="0.01"
                            value={player()?.progress ?? 0}
                            aria-label="Seek"
                            disabled={!hasTrack()}
                            onInput={(event) => void playerSeek(Number(event.currentTarget.value)).catch(console.error)}
                        />
                    </label>
                    <label class="mini-volume" title="Volume">
                        <Show when={(player()?.volume ?? 1) > 0} fallback={<VolumeOffIcon fontSize="small"/>}>
                            <VolumeUpIcon fontSize="small"/>
                        </Show>
                        <input
                            class="mini-range mini-volume-range"
                            type="range"
                            min="0"
                            max="1"
                            step="0.01"
                            value={player()?.volume ?? 1}
                            aria-label="Volume"
                            onInput={(event) => void playerVolume(Number(event.currentTarget.value)).catch(console.error)}
                        />
                    </label>
                </div>
            </div>

            <ControlButton
                label="Back to full window"
                onClick={() => void toggleMiniPlayer().catch((error) => console.error("Could not exit mini-player", error))}
                class="mini-expand"
            >
                <OpenInFullIcon fontSize="small"/>
            </ControlButton>

            <Show when={player()?.progress != null}>
                <div class="mini-progress">
                    <div class="mini-progress-fill" style={{ width: `${(player()!.progress ?? 0) * 100}%` }}/>
                </div>
            </Show>
            <Show when={showQueue()}>
                <aside class="mini-queue" aria-label="Playback queue">
                    <div class="mini-queue-title">Queue</div>
                    <Show when={(player()?.queue.length ?? 0) > 0} fallback={<div class="mini-queue-empty">Queue is empty</div>}>
                        <For each={player()?.queue ?? []}>
                            {(item) => <div class="mini-queue-item"><strong>{item.title}</strong><span>{item.artist}</span></div>}
                        </For>
                    </Show>
                </aside>
            </Show>
        </section>
    );
};

export default MiniPlayer;
