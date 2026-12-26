<script setup lang="ts">
import { useI18n } from "vue-i18n";
import { AppSwitch } from "@ui";

const { t } = useI18n();
const pair = defineModel<boolean>({ required: true });
defineProps<{ disabled: boolean }>();
</script>

<template>
  <AppSwitch v-model="pair" icon="devices" :label="t('transfer.pairOption')"
    :description="t('transfer.pairHint')" :disabled="disabled" />
</template>
