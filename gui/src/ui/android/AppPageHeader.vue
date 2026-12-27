<script setup lang="ts">
defineProps<{ title: string; description?: string; divider?: boolean }>();
</script>

<template>
  <header class="flex flex-col gap-2 px-1">
    <h1 class="text-3xl font-semibold tracking-tight">{{ title }}</h1>
    <p v-if="description" class="text-sm text-neutral-foreground-2">{{ description }}</p>
    <div v-if="$slots.actions" class="flex flex-wrap items-center gap-2"><slot name="actions" /></div>
  </header>
</template>
