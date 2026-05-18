<script lang="ts">
  import { onMount, tick } from "svelte";
  import { fly } from "svelte/transition";
  import { cubicOut } from "svelte/easing";
  import { open } from "@tauri-apps/plugin-dialog";
  import { writeFile } from "@tauri-apps/plugin-fs";
  import { appDataDir, join } from "@tauri-apps/api/path";
  import {
    listMessages,
    sendMessage,
    sendFile,
    onIncomingMessage,
    markRead,
    type UiMessage,
  } from "./api";
  import MessageMedia from "./MessageMedia.svelte";

  interface Props {
    onUnreadChange?: (n: number) => void;
  }
  let { onUnreadChange }: Props = $props();

  let messages = $state<UiMessage[]>([]);
  let draft = $state("");
  let sending = $state(false);
  let loading = $state(true);
  let error = $state<string | null>(null);
  let listEl: HTMLDivElement | undefined = $state();
  let textareaEl: HTMLTextAreaElement | undefined = $state();
  let dragOver = $state(false);

  async function scrollToBottom(smooth = true) {
    await tick();
    if (listEl) {
      listEl.scrollTo({
        top: listEl.scrollHeight,
        behavior: smooth ? "smooth" : "auto",
      });
    }
  }

  async function refresh() {
    try {
      messages = await listMessages(200);
      await markRead();
      onUnreadChange?.(0);
      await scrollToBottom(false);
    } catch (e) {
      error = humanError(e);
    } finally {
      loading = false;
    }
  }

  function humanError(e: unknown): string {
    return String(e).replace(/^Error:\s*/, "");
  }

  function upsertMessage(m: UiMessage) {
    const idx = messages.findIndex((x) => x.id === m.id);
    if (idx >= 0) {
      messages[idx] = m;
      messages = messages;
    } else {
      messages = [...messages, m];
    }
  }

  function resizeTextarea() {
    if (!textareaEl) return;
    textareaEl.style.height = "auto";
    const max = 120;
    textareaEl.style.height = Math.min(textareaEl.scrollHeight, max) + "px";
  }

  async function submit(ev?: Event) {
    ev?.preventDefault();
    const text = draft.trim();
    if (!text || sending) return;
    sending = true;
    error = null;
    const previous = draft;
    draft = "";
    queueMicrotask(resizeTextarea);
    try {
      const m = await sendMessage(text);
      upsertMessage(m);
      await scrollToBottom();
    } catch (e) {
      error = humanError(e);
      draft = previous;
      queueMicrotask(resizeTextarea);
    } finally {
      sending = false;
      textareaEl?.focus();
    }
  }

  async function sendPath(path: string) {
    if (sending) return;
    sending = true;
    error = null;
    const caption = draft.trim();
    const previous = draft;
    draft = "";
    queueMicrotask(resizeTextarea);
    try {
      const m = await sendFile(path, caption || undefined);
      upsertMessage(m);
      await scrollToBottom();
    } catch (e) {
      error = humanError(e);
      draft = previous;
      queueMicrotask(resizeTextarea);
    } finally {
      sending = false;
    }
  }

  async function pickFile() {
    if (sending) return;
    try {
      const picked = await open({ multiple: false, directory: false });
      if (typeof picked === "string") {
        await sendPath(picked);
      }
    } catch (e) {
      error = humanError(e);
    }
  }

  async function onDrop(ev: DragEvent) {
    ev.preventDefault();
    dragOver = false;
    if (!ev.dataTransfer) return;
    // Browser File API: read into bytes, persist to media dir, send.
    const files = Array.from(ev.dataTransfer.files ?? []);
    for (const file of files) {
      try {
        const bytes = new Uint8Array(await file.arrayBuffer());
        const dir = await appDataDir();
        const tempName = `drop-${Date.now()}-${file.name || "blob.bin"}`;
        const path = await join(dir, "media", tempName);
        await writeFile(path, bytes);
        await sendPath(path);
      } catch (e) {
        error = humanError(e);
      }
    }
  }

  function onDragOver(ev: DragEvent) {
    ev.preventDefault();
    dragOver = true;
  }
  function onDragLeave() {
    dragOver = false;
  }

  async function onPaste(ev: ClipboardEvent) {
    const items = ev.clipboardData?.items;
    if (!items) return;
    for (const item of Array.from(items)) {
      if (item.kind === "file") {
        const file = item.getAsFile();
        if (!file) continue;
        ev.preventDefault();
        try {
          const bytes = new Uint8Array(await file.arrayBuffer());
          const dir = await appDataDir();
          const ext = (file.type.split("/")[1] || "bin").replace(/[^a-z0-9]/gi, "");
          const tempName = `paste-${Date.now()}.${ext}`;
          const path = await join(dir, "media", tempName);
          await writeFile(path, bytes);
          await sendPath(path);
        } catch (e) {
          error = humanError(e);
        }
        return;
      }
    }
  }

  function onKeydown(ev: KeyboardEvent) {
    if (ev.key === "Enter" && !ev.shiftKey) {
      ev.preventDefault();
      submit();
    }
  }

  function dayKey(iso: string) {
    const d = new Date(iso);
    return `${d.getFullYear()}-${d.getMonth()}-${d.getDate()}`;
  }

  function dayLabel(iso: string) {
    const d = new Date(iso);
    const today = new Date();
    const yesterday = new Date();
    yesterday.setDate(today.getDate() - 1);
    if (dayKey(iso) === dayKey(today.toISOString())) return "Today";
    if (dayKey(iso) === dayKey(yesterday.toISOString())) return "Yesterday";
    return d.toLocaleDateString([], {
      weekday: "short",
      month: "short",
      day: "numeric",
    });
  }

  function timeLabel(iso: string) {
    return new Date(iso).toLocaleTimeString([], {
      hour: "2-digit",
      minute: "2-digit",
    });
  }

  let grouped = $derived.by(() => {
    const out: Array<{ kind: "day"; key: string; label: string } | { kind: "msg"; m: UiMessage }> =
      [];
    let lastDay = "";
    for (const m of messages) {
      const k = dayKey(m.ts);
      if (k !== lastDay) {
        out.push({ kind: "day", key: k, label: dayLabel(m.ts) });
        lastDay = k;
      }
      out.push({ kind: "msg", m });
    }
    return out;
  });

  onMount(() => {
    refresh();
    let unlisten: (() => void) | undefined;
    onIncomingMessage((m) => {
      upsertMessage(m);
      scrollToBottom();
      if (m.direction === "in") markRead();
    }).then((fn) => {
      unlisten = fn;
    });
    return () => {
      unlisten?.();
    };
  });
