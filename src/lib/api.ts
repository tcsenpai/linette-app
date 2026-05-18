import { invoke, convertFileSrc } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export type Direction = "in" | "out";

export type MediaKind =
  | "image"
  | "video"
  | "voice"
  | "audio"
  | "document"
  | "sticker"
  | "animation";

export interface UiMessage {
  id: number;
  direction: Direction;
  text: string;
  ts: string;
  read: boolean;
  media_kind?: MediaKind;
  media_path?: string;
  media_name?: string;
  media_mime?: string;
  media_size?: number;
}

export function mediaSrc(path: string): string {
  return convertFileSrc(path);
}

export interface ConfigStatus {
  configured: boolean;
  signed_in: boolean;
  has_chat: boolean;
  notif_mode: "off" | "pulse" | "notif" | "both";
  dock_hidden: boolean;
}

export type LoginStage =
  | { kind: "already_signed_in" }
  | { kind: "needs_code" }
  | { kind: "needs_password" }
  | { kind: "signed_in" };

export async function getConfigStatus(): Promise<ConfigStatus> {
  return await invoke("get_config_status");
}

export async function loginSendCode(phone: string): Promise<LoginStage> {
  return await invoke("login_send_code", { phone });
}

export async function loginSubmitCode(code: string): Promise<LoginStage> {
  return await invoke("login_submit_code", { code });
}

export async function loginSubmit2fa(password: string): Promise<LoginStage> {
  return await invoke("login_submit_2fa", { password });
}

export async function setHermesChat(identifier: string): Promise<string> {
  return await invoke("set_hermes_chat", { identifier });
}

export async function listMessages(limit = 200): Promise<UiMessage[]> {
  return await invoke("list_messages", { limit });
}

export async function sendMessage(text: string): Promise<UiMessage> {
  return await invoke("send_message", { text });
}

export async function sendFile(
  path: string,
  caption?: string,
): Promise<UiMessage> {
  return await invoke("send_file", { path, caption });
}

export async function markRead(): Promise<void> {
  await invoke("mark_read");
}

export async function unreadCount(): Promise<number> {
  return await invoke("unread_count");
}

export async function updatePreferences(
  notifMode: ConfigStatus["notif_mode"],
  dockHidden: boolean,
): Promise<void> {
  await invoke("update_preferences", { notifMode, dockHidden });
}

export async function logout(): Promise<void> {
  await invoke("logout");
}

export async function focusWindow(): Promise<void> {
  await invoke("focus_window");
}

export async function quitApp(): Promise<void> {
  await invoke("quit_app");
}

export async function resizeAnchored(
  width: number,
  height: number,
  anchorX: number,
  anchorY: number,
): Promise<void> {
  await invoke("resize_anchored", { width, height, anchorX, anchorY });
}

export async function onIncomingMessage(
  cb: (msg: UiMessage) => void,
): Promise<UnlistenFn> {
  return await listen<UiMessage>("linette://message", (e) => cb(e.payload));
}
