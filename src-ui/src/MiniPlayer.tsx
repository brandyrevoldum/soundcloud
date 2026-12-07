import FavoriteIcon from "@suid/icons-material/Favorite";
import FavoriteBorderIcon from "@suid/icons-material/FavoriteBorder";
import OpenInFullIcon from "@suid/icons-material/OpenInFull";
import PauseIcon from "@suid/icons-material/Pause";
import PlayArrowIcon from "@suid/icons-material/PlayArrow";
import SkipNextIcon from "@suid/icons-material/SkipNext";
import SkipPreviousIcon from "@suid/icons-material/SkipPrevious";
import { listen } from "@tauri-apps/api/event";
import { createSignal, onCleanup, onMount, Show, type Component, type JSX } from "solid-js";
import { getPlayerState, playerControl, toggleMiniPlayer, type PlayerAction, type PlayerState } from "./lib/player";

const ControlButton: Component<{
    label: string;
    action?: PlayerAction;
    onClick?: () => void;
    class?: string;
    children: JSX.Element;
}> = (props) => (
    <button
        type="button"
        class={`mini-button ${props.class ?? ""}`}
        title={props.label}
        aria-label={props.label}
        onClick={() => (props.onClick ? props.onClick() : props.action && playerControl(props.action))}
    >
        {props.children}
    </button>
);

export const MiniPlayer: Component = () => {
    const [player, setPlayer] = createSignal<PlayerState | null>(null);

    onMount(async () => {
        const unlisten = await listen<PlayerState>("player-state", (event) => setPlayer(event.payload));
        onCleanup(unlisten);
        setPlayer(await getPlayerState());
    });

    const hasTrack = () => player()?.hasTrack ?? false;

    return (
        <section class="mini-player" data-tauri-drag-region>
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
                    <ControlButton label="Previous" action="previous">
                        <SkipPreviousIcon fontSize="small"/>
                    </ControlButton>
                    <ControlButton label={player()?.playing ? "Pause" : "Play"} action="toggle" class="mini-play">
                        <Show when={player()?.playing} fallback={<PlayArrowIcon/>}>
                            <PauseIcon/>
                        </Show>
                    </ControlButton>
                    <ControlButton label="Next" action="next">
                        <SkipNextIcon fontSize="small"/>
                    </ControlButton>
                    <ControlButton
                        label={player()?.liked ? "Unlike" : "Like"}
                        action="like"
                        class={player()?.liked ? "is-liked" : ""}
                    >
                        <Show when={player()?.liked} fallback={<FavoriteBorderIcon fontSize="small"/>}>
                            <FavoriteIcon fontSize="small"/>
                        </Show>
                    </ControlButton>
                </div>
            </div>

            <ControlButton label="Back to full window" onClick={() => toggleMiniPlayer()} class="mini-expand">
                <OpenInFullIcon fontSize="small"/>
            </ControlButton>

            <Show when={player()?.progress != null}>
                <div class="mini-progress">
                    <div class="mini-progress-fill" style={{ width: `${(player()!.progress ?? 0) * 100}%` }}/>
                </div>
            </Show>
        </section>
    );
};

export default MiniPlayer;
