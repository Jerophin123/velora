import { getCurrentWindow } from '@tauri-apps/api/window';

// Only Windows uses a frameless webview. Leave native chrome in place elsewhere.
export const desktopWindow = navigator.userAgent.includes('Windows') ? getCurrentWindow() : null;
