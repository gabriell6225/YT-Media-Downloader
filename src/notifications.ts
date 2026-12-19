import {
  isPermissionGranted,
  requestPermission,
  sendNotification,
} from "@tauri-apps/plugin-notification";
export async function allowAlerts() {
  try {
    return (
      (await isPermissionGranted()) || (await requestPermission()) === "granted"
    );
  } catch {
    return false;
  }
}
export async function sendAlerts(messages: string[]) {
  try {
    if (messages.length && (await isPermissionGranted())) {
      for (const body of messages)
        sendNotification({ title: "YT-Media-Downloader", body });
    }
  } catch {
    /* Notifications are optional and must never stop queue refresh. */
  }
}
