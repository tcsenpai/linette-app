<script lang="ts">
  import { onMount } from "svelte";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { fly, fade } from "svelte/transition";
  import { cubicOut } from "svelte/easing";
  import Sphere from "$lib/Sphere.svelte";
  import Setup from "$lib/Setup.svelte";
  import Chat from "$lib/Chat.svelte";
  import ContextMenu, { type MenuItem } from "$lib/ContextMenu.svelte";
  import {
    getConfigStatus,
    onIncomingMessage,
    resizeAnchored,
    unreadCount,
    logout as apiLogout,
    quitApp,
    type ConfigStatus,
  } from "$lib/api";

  const COLLAPSED = { w: 128, h: 128 };
  const EXPANDED = { w: 400, h: 540 };

  let expanded = $state(false);
  let pulsing = $state(false);
  let busy = $state(false);
  let collapsedAnchor = $state<{ x: number; y: number } | null>(null);
  let status = $state<ConfigStatus | null>(null);
  let menu = $state<{ x: number; y: number; items: MenuItem[] } | null>(null);
  let menuSavedAnchor = $state<{ x: number; y: number } | null>(null);

  const MENU_W = 200;
  const MENU_H = 200;

  async function openSphereMenu(ev: MouseEvent) {
    const items: MenuItem[] = [
      {
        label: expanded ? "Close chat" : "Open chat",
        icon: expanded ? "×" : "›",
        onClick: () => toggle(),
      },
    ];
    if (status?.configured) {
      items.push({
        label: "Sign out",
        icon: "↪",
        danger: true,
        onClick: async () => {
          await apiLogout();
          await refreshStatus();
        },
      });
    }
    items.push({
      label: "Quit Linette",
      icon: "⏻",
      danger: true,
      onClick: () => quitApp(),
    });

    if (!expanded) {
      const anchor = await currentBottomRight();
      menuSavedAnchor = anchor;
      await resizeAnchored(MENU_W, MENU_H, anchor.x, anchor.y);
    }
    menu = { x: ev.clientX, y: ev.clientY, items };
  }

  async function closeSphereMenu() {
    menu = null;
    if (menuSavedAnchor && !expanded) {
      const anchor = await currentBottomRight();
      await resizeAnchored(COLLAPSED.w, COLLAPSED.h, anchor.x, anchor.y);
      menuSavedAnchor = null;
    }
  }

  async function refreshStatus() {
    try {
      status = await getConfigStatus();
    } catch (e) {
      console.error("status fetch failed", e);
    }
  }

  async function syncUnread() {
    try {
      const n = await unreadCount();
      pulsing = n > 0;
    } catch {}
  }

  async function currentBottomRight() {
    const win = getCurrentWindow();
    const pos = await win.outerPosition();
    const scale = await win.scaleFactor();
    const size = await win.outerSize();
    return {
      x: pos.x / scale + size.width / scale,
      y: pos.y / scale + size.height / scale,
    };
  }

  async function toggle() {
    if (busy) return;
    busy = true;
    const anchor = await currentBottomRight();
    if (!expanded) {
      collapsedAnchor = anchor;
      await resizeAnchored(EXPANDED.w, EXPANDED.h, anchor.x, anchor.y);
      expanded = true;
      pulsing = false;
    } else {
      await resizeAnchored(COLLAPSED.w, COLLAPSED.h, anchor.x, anchor.y);
      expanded = false;
      await syncUnread();
    }
    setTimeout(() => {
      busy = false;
    }, 320);
  }

  function onSetupDone() {
    refreshStatus();
  }

  onMount(() => {
    refreshStatus();
    syncUnread();
    let unlisten: (() => void) | undefined;
    onIncomingMessage(() => {
      if (!expanded) pulsing = true;
    }).then((fn) => {
      unlisten = fn;
    });
    return () => {
      unlisten?.();
    };
  });
</script>

