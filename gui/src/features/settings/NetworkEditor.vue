<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import { useI18n } from 'vue-i18n';
import { AppButton, AppTextField, toast } from '@ui';
import type { NetworkSettings } from '@/bridge/types';
import { draftOf, formatValue, keys, limits, parseDraft, type Key } from './tuning';

const props = defineProps<{
  network: NetworkSettings;
  disabled: boolean;
  save: (patch: Partial<NetworkSettings>) => Promise<boolean>;
}>();
const { t } = useI18n();
const initial = computed(() => draftOf(props.network));
const draft = ref({ ...initial.value });
const parsed = computed(() => parseDraft(draft.value));
const dirty = computed(() => keys.some(k => draft.value[k] !== initial.value[k]));
const valid = computed(() => !Object.keys(parsed.value.errors).length);
function restore() { draft.value = { ...initial.value }; }
watch(() => keys.map(k => props.network[k]), (next, prev) => {
  if (next.some((n,i) => n !== prev[i])) restore();
});
function range(key: Key) {
  const [min,max] = limits[key];
  return (key === 'mtu' ? 'auto / ' : '') + `${formatValue(key, min)}–${formatValue(key, max)}`;
}
async function apply() {
  if (!valid.value || !dirty.value || props.disabled) return;
  if (await props.save(parsed.value.patch)) {
    restore();
    toast.success(t('settings.saved'));
  }
}
</script>

<template>
  <form class="flex flex-col gap-4" @submit.prevent="apply">
    <p class="text-caption-1 text-neutral-foreground-2">{{ t('settings.tuningHint') }}</p>
    <div class="grid gap-4 @lg:grid-cols-2">
      <div v-for="key in keys" :key="key" class="min-w-0">
        <AppTextField v-model="draft[key]" :label="t(`settings.fields.${key}`)" :disabled="disabled" mono
          :error="parsed.errors[key] === 'timeout' ? t('settings.timeoutError') : parsed.errors[key] ? t('settings.rangeError', { range: range(key) }) : null" />
        <p v-if="!parsed.errors[key]" class="mt-1 text-caption-1 text-neutral-foreground-3">{{ range(key) }}</p>
      </div>
    </div>
    <div class="flex flex-wrap items-center justify-end gap-2">
      <AppButton variant="text" class="mr-auto" :disabled="disabled" @click="draft = draftOf()">{{ t('settings.defaults') }}</AppButton>
      <AppButton :disabled="disabled || !dirty" @click="restore">{{ t('settings.revert') }}</AppButton>
      <AppButton variant="primary" type="submit" :disabled="disabled || !dirty || !valid">{{ t('settings.apply') }}</AppButton>
    </div>
  </form>
</template>
