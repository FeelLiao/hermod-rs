<script setup lang="ts">
import { MCard } from "@m3ui-vue/m3ui-vue";

withDefaults(
  defineProps<{
    title?: string;
    variant?: "default" | "strong";
    padded?: boolean;
  }>(),
  { variant: "default", padded: true },
);
</script>

<template>
  <MCard>
    <header
      v-if="title || $slots.header || $slots.actions"
      class="flex items-center justify-between gap-3 pb-3"
    >
      <slot name="header">
        <span v-if="title" class="text-sm font-semibold">{{ title }}</span>
      </slot>
      <div v-if="$slots.actions" class="flex items-center gap-2">
        <slot name="actions" />
      </div>
    </header>
    <slot />
  </MCard>
</template>
