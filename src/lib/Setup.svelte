<script lang="ts">
  import { onMount } from "svelte";
  import { fly } from "svelte/transition";
  import { cubicOut } from "svelte/easing";
  import {
    loginSendCode,
    loginSubmitCode,
    loginSubmit2fa,
    setHermesChat,
    getConfigStatus,
  } from "./api";

  interface Props {
    onDone?: () => void;
  }
  let { onDone }: Props = $props();

  type Step = "phone" | "code" | "password" | "chat";

  const STEPS: Step[] = ["phone", "code", "password", "chat"];

  let step = $state<Step>("phone");
  let phone = $state("");
  let code = $state("");
  let password = $state("");
  let chat = $state("");
  let busy = $state(false);
  let error = $state<string | null>(null);
  let chatLabel = $state<string | null>(null);

  let stepIndex = $derived(STEPS.indexOf(step));

  onMount(async () => {
    try {
      const s = await getConfigStatus();
      if (s.signed_in) step = "chat";
    } catch {}
  });

  function withBusy<T extends (...a: any[]) => Promise<void>>(fn: T) {
    return async (...args: Parameters<T>) => {
      if (busy) return;
      busy = true;
      error = null;
      try {
        await fn(...args);
      } catch (e) {
        error = humanError(e);
      } finally {
        busy = false;
      }
    };
  }

  function humanError(e: unknown): string {
    const s = String(e);
    if (s.includes("PHONE_NUMBER_INVALID")) return "That phone number isn't valid. Use international format, e.g. +15551234567.";
    if (s.includes("PHONE_CODE_INVALID")) return "The login code is incorrect. Try again.";
    if (s.includes("PHONE_CODE_EXPIRED")) return "The code expired. Go back and request a new one.";
    if (s.includes("PASSWORD_HASH_INVALID")) return "Wrong cloud password.";
    if (s.includes("could not resolve")) return "Couldn't find that username on Telegram.";
    return s.replace(/^Error:\s*/, "");
  }

  const sendCode = withBusy(async () => {
    const r = await loginSendCode(phone.trim());
    step = r.kind === "already_signed_in" ? "chat" : "code";
  });

  const submitCode = withBusy(async () => {
    const r = await loginSubmitCode(code.trim());
    if (r.kind === "needs_password") step = "password";
    else if (r.kind === "signed_in") step = "chat";
  });

  const submitPassword = withBusy(async () => {
    const r = await loginSubmit2fa(password);
    if (r.kind === "signed_in") step = "chat";
  });

  const saveChat = withBusy(async () => {
    chatLabel = await setHermesChat(chat.trim());
    onDone?.();
  });

  function back() {
    if (busy) return;
    error = null;
    if (step === "code") step = "phone";
    else if (step === "password") step = "code";
  }

  function onEnter(ev: KeyboardEvent, fn: () => void) {
    if (ev.key === "Enter") {
      ev.preventDefault();
      fn();
    }
  }
</script>

