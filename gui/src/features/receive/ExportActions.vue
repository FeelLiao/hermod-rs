<script setup lang="ts">
import { useI18n } from "vue-i18n";
import { AppButton, AppIcon } from "@ui";

defineProps<{
  id: string;
  archive: boolean;
  fileName: string;
  exporting: { id: string; raw: boolean } | null;
  primary?: boolean;
}>();
defineEmits<{ save: [id: string, raw: boolean] }>();
const { t } = useI18n();
</script>

<template>
  <AppButton
    :variant="primary ? 'primary' : 'secondary'"
    :disabled="exporting !== null"
    :aria-label="`${t(archive ? 'inbox.extract' : 'inbox.export')} · ${fileName}`"
    @click="$emit('save', id, false)"
  >
    <AppIcon :name="archive ? 'folder' : 'download'" />
    {{ exporting?.id === id && !exporting.raw ? t(archive ? 'inbox.extracting' : 'inbox.exporting') : t(archive ? 'inbox.extract' : 'inbox.export') }}
  </AppButton>
  <AppButton v-if="archive" variant="text" :disabled="exporting !== null"
    :aria-label="`${t('inbox.saveRaw')} · ${fileName}`" @click="$emit('save', id, true)">
    <AppIcon name="download" />
    {{ t(exporting?.id === id && exporting.raw ? 'inbox.exporting' : 'inbox.saveRaw') }}
  </AppButton>
</template>
