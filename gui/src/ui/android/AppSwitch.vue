<script setup lang="ts">
import { useId } from 'vue';
import OptionLabel from '../shared/OptionLabel.vue';
import Icon from '../shared/Icon.vue';
import type { IconName } from '../shared/icons';
const model = defineModel<boolean>({ default: false });
const descriptionId = useId();
defineProps<{ label?: string; disabled?: boolean; icon?: IconName; description?: string }>();
</script>

<template>
  <label class="md-switch">
    <OptionLabel v-if="icon" :icon="icon" :title="label ?? ''" :desc="description" :description-id="descriptionId" />
    <span v-else class="copy">
      <span class="title">{{ label }}</span>
      <span v-if="description" :id="descriptionId" class="hint">{{ description }}</span>
    </span>
    <input v-model="model" type="checkbox" role="switch" :disabled="disabled" :aria-label="label"
      :aria-describedby="description ? descriptionId : undefined" />
    <span class="track" aria-hidden="true">
      <span class="thumb"><Icon name="check" :size="16" :stroke-width="2.5" /></span>
    </span>
  </label>
</template>

<style scoped>
.md-switch { position:relative; display:flex; align-items:center; gap:16px; min-height:48px; width:100%; text-align:start; cursor:pointer; }
.copy { display:grid; flex:1; min-width:0; gap:3px; }
.title { font-size:1rem; line-height:1.4; font-weight:550; color:var(--md-on-surface); }
.hint { font-size:.875rem; line-height:1.4; color:var(--md-on-surface-variant); }
input { position:absolute; inset:0; margin:0; opacity:0; width:100%; height:100%; cursor:inherit; z-index:1; }
.track { box-sizing:border-box; display:flex; align-items:center; flex:0 0 52px; width:52px; height:32px; background:var(--md-surface-container-high); border:2px solid var(--md-on-surface-variant); border-radius:32px; transition:background .16s, border-color .16s; }
.thumb { display:grid; place-items:center; width:24px; height:24px; margin-inline-start:2px; border-radius:50%; background:var(--md-on-surface-variant); color:var(--md-primary); transform:scale(.667); transition:transform .29s var(--md-spring), background .16s; }
.thumb svg { opacity:0; transform:scale(.55); transition:opacity .12s, transform .22s var(--md-arrive); }
input:checked + .track .thumb svg { opacity:1; transform:none; }
.track:dir(rtl) { --shift:-20px; }
input:checked + .track { background:var(--md-primary); border-color:var(--md-primary); }
input:checked + .track .thumb { transform:translateX(var(--shift,20px)); background:var(--md-on-primary); }
input:focus-visible + .track { outline:3px solid var(--md-primary); outline-offset:4px; }
input:enabled:active + .track { box-shadow:0 0 0 6px color-mix(in srgb,var(--md-primary) 12%,transparent); }
.md-switch:has(input:disabled) { opacity:.5; cursor:default; }
@media (prefers-reduced-motion:reduce) { .track,.thumb { transition:none; } }
</style>
