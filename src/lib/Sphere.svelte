<script lang="ts">
  import { focusWindow } from "./api";

  interface Props {
    pulsing?: boolean;
    onclick?: () => void;
    oncontextmenu?: (ev: MouseEvent) => void;
  }
  let { pulsing = false, onclick, oncontextmenu }: Props = $props();

  let focusing = false;
  async function handlePointerEnter() {
    if (focusing) return;
    focusing = true;
    try {
      await focusWindow();
    } catch {}
    setTimeout(() => {
      focusing = false;
    }, 200);
  }

  function handleContextMenu(ev: MouseEvent) {
    ev.preventDefault();
    oncontextmenu?.(ev);
  }
</script>

<button
  class="orb"
  class:pulsing
  data-tauri-drag-region
  onclick={onclick}
  oncontextmenu={handleContextMenu}
  onpointerenter={handlePointerEnter}
  aria-label={pulsing ? "Open chat — new message" : "Open chat"}
  aria-haspopup="menu"
>
  <span class="surface" data-tauri-drag-region aria-hidden="true"></span>
  <span class="bubble" data-tauri-drag-region aria-hidden="true"></span>
  <span class="highlight" data-tauri-drag-region aria-hidden="true"></span>
</button>

<style>
  .orb {
    width: 72px;
    height: 72px;
    border-radius: 50%;
    border: none;
    padding: 0;
    cursor: pointer;
    position: relative;
    overflow: hidden;
    background: conic-gradient(
      from 220deg,
      #6366f1,
      #8b5cf6,
      #ec4899,
      #f59e0b,
      #10b981,
      #06b6d4,
      #6366f1
    );
    box-shadow: inset 0 0 18px rgba(255, 255, 255, 0.18);
    animation: spin 18s linear infinite;
    transition:
      transform var(--dur-base) var(--ease-out),
      filter var(--dur-base) var(--ease-out);
    will-change: transform;
  }

  .orb:hover {
    transform: scale(1.06);
    filter: saturate(1.1) brightness(1.04);
  }

  .orb:focus-visible {
    outline: 2px solid var(--gold-bright);
    outline-offset: 4px;
  }

  .orb:active {
    transform: scale(0.94);
    transition-duration: 80ms;
  }

  .surface {
    position: absolute;
    inset: 0;
    border-radius: 50%;
    background: radial-gradient(
      circle at 32% 28%,
      rgba(255, 255, 255, 0.3),
      rgba(255, 255, 255, 0.04) 55%,
      rgba(0, 0, 0, 0.2) 100%
    );
    pointer-events: none;
  }

  /* Internal bubble — breathes inside the sphere, never extends past edge. */
  .bubble {
    position: absolute;
    top: 50%;
    left: 50%;
    width: 60%;
    height: 60%;
    border-radius: 50%;
    transform: translate(-50%, -50%) scale(0.7);
    background: radial-gradient(
      circle at center,
      rgba(255, 255, 255, 0.45),
      rgba(255, 255, 255, 0.15) 45%,
      rgba(255, 255, 255, 0) 70%
    );
    filter: blur(2px);
    pointer-events: none;
    animation: bubble-breathe 4s ease-in-out infinite;
  }

  .highlight {
    position: absolute;
    top: 14%;
    left: 22%;
    width: 28%;
    height: 18%;
    border-radius: 50%;
    background: radial-gradient(
      ellipse at center,
      rgba(255, 255, 255, 0.7),
      transparent 70%
    );
    pointer-events: none;
    opacity: 0.85;
    filter: blur(0.5px);
    counter-spin: 1;
    animation: counter-spin 18s linear infinite;
  }

  /* Notification: bubble pulses faster + brighter, stays inside */
  .pulsing .bubble {
    animation: bubble-pulse 1.4s var(--ease-out) infinite;
  }

  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }

  @keyframes counter-spin {
    to {
      transform: rotate(-360deg);
    }
  }

  @keyframes bubble-breathe {
    0%,
    100% {
      transform: translate(-50%, -50%) scale(0.68);
      opacity: 0.55;
    }
    50% {
      transform: translate(-50%, -50%) scale(0.88);
      opacity: 0.85;
    }
  }

  @keyframes bubble-pulse {
    0%,
    100% {
      transform: translate(-50%, -50%) scale(0.7);
      opacity: 0.7;
      background: radial-gradient(
        circle at center,
        rgba(255, 255, 255, 0.5),
        rgba(255, 255, 255, 0.15) 45%,
        rgba(255, 255, 255, 0) 70%
      );
    }
    50% {
      transform: translate(-50%, -50%) scale(0.95);
      opacity: 1;
      background: radial-gradient(
        circle at center,
        rgba(255, 240, 200, 0.9),
        rgba(245, 197, 66, 0.45) 45%,
        rgba(245, 197, 66, 0) 70%
      );
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .orb,
    .highlight,
    .bubble {
      animation: none;
    }
  }
</style>
