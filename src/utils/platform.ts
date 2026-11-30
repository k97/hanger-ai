/** macOS, where the shortcut key is Command; read when asked, so a test can stub `navigator.platform`. */
export const isMac = (): boolean => /Mac/i.test(navigator.platform);
