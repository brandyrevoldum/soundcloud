import { invoke } from "@tauri-apps/api/core";

/** Mirrors `PlayerState` in src-tauri/src/lib.rs. */
export type PlayerState = {
    url: string;
    title: string;
    artist: string;
    artwork: string | null;
    playing: boolean;
    liked: boolean;
    hasTrack: boolean;
    /** 0..1, or null when SoundCloud doesn't show a timeline. */
    progress: number | null;
    volume: number;
    shuffle: boolean;
    repeat: boolean;
    queue: Array<{ title: string; artist: string }>;
};

export type PlayerAction = "toggle" | "next" | "previous" | "like";

export const getPlayerState = () => invoke<PlayerState>("get_player_state");
export const playerControl = (action: PlayerAction) => invoke<void>("player_control", { action });
export const playerSeek = (progress: number) => invoke<void>("player_seek", { progress });
export const playerVolume = (volume: number) => invoke<void>("player_volume", { volume });
export const getMiniMode = () => invoke<boolean>("get_mini_mode");
export const getAccent = () => invoke<string>("get_accent");
export const toggleMiniPlayer = () => invoke<void>("toggle_mini_player");
