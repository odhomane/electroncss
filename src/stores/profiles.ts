import { writable, get } from "svelte/store";
import { invoke } from "@tauri-apps/api/core";

export interface AppProfile {
  bundle_id: string;
  name: string;
  debug_port: number;
  argv_path: string;
  enabled: boolean;
  status: "connected" | "waiting" | "error" | "disabled";
}

export interface DaemonStatus {
  running: boolean;
  version?: string;
}

export const profiles = writable<AppProfile[]>([]);
export const daemonStatus = writable<DaemonStatus>({ running: false });
export const selectedBundleId = writable<string | null>(null);

let pollInterval: ReturnType<typeof setInterval> | null = null;

export async function refreshProfiles() {
  try {
    const result = await invoke<AppProfile[]>("list_profiles");
    profiles.set(result);
    daemonStatus.set({ running: true });
  } catch {
    daemonStatus.set({ running: false });
  }
}

export async function refreshDaemonStatus() {
  try {
    const result = await invoke<{ version: string }>("get_daemon_status");
    daemonStatus.set({ running: true, version: result.version });
  } catch {
    daemonStatus.set({ running: false });
  }
}

export function startPolling(intervalMs = 2000) {
  refreshProfiles();
  pollInterval = setInterval(refreshProfiles, intervalMs);
}

export function stopPolling() {
  if (pollInterval !== null) {
    clearInterval(pollInterval);
    pollInterval = null;
  }
}

export async function toggleEnabled(bundleId: string) {
  const current = get(profiles).find((p) => p.bundle_id === bundleId);
  if (!current) return;
  await invoke("set_enabled", { bundleId, enabled: !current.enabled });
  await refreshProfiles();
}

export async function reloadCss(bundleId: string) {
  await invoke("reload_css", { bundleId });
}

export async function saveCss(bundleId: string, css: string) {
  await invoke("save_css", { bundleId, css });
}

export async function getCss(bundleId: string): Promise<string> {
  return invoke<string>("get_css", { bundleId });
}

export async function addProfile(profile: Omit<AppProfile, "status">) {
  await invoke("add_profile", { profile });
  await refreshProfiles();
}

export async function removeProfile(bundleId: string) {
  await invoke("remove_profile", { bundleId });
  const sel = get(selectedBundleId);
  if (sel === bundleId) selectedBundleId.set(null);
  await refreshProfiles();
}

export async function configureArgvJson(
  bundleId: string,
  port: number,
  argvPath: string
) {
  await invoke("configure_argv_json", { bundleId, port, argvPath });
}

export async function installDaemon() {
  await invoke("install_daemon");
}

export async function uninstallDaemon() {
  await invoke("uninstall_daemon");
}
