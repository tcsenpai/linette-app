<script lang="ts">
  import { mediaSrc, type UiMessage } from "./api";

  interface Props {
    msg: UiMessage;
  }
  let { msg }: Props = $props();

  let src = $derived(msg.media_path ? mediaSrc(msg.media_path) : "");
  let isImage = $derived(msg.media_kind === "image" || msg.media_kind === "sticker");
  let isAnim = $derived(msg.media_kind === "animation");
  let isVideo = $derived(msg.media_kind === "video");
  let isAudio = $derived(msg.media_kind === "audio" || msg.media_kind === "voice");

  function fmtBytes(n?: number): string {
    if (!n) return "";
    if (n < 1024) return `${n} B`;
    if (n < 1024 * 1024) return `${(n / 1024).toFixed(1)} KB`;
    if (n < 1024 * 1024 * 1024) return `${(n / 1024 / 1024).toFixed(1)} MB`;
    return `${(n / 1024 / 1024 / 1024).toFixed(2)} GB`;
  }
</script>

{#if msg.media_kind}
  {#if isImage || isAnim}
    <a class="img-wrap" href={src} target="_blank" rel="noreferrer">
      <img src={src} alt={msg.media_name ?? "image"} loading="lazy" />
    </a>
  {:else if isVideo}
    <video src={src} controls preload="metadata">
      <track kind="captions" />
    </video>
  {:else if isAudio}
    <audio src={src} controls preload="metadata"></audio>
  {:else}
    <a class="file" href={src} target="_blank" rel="noreferrer" download={msg.media_name}>
      <span class="file-icon" aria-hidden="true">
        <svg viewBox="0 0 16 16" width="20" height="20">
          <path
            d="M4 1.5h5L13 5v9a1.5 1.5 0 0 1-1.5 1.5h-7A1.5 1.5 0 0 1 3 14V3a1.5 1.5 0 0 1 1.5-1.5z"
            fill="none"
            stroke="currentColor"
            stroke-width="1.2"
            stroke-linejoin="round"
          />
          <path
            d="M9 1.5V5h4"
            fill="none"
            stroke="currentColor"
            stroke-width="1.2"
            stroke-linejoin="round"
          />
        </svg>
      </span>
      <span class="file-meta">
        <span class="file-name">{msg.media_name ?? "file"}</span>
        <span class="file-sub">{fmtBytes(msg.media_size)}</span>
      </span>
    </a>
  {/if}
{/if}

<style>
  .img-wrap {
    display: block;
    max-width: 100%;
    border-radius: var(--radius-md);
    overflow: hidden;
    line-height: 0;
  }
  img {
    display: block;
    max-width: 280px;
    max-height: 280px;
    width: auto;
    height: auto;
    object-fit: cover;
    border-radius: var(--radius-md);
  }
  video,
  audio {
    max-width: 280px;
    width: 100%;
    border-radius: var(--radius-md);
  }
  audio {
    height: 36px;
  }

  .file {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    padding: var(--space-2) var(--space-3);
    background: rgba(255, 255, 255, 0.04);
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-md);
    text-decoration: none;
    color: var(--text-primary);
    min-width: 180px;
    max-width: 280px;
    transition: background var(--dur-fast) var(--ease-out);
  }

  .file:hover {
    background: var(--bg-elev-2);
  }

  .file-icon {
    color: var(--gold);
    flex-shrink: 0;
    display: inline-flex;
  }

  .file-meta {
    display: flex;
    flex-direction: column;
    min-width: 0;
    flex: 1;
  }

  .file-name {
    font-size: var(--text-sm);
    font-weight: 500;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .file-sub {
    font-size: var(--text-xs);
    color: var(--text-muted);
  }
</style>
