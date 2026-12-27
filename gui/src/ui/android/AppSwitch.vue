<script setup lang="ts">
import { MSwitch } from '@m3ui-vue/m3ui-vue';
import type { IconName } from '../shared/icons';
const model = defineModel<boolean>({ default: false });
defineProps<{ label?: string; disabled?: boolean; icon?: IconName; description?: string }>();
</script>

<template>
  <MSwitch class="md-switch" v-model="model" :label="label" :description="description" :disabled="disabled" :icon="false" />
</template>
