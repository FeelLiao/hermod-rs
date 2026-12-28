import { commands } from '@/bridge/commands';
import { modeStore } from '@/ui/shared/mode';
import { watch } from 'vue';
import { settingsStore } from '@/stores/settings';

const roles = ['primary', 'onPrimary', 'primaryContainer', 'onPrimaryContainer', 'surface',
  'onSurface', 'surfaceContainer', 'surfaceContainerHigh', 'onSurfaceVariant', 'outlineVariant',
  'secondaryContainer', 'onSecondaryContainer', 'error'];

export function initAndroidColors() {
  const media = window.matchMedia('(prefers-color-scheme: dark)');
  const root = document.documentElement;
  let request = 0;
  let system: 'dark' | 'light' | undefined;
  function applyMode() {
    const pref = settingsStore.settings?.theme ?? 'system';
    modeStore.mode = pref === 'system' ? system ?? (media.matches ? 'dark' : 'light') : pref;
    root.dataset.mode = modeStore.mode;
    root.style.colorScheme = modeStore.mode;
  }
  async function refresh() {
    if (document.hidden) return;
    const id = ++request;
    const colors = await commands.androidColors().catch(() => null);
    if (id !== request) return;
    system = colors?.mode;
    applyMode();
    for (const role of roles) {
      const property = '--md-' + role.replace(/[A-Z]/g, c => '-' + c.toLowerCase());
      const light = colors?.light?.[role], dark = colors?.dark?.[role];
      if (light && dark && [light, dark].every(v => /^#[0-9a-f]{6}$/i.test(v))) {
        root.style.setProperty(property, `light-dark(${light}, ${dark})`);
      } else root.style.removeProperty(property);
    }
  }
  watch(() => settingsStore.settings?.theme, applyMode, { immediate:true });
  void refresh();
  window.addEventListener('focus', refresh);
  media.addEventListener('change', refresh);
  document.addEventListener('visibilitychange', refresh);
}
