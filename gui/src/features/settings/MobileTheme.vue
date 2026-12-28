<script setup lang="ts">
import { useI18n } from 'vue-i18n';
import type { Settings } from '@/bridge/types';
import Icon from '@/ui/shared/Icon.vue';
const { t } = useI18n();
const modes = ['system', 'light', 'dark'] as const;
defineProps<{theme: Settings['theme']; disabled: boolean}>();
defineEmits<{change: [value: Settings['theme']]}>();
</script>

<template>
  <fieldset class="min-w-0" :disabled="disabled">
    <legend class="sr-only">{{ t('settings.theme') }}</legend>
    <div class="grid grid-cols-3 gap-2">
      <label v-for="mode in modes" :key="mode" class="theme-tile">
        <input type="radio" class="sr-only" name="theme" :value="mode" :checked="(theme || 'system') === mode" @change="$emit('change',mode)" />
        <span class="preview" aria-hidden="true">
          <span v-for="tone in (mode === 'system' ? ['light','dark'] : [mode])" :key="tone" :style="{colorScheme:tone}" class="sample" />
          <span class="mark"><Icon name="check" :size="16" /></span>
        </span>
        <span>{{ t(`settings.themes.${mode}`) }}</span>
      </label>
    </div>
  </fieldset>
</template>

<style scoped>
.theme-tile { display:grid; justify-items:center; align-content:start; gap:8px; font-size:13px; line-height:18px; text-align:center; padding:10px 5px; border-radius:22px; background:var(--md-surface-container); transition:background-color .2s; }
.theme-tile:has(:checked) { background:var(--md-secondary-container); color:var(--md-on-secondary-container); font-weight:600; }
.theme-tile:has(:focus-visible) { outline:2px solid var(--md-primary); }
.preview { width:min(90%,104px); height:64px; position:relative; border-radius:15px; isolation:isolate; overflow:hidden; }
.sample { position:absolute; inset:0; background:var(--md-surface); }
.sample + .sample { clip-path:polygon(70% 0,100% 0,100% 100%,30% 100%); }
.sample::before,.sample::after { content:''; position:absolute; inset:10px 10px auto; height:23px; border-radius:8px; background:var(--md-primary-container); }
.sample::after { inset:39px auto auto 10px; width:38%; height:12px; background:var(--md-primary); }
.mark { position:absolute; right:5px; bottom:5px; display:grid; place-items:center; width:22px; height:22px; border-radius:100%; background:var(--md-primary); color:var(--md-on-primary); transform:scale(0); transition:transform .25s var(--md-spring); }
input:checked + .preview .mark { transform:scale(1); }
@media (prefers-reduced-motion:reduce) { .mark,.theme-tile { transition:none; } }
</style>
