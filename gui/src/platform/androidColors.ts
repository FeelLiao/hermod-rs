import { commands } from '@/bridge/commands';
import { modeStore } from '@/ui/shared/mode';

const roles = ['primary', 'onPrimary', 'primaryContainer', 'onPrimaryContainer', 'surface',
  'onSurface', 'surfaceContainer', 'surfaceContainerHigh', 'onSurfaceVariant', 'outlineVariant'];

export function initAndroidColors() {
  const media = window.matchMedia('(prefers-color-scheme: dark)');
  const root = document.documentElement;
  let request = 0;
  async function refresh() {
    if (document.hidden) return;
    const id = ++request;
    const colors = await commands.androidColors().catch(() => null);
    if (id !== request) return;
    modeStore.mode = colors?.mode ?? (media.matches ? 'dark' : 'light');
    root.dataset.mode = modeStore.mode;
    root.style.colorScheme = modeStore.mode;
    for (const role of roles) {
      const property = '--md-' + role.replace(/[A-Z]/g, c => '-' + c.toLowerCase());
      const value = colors?.tokens?.[role];
      if (value && /^#[0-9a-f]{6}$/i.test(value)) root.style.setProperty(property, value);
      else root.style.removeProperty(property);
    }
  }
  void refresh();
  media.addEventListener('change', refresh);
  document.addEventListener('visibilitychange', refresh);
}
