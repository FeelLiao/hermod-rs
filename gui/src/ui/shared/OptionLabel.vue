<script setup lang="ts">
import Icon from './Icon.vue';
import type { IconName } from './icons';

defineProps<{ icon: IconName; title: string; desc?: string; descriptionId?: string }>();
</script>

<template>
  <span class="flex min-w-0 flex-1 items-center gap-4">
    <Icon :name="icon" :size="20" class="text-neutral-foreground-2" />
    <span class="flex min-w-0 flex-col gap-0.5 [overflow-wrap:anywhere]">
      <span class="text-body-1 font-medium">{{ title }}</span>
      <span v-if="desc" :id="descriptionId" class="text-caption-1 text-neutral-foreground-3">{{ desc }}</span>
    </span>
  </span>
</template>