<main class:expanded>
  <div class="sphere-slot">
    <Sphere {pulsing} onclick={toggle} oncontextmenu={openSphereMenu} />
  </div>

  {#if menu}
    <ContextMenu
      x={menu.x}
      y={menu.y}
      items={menu.items}
      onClose={closeSphereMenu}
    />
  {/if}

  {#if expanded}
    <section
      class="panel"
      in:fly={{ y: 8, duration: 240, easing: cubicOut, delay: 40 }}
      out:fade={{ duration: 120 }}
    >
      <header data-tauri-drag-region>
        <div class="identity">
          <span class="dot" aria-hidden="true"></span>
          <span class="title">Hermes</span>
        </div>
        <button class="close" onclick={toggle} aria-label="Close chat">
          <svg viewBox="0 0 16 16" width="14" height="14" aria-hidden="true">
            <path
              d="M3 3l10 10M13 3L3 13"
              stroke="currentColor"
              stroke-width="1.5"
              stroke-linecap="round"
              fill="none"
            />
          </svg>
        </button>
      </header>

      {#if status === null}
        <div class="loading" role="status" aria-live="polite">
          <span class="spinner" aria-hidden="true"></span>
          <span>Loading…</span>
        </div>
      {:else if !status.configured}
        <Setup onDone={onSetupDone} />
      {:else}
        <Chat onUnreadChange={(n) => (pulsing = n > 0 && !expanded)} />
      {/if}
    </section>
  {/if}
</main>

<style>
  main {
    width: 128px;
    height: 128px;
    display: flex;
    align-items: center;
    justify-content: center;
    transition:
      width var(--dur-slow) var(--ease-out-soft),
      height var(--dur-slow) var(--ease-out-soft),
      background-color var(--dur-base) var(--ease-out),
      border-radius var(--dur-base) var(--ease-out),
      border-color var(--dur-base) var(--ease-out),
      box-shadow var(--dur-slow) var(--ease-out);
    background-color: transparent;
    border-radius: 50%;
    border: 1px solid transparent;
  }

  .sphere-slot {
    width: 72px;
    height: 72px;
    transition: transform var(--dur-slow) var(--ease-out);
    transform-origin: top right;
  }

  .panel {
    display: none;
  }

  main.expanded {
    width: 400px;
    height: 540px;
    flex-direction: column;
    align-items: stretch;
    background: var(--bg-window);
    backdrop-filter: blur(24px) saturate(140%);
    -webkit-backdrop-filter: blur(24px) saturate(140%);
    border-radius: var(--radius-xl);
    border: 1px solid var(--border-gold);
    box-shadow: var(--shadow-panel);
    overflow: hidden;
  }

  main.expanded .sphere-slot {
    align-self: flex-end;
    margin: var(--space-2);
    width: 40px;
    height: 40px;
    transform: scale(0.5);
  }

  main.expanded .panel {
    display: flex;
    flex-direction: column;
    flex: 1;
    min-height: 0;
  }

  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-3);
    padding: var(--space-3) var(--space-4);
    border-bottom: 1px solid var(--border-subtle);
    min-height: 44px;
  }

  .identity {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    min-width: 0;
  }

  .dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--success);
    box-shadow: 0 0 8px rgba(110, 231, 183, 0.7);
    flex-shrink: 0;
  }

  .title {
    font-weight: 600;
    font-size: var(--text-lg);
    color: var(--gold);
    letter-spacing: 0.01em;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .close {
    background: none;
    border: none;
    color: var(--text-secondary);
    cursor: pointer;
    width: 28px;
    height: 28px;
    border-radius: var(--radius-md);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
    transition:
      background var(--dur-fast) var(--ease-out),
      color var(--dur-fast) var(--ease-out);
  }

  .close:hover {
    background: var(--gold-tint);
    color: var(--gold);
  }

  .close:focus-visible {
    background: var(--gold-tint);
    color: var(--gold);
    box-shadow: 0 0 0 2px var(--gold-focus);
  }

  .loading {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: var(--space-3);
    flex: 1;
    color: var(--text-tertiary);
    font-size: var(--text-md);
  }

  .spinner {
    width: 22px;
    height: 22px;
    border-radius: 50%;
    border: 2px solid rgba(245, 197, 66, 0.18);
    border-top-color: var(--gold);
    animation: spin 720ms linear infinite;
  }

  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }

  @media (prefers-reduced-motion: reduce) {
    main,
    .sphere-slot {
      transition: none;
    }
    .spinner {
      animation: none;
    }
  }
</style>
