<script setup lang="ts">
import { MEmptyState } from "@m3ui-vue/m3ui-vue";

defineProps<{ title: string; message?: string }>();
</script>

<template>
  <MEmptyState :title="title" :description="message">
    <template v-if="$slots.default" #actions>
      <slot />
    </template>
  </MEmptyState>
</template>
