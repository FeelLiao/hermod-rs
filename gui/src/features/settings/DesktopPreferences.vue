<script setup lang="ts">
import { computed, ref } from 'vue';
import { useI18n } from 'vue-i18n';
import { AppButton, AppIcon, AppSelect, AppSwitch, toast } from '@ui';
import { commands } from '@/bridge/commands';
import type { Settings } from '@/bridge/types';
import SettingsCard from './SettingsCard.vue';

const props = defineProps<{
  settings: Settings;
  disabled: boolean;
  save: (patch: Partial<Settings>) => Promise<boolean>;
}>();
const { t } = useI18n();
const themes = ['system', 'light', 'dark'] as const;
const levels = ['off', 'error', 'warn', 'info', 'debug', 'trace'] as const;
const toggles = ['reduceMotion', 'hideNetwork', 'quiet'] as const;
const themeOptions = computed(() => themes.map(value => ({value, label: t(`settings.themes.${value}`)})));
const levelOptions = computed(() => levels.map(value => ({value, label: t(`settings.levels.${value}`)})));
const choosing = ref(false);
async function chooseDirectory() {
  if (choosing.value || props.disabled) return;
  choosing.value = true;
  try {
    const path = await commands.pickExportDirectory();
    if (path) await props.save({exportDirectory: path});
  } catch (error) {
    toast.error(t('settings.saveFailed', {error: String(error)}));
  } finally { choosing.value = false; }
}
</script>

<template>
  <SettingsCard icon="theme" :title="t('settings.theme')" :desc="t('settings.themeHint')">
    <AppSelect :model-value="settings.theme ?? 'system'" :options="themeOptions" :aria-label="t('settings.theme')" :disabled="disabled"
      @update:model-value="value => save({theme: value as Settings['theme']})" />
  </SettingsCard>
  <SettingsCard icon="diagnostics" :title="t('settings.logLevel')" :desc="t('settings.logHint')">
    <AppSelect :model-value="settings.logLevel ?? 'info'" :options="levelOptions" :aria-label="t('settings.logLevel')" :disabled="disabled"
      @update:model-value="value => save({logLevel: value as Settings['logLevel']})" />
  </SettingsCard>
  <SettingsCard icon="folder" :title="t('settings.exportDirectory')" :desc="settings.exportDirectory || t('settings.askDirectory')">
    <div class="flex flex-wrap items-center gap-2">
      <AppButton v-if="settings.exportDirectory" variant="text" :disabled="disabled || choosing" @click="save({exportDirectory:null})">{{ t('settings.ask') }}</AppButton>
      <AppButton :disabled="disabled || choosing" @click="chooseDirectory"><AppIcon name="folder" />{{ t('settings.browse') }}</AppButton>
    </div>
  </SettingsCard>
  <SettingsCard icon="settings" :title="t('settings.preferences')" :desc="t('settings.preferencesHint')">
    <template #details>
      <div class="flex flex-col gap-2">
        <AppSwitch v-for="key in toggles" :key="key" :label="t(`settings.${key}`)" :disabled="disabled"
          :model-value="settings[key] ?? false" @update:model-value="value => save({[key]: value})" />
      </div>
    </template>
  </SettingsCard>
</template>