<div class="setup">
  <div class="steps" aria-hidden="true">
    {#each STEPS as s, i}
      <span class="step-dot" class:active={i === stepIndex} class:done={i < stepIndex}></span>
    {/each}
  </div>

  {#if step === "phone"}
    <div class="screen" in:fly={{ x: 8, duration: 200, easing: cubicOut }}>
      <h2>Sign in to Telegram</h2>
      <p class="hint">
        Linette talks to Hermes as your own account using MTProto. Standard
        Telegram login follows.
      </p>
      <label>
        <span>Phone number</span>
        <input
          type="tel"
          placeholder="+1 555 123 4567"
          bind:value={phone}
          disabled={busy}
          onkeydown={(e) => onEnter(e, sendCode)}
          autocomplete="tel"
        />
        <span class="field-hint">Include country code. Example: +44 7700 900123</span>
      </label>
      <button class="primary" onclick={sendCode} disabled={busy || !phone.trim()}>
        {busy ? "Sending…" : "Send code"}
      </button>
    </div>
  {:else if step === "code"}
    <div class="screen" in:fly={{ x: 8, duration: 200, easing: cubicOut }}>
      <h2>Enter the code</h2>
      <p class="hint">
        Telegram sent a code to {phone}. Check your other Telegram sessions or SMS.
      </p>
      <label>
        <span>Login code</span>
        <input
          type="text"
          inputmode="numeric"
          placeholder="12345"
          bind:value={code}
          disabled={busy}
          autocomplete="one-time-code"
          onkeydown={(e) => onEnter(e, submitCode)}
        />
      </label>
      <div class="row">
        <button class="secondary" onclick={back} disabled={busy}>Back</button>
        <button class="primary" onclick={submitCode} disabled={busy || !code.trim()}>
          {busy ? "Verifying…" : "Verify"}
        </button>
      </div>
    </div>
  {:else if step === "password"}
    <div class="screen" in:fly={{ x: 8, duration: 200, easing: cubicOut }}>
      <h2>Two-factor password</h2>
      <p class="hint">
        Your account has cloud password protection. Enter it to finish signing in.
      </p>
      <label>
        <span>Cloud password</span>
        <input
          type="password"
          bind:value={password}
          disabled={busy}
          autocomplete="current-password"
          onkeydown={(e) => onEnter(e, submitPassword)}
        />
      </label>
      <div class="row">
        <button class="secondary" onclick={back} disabled={busy}>Back</button>
        <button class="primary" onclick={submitPassword} disabled={busy || !password}>
          {busy ? "Verifying…" : "Verify"}
        </button>
      </div>
    </div>
  {:else if step === "chat"}
    <div class="screen" in:fly={{ x: 8, duration: 200, easing: cubicOut }}>
      <h2>Choose Hermes</h2>
      <p class="hint">
        Username or t.me link of the Hermes agent you talk to.
      </p>
      <label>
        <span>Hermes username</span>
        <input
          type="text"
          placeholder="@hermes_agent_bot"
          bind:value={chat}
          disabled={busy}
          autocapitalize="none"
          autocorrect="off"
          spellcheck="false"
          onkeydown={(e) => onEnter(e, saveChat)}
        />
      </label>
      {#if chatLabel}
        <p class="ok">
          <span class="checkmark" aria-hidden="true">✓</span>
          Connected to {chatLabel}
        </p>
      {/if}
      <button class="primary" onclick={saveChat} disabled={busy || !chat.trim()}>
        {busy ? "Connecting…" : "Connect"}
      </button>
    </div>
  {/if}

  {#if error}
    <div class="error" role="alert">
      <span>{error}</span>
      <button class="error-dismiss" onclick={() => (error = null)} aria-label="Dismiss">×</button>
    </div>
  {/if}
</div>

<style>
  .setup {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    padding: var(--space-4);
    height: 100%;
    overflow-y: auto;
  }

  .steps {
    display: flex;
    gap: var(--space-2);
    justify-content: center;
    margin-bottom: var(--space-1);
  }

  .step-dot {
    width: 18px;
    height: 3px;
    border-radius: var(--radius-full);
    background: var(--border-subtle);
    transition: background var(--dur-base) var(--ease-out);
  }

  .step-dot.done {
    background: var(--gold-deep);
  }

  .step-dot.active {
    background: var(--gold);
    box-shadow: 0 0 6px rgba(245, 197, 66, 0.5);
  }

  .screen {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }

  h2 {
    margin: 0;
    color: var(--gold);
    font-size: var(--text-xl);
    font-weight: 600;
    letter-spacing: 0.01em;
  }

  .hint {
    margin: 0;
    color: var(--text-tertiary);
    font-size: var(--text-sm);
    line-height: 1.55;
  }

  label {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    font-size: var(--text-sm);
    color: var(--text-secondary);
  }

  label > span:first-child {
    font-weight: 500;
  }

  .field-hint {
    font-size: var(--text-xs);
    color: var(--text-muted);
    line-height: 1.4;
  }

  input {
    background: var(--bg-elev-1);
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-md);
    padding: 10px var(--space-3);
    color: var(--text-primary);
    font-size: var(--text-md);
    outline: none;
    transition:
      border-color var(--dur-base) var(--ease-out),
      background var(--dur-base) var(--ease-out),
      box-shadow var(--dur-base) var(--ease-out);
  }

  input::placeholder {
    color: var(--text-muted);
  }

  input:focus {
    border-color: var(--border-gold-strong);
    background: var(--bg-elev-2);
    box-shadow: 0 0 0 3px var(--gold-focus);
  }

  input:disabled {
    opacity: 0.6;
    cursor: not-allowed;
  }

  .row {
    display: flex;
    gap: var(--space-2);
  }

  button {
    border: none;
    padding: 10px var(--space-4);
    border-radius: var(--radius-md);
    font-weight: 600;
    font-size: var(--text-md);
    cursor: pointer;
    transition:
      transform var(--dur-fast) var(--ease-out),
      filter var(--dur-base) var(--ease-out),
      box-shadow var(--dur-base) var(--ease-out),
      background var(--dur-base) var(--ease-out);
    font-family: inherit;
  }

  button:disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }

  .primary {
    background: linear-gradient(135deg, var(--gold), var(--gold-deep));
    color: var(--text-on-gold);
    flex: 1;
  }

  .primary:not(:disabled):hover {
    transform: translateY(-1px);
    filter: brightness(1.06);
    box-shadow: var(--shadow-button-hover);
  }

  .primary:not(:disabled):active {
    transform: translateY(0);
    filter: brightness(0.96);
  }

  .primary:focus-visible {
    box-shadow: 0 0 0 2px var(--gold-focus), var(--shadow-button-hover);
  }

  .secondary {
    background: var(--bg-elev-1);
    color: var(--text-secondary);
    border: 1px solid var(--border-subtle);
  }

  .secondary:not(:disabled):hover {
    background: var(--bg-elev-2);
    color: var(--text-primary);
  }

  .secondary:focus-visible {
    box-shadow: 0 0 0 2px var(--gold-focus);
  }

  .error {
    display: flex;
    align-items: flex-start;
    gap: var(--space-2);
    padding: var(--space-2) var(--space-3);
    background: rgba(248, 113, 113, 0.08);
    border: 1px solid rgba(248, 113, 113, 0.25);
    border-radius: var(--radius-md);
    color: var(--danger);
    font-size: var(--text-sm);
    word-break: break-word;
    margin-top: auto;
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

  .ok {
    margin: 0;
    color: var(--success);
    font-size: var(--text-sm);
    display: flex;
    align-items: center;
    gap: var(--space-1);
  }

  .checkmark {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 16px;
    height: 16px;
    border-radius: 50%;
    background: rgba(110, 231, 183, 0.15);
    color: var(--success);
    font-size: 10px;
    font-weight: 700;
  }
</style>