</script>

<div
  class="chat"
  class:drag-over={dragOver}
  role="region"
  aria-label="Chat with Hermes"
  ondrop={onDrop}
  ondragover={onDragOver}
  ondragleave={onDragLeave}
>
  <div class="messages" bind:this={listEl} aria-live="polite" aria-relevant="additions">
    {#if loading}
      <div class="state">
        <span class="spinner" aria-hidden="true"></span>
      </div>
    {:else if messages.length === 0}
      <div class="empty">
        <div class="empty-icon" aria-hidden="true">
          <svg viewBox="0 0 32 32" width="36" height="36">
            <path
              d="M6 10c0-2 1.5-4 4-4h12c2.5 0 4 2 4 4v8c0 2-1.5 4-4 4h-8l-5 4v-4c-1.5 0-3-2-3-4z"
              fill="none"
              stroke="currentColor"
              stroke-width="1.5"
              stroke-linejoin="round"
            />
          </svg>
        </div>
        <p class="empty-title">Start the conversation</p>
        <p class="empty-hint">Type, paste, or drop a file to send to Hermes.</p>
      </div>
    {:else}
      {#each grouped as item (item.kind === "day" ? `d-${item.key}` : `m-${item.m.id}`)}
        {#if item.kind === "day"}
          <div class="day-sep">
            <span>{item.label}</span>
          </div>
        {:else}
          <div
            class="msg"
            class:out={item.m.direction === "out"}
            class:incoming={item.m.direction === "in"}
            in:fly={{ y: 4, duration: 180, easing: cubicOut }}
          >
            <div class="bubble">
              {#if item.m.media_kind}
                <MessageMedia msg={item.m} />
              {/if}
              {#if item.m.text}
                <span class="text">{item.m.text}</span>
              {/if}
            </div>
            <span class="ts">{timeLabel(item.m.ts)}</span>
          </div>
        {/if}
      {/each}
    {/if}
  </div>

  {#if dragOver}
    <div class="drop-overlay" aria-hidden="true">
      <div class="drop-text">Drop to send</div>
    </div>
  {/if}

  {#if error}
    <div class="error" role="alert">
      <span>{error}</span>
      <button class="error-dismiss" onclick={() => (error = null)} aria-label="Dismiss error">×</button>
    </div>
  {/if}

  <form class="composer" onsubmit={submit}>
    <button
      type="button"
      class="attach"
      onclick={pickFile}
      disabled={sending}
      aria-label="Attach file"
      title="Attach file"
    >
      <svg viewBox="0 0 16 16" width="16" height="16" aria-hidden="true">
        <path
          d="M11 5v6.5a3 3 0 0 1-6 0V4.5a2 2 0 0 1 4 0V10a1 1 0 0 1-2 0V5"
          fill="none"
          stroke="currentColor"
          stroke-width="1.5"
          stroke-linecap="round"
          stroke-linejoin="round"
        />
      </svg>
    </button>
    <textarea
      bind:this={textareaEl}
      bind:value={draft}
      onkeydown={onKeydown}
      oninput={resizeTextarea}
      onpaste={onPaste}
      placeholder="Message Hermes…"
      disabled={sending}
      rows="1"
      autocomplete="off"
      autocapitalize="sentences"
      spellcheck="true"
    ></textarea>
    <button
      type="submit"
      class="send"
      disabled={sending || !draft.trim()}
      aria-label={sending ? "Sending" : "Send message"}
    >
      {#if sending}
        <span class="spinner small" aria-hidden="true"></span>
      {:else}
        <svg viewBox="0 0 16 16" width="14" height="14" aria-hidden="true">
          <path d="M2 8l12-6-4 12-2-5-6-1z" fill="currentColor" />
        </svg>
      {/if}
    </button>
  </form>
</div>

<style>
  .chat {
    display: flex;
    flex-direction: column;
    flex: 1;
    min-height: 0;
    position: relative;
  }

  .messages {
    flex: 1;
    overflow-y: auto;
    padding: var(--space-3) var(--space-4);
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    scroll-behavior: smooth;
  }

  .state,
  .empty {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    text-align: center;
    gap: var(--space-2);
    color: var(--text-tertiary);
  }

  .empty {
    padding: var(--space-4);
  }

  .empty-icon {
    color: var(--gold-deep);
    opacity: 0.55;
    margin-bottom: var(--space-1);
  }

  .empty-title {
    margin: 0;
    color: var(--text-secondary);
    font-size: var(--text-md);
    font-weight: 600;
  }

  .empty-hint {
    margin: 0;
    color: var(--text-muted);
    font-size: var(--text-sm);
    max-width: 240px;
    line-height: 1.5;
  }

  .day-sep {
    align-self: center;
    margin: var(--space-3) 0 var(--space-1);
    font-size: var(--text-xs);
    color: var(--text-muted);
    letter-spacing: 0.04em;
    text-transform: uppercase;
  }

  .day-sep span {
    padding: 2px var(--space-2);
    background: var(--bg-elev-1);
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-full);
  }

  .msg {
    display: flex;
    flex-direction: column;
    max-width: 80%;
    gap: 2px;
  }

  .msg.out {
    align-self: flex-end;
    align-items: flex-end;
  }
  .msg.incoming {
    align-self: flex-start;
  }

  .bubble {
    background: var(--bg-elev-1);
    border: 1px solid var(--border-subtle);
    padding: 7px 11px;
    border-radius: var(--radius-lg);
    font-size: var(--text-md);
    line-height: 1.45;
    word-break: break-word;
    color: var(--text-primary);
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .bubble .text {
    white-space: pre-wrap;
  }

  .msg.out .bubble {
    background: linear-gradient(
      135deg,
      rgba(245, 197, 66, 0.92),
      rgba(245, 158, 11, 0.92)
    );
    color: var(--text-on-gold);
    border-color: rgba(245, 197, 66, 0.55);
    border-bottom-right-radius: var(--radius-sm);
  }

  .msg.incoming .bubble {
    border-bottom-left-radius: var(--radius-sm);
  }

  .ts {
    font-size: var(--text-xs);
    color: var(--text-muted);
    padding: 0 var(--space-1);
  }

  .drop-overlay {
    position: absolute;
    inset: 0;
    pointer-events: none;
    background: rgba(245, 197, 66, 0.08);
    border: 2px dashed var(--gold);
    border-radius: var(--radius-md);
    margin: var(--space-2);
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 5;
    backdrop-filter: blur(2px);
  }

  .drop-text {
    background: var(--bg-window);
    border: 1px solid var(--border-gold);
    color: var(--gold);
    font-weight: 600;
    padding: var(--space-2) var(--space-4);
    border-radius: var(--radius-md);
    font-size: var(--text-md);
  }

  .error {
    display: flex;
    align-items: flex-start;
    gap: var(--space-2);
    margin: 0 var(--space-3) var(--space-2);
    padding: var(--space-2) var(--space-3);
    background: rgba(248, 113, 113, 0.08);
    border: 1px solid rgba(248, 113, 113, 0.25);
    border-radius: var(--radius-md);
    color: var(--danger);
    font-size: var(--text-sm);
    word-break: break-word;
  }

  .error span {
    flex: 1;
  }

  .error-dismiss {
    background: none;
    border: none;
    color: inherit;
    cursor: pointer;
    font-size: 16px;
    line-height: 1;
    padding: 0 2px;
    opacity: 0.7;
    transition: opacity var(--dur-fast) var(--ease-out);
  }

  .error-dismiss:hover {
    opacity: 1;
  }

  .composer {
    display: flex;
    align-items: flex-end;
    gap: var(--space-2);
    padding: var(--space-3);
    border-top: 1px solid var(--border-subtle);
  }

  .attach {
    background: var(--bg-elev-1);
    border: 1px solid var(--border-subtle);
    color: var(--text-secondary);
    width: 38px;
    height: 38px;
    border-radius: var(--radius-md);
    cursor: pointer;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
    transition:
      background var(--dur-fast) var(--ease-out),
      color var(--dur-fast) var(--ease-out),
      border-color var(--dur-fast) var(--ease-out);
  }

  .attach:hover:not(:disabled) {
    background: var(--gold-tint);
    color: var(--gold);
    border-color: var(--border-gold);
  }

  .attach:focus-visible {
    box-shadow: 0 0 0 2px var(--gold-focus);
  }

  .attach:disabled {
    opacity: 0.4;
    cursor: not-allowed;
  }

  .composer textarea {
    flex: 1;
    background: var(--bg-elev-1);
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-md);
    padding: 9px var(--space-3);
    color: var(--text-primary);
    font-size: var(--text-md);
    line-height: 1.4;
    outline: none;
    resize: none;
    max-height: 120px;
    min-height: 38px;
    transition:
      border-color var(--dur-base) var(--ease-out),
      background var(--dur-base) var(--ease-out),
      box-shadow var(--dur-base) var(--ease-out);
    font-family: inherit;
  }

  .composer textarea::placeholder {
    color: var(--text-muted);
  }

  .composer textarea:focus {
    border-color: var(--border-gold-strong);
    background: var(--bg-elev-2);
    box-shadow: 0 0 0 3px var(--gold-focus);
  }

  .composer textarea:disabled {
    opacity: 0.6;
    cursor: not-allowed;
  }

  .send {
    background: linear-gradient(135deg, var(--gold), var(--gold-deep));
    border: none;
    color: var(--text-on-gold);
    width: 38px;
    height: 38px;
    border-radius: var(--radius-md);
    cursor: pointer;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
    transition:
      transform var(--dur-fast) var(--ease-out),
      filter var(--dur-base) var(--ease-out),
      box-shadow var(--dur-base) var(--ease-out);
  }

  .send svg {
    transform: translate(-1px, 0);
  }

  .send:not(:disabled):hover {
    transform: translateY(-1px);
    filter: brightness(1.06);
    box-shadow: var(--shadow-button-hover);
  }

  .send:not(:disabled):active {
    transform: translateY(0);
    filter: brightness(0.96);
  }

  .send:focus-visible {
    box-shadow: 0 0 0 2px var(--gold-focus), var(--shadow-button-hover);
  }

  .send:disabled {
    opacity: 0.4;
    cursor: not-allowed;
  }

  .spinner {
    width: 22px;
    height: 22px;
    border-radius: 50%;
    border: 2px solid rgba(245, 197, 66, 0.18);
    border-top-color: var(--gold);
    animation: spin 720ms linear infinite;
  }

  .spinner.small {
    width: 14px;
    height: 14px;
    border-width: 1.5px;
    border-color: rgba(26, 26, 26, 0.25);
    border-top-color: var(--text-on-gold);
  }

  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .messages {
      scroll-behavior: auto;
    }
    .spinner {
      animation: none;
    }
  }
</style>
