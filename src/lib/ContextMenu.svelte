<script lang="ts">
  import { onMount } from "svelte";
  import { fly } from "svelte/transition";
  import { cubicOut } from "svelte/easing";

  export interface MenuItem {
    label: string;
    onClick: () => void;
    danger?: boolean;
    icon?: string;
  }

  interface Props {
    items: MenuItem[];
    x: number;
    y: number;
    onClose: () => void;
  }
  let { items, x, y, onClose }: Props = $props();

  let menuEl: HTMLDivElement | undefined = $state();
  let pos = $state({ x: 0, y: 0 });

  onMount(() => {
    pos = { x, y };
    const el = menuEl;
    if (el) {
      const r = el.getBoundingClientRect();
      const vw = window.innerWidth;
      const vh = window.innerHeight;
      let nx = x;
      let ny = y;
      if (nx + r.width > vw - 4) nx = vw - r.width - 4;
      if (ny + r.height > vh - 4) ny = vh - r.height - 4;
      if (nx < 4) nx = 4;
      if (ny < 4) ny = 4;
      pos = { x: nx, y: ny };
    }
    const onClick = (e: MouseEvent) => {
      if (menuEl && !menuEl.contains(e.target as Node)) onClose();
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
    };
    document.addEventListener("mousedown", onClick);
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("mousedown", onClick);
      document.removeEventListener("keydown", onKey);
    };
  });

  function pick(item: MenuItem) {
    onClose();
    item.onClick();
  }
</script>

<div
  bind:this={menuEl}
  class="menu"
  style="left: {pos.x}px; top: {pos.y}px;"
  in:fly={{ y: -4, duration: 140, easing: cubicOut }}
  role="menu"
>
  {#each items as item}
    <button class="item" class:danger={item.danger} role="menuitem" onclick={() => pick(item)}>
      {#if item.icon}
        <span class="icon" aria-hidden="true">{item.icon}</span>
      {/if}
      <span>{item.label}</span>
    </button>
  {/each}
</div>

<style>
  .menu {
    position: fixed;
    z-index: 1000;
    min-width: 160px;
    padding: var(--space-1);
    background: var(--bg-window);
    backdrop-filter: blur(20px) saturate(140%);
    -webkit-backdrop-filter: blur(20px) saturate(140%);
    border: 1px solid var(--border-gold);
    border-radius: var(--radius-md);
    box-shadow:
      0 0 16px rgba(245, 197, 66, 0.18),
      0 8px 24px rgba(0, 0, 0, 0.5);
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .item {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    padding: 7px var(--space-3);
    background: none;
    border: none;
    color: var(--text-primary);
    font-size: var(--text-md);
    font-family: inherit;
    text-align: left;
    cursor: pointer;
    border-radius: var(--radius-sm);
    transition:
      background var(--dur-fast) var(--ease-out),
      color var(--dur-fast) var(--ease-out);
  }

  .item:hover,
  .item:focus-visible {
    background: var(--gold-tint);
    color: var(--gold);
    outline: none;
  }

  .item.danger:hover,
  .item.danger:focus-visible {
    background: rgba(248, 113, 113, 0.12);
    color: var(--danger);
  }

  .icon {
    width: 16px;
    text-align: center;
    opacity: 0.8;
  }
</style>
