/* global document, localStorage, window */
// Runs before the first paint, so the start screen already has the theme VELORA last used, which can
// differ from the system's. Bootstrap.tsx keeps the value. A plain file because the policy forbids
// inline scripts.
try {
  const theme = localStorage.getItem('velora-theme');
  if (theme === 'dark' || theme === 'light') document.documentElement.dataset.theme = theme;
} catch {
  // Without storage the system's preference decides.
}

// On Windows 11 the window is see-through to Mica. lifecycle.rs says so before this runs.
if (window.__veloraMaterial) document.documentElement.dataset.material = '';
