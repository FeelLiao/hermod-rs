<script setup lang="ts">
import Icon from '../shared/Icon.vue';
import type { IconName } from '../shared/icons';
defineProps<{ title: string; message?: string; icon?: IconName }>();
</script>

<template>
  <div class="md-empty flex flex-col items-center gap-2 px-3 py-8 text-center">
    <span class="md-emblem mb-2 grid size-18 place-items-center"><Icon :name="icon ?? 'inbox'" :size="36" /></span>
    <p class="text-lg font-medium">{{ title }}</p>
    <p v-if="message" class="max-w-xs text-sm text-neutral-foreground-2">{{ message }}</p>
    <div v-if="$slots.default" class="mt-3"><slot /></div>
  </div>
</template>
