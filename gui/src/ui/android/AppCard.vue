<script setup lang="ts">
withDefaults(defineProps<{
  title?: string;
  variant?: 'default' | 'strong';
  padded?: boolean;
}>(), { variant: 'default', padded: true });
</script>

<template>
  <section class="md-card flex min-w-0 flex-col gap-4" :class="[padded && 'p-4', variant === 'strong' && 'md-tonal']">
    <header v-if="title || $slots.header || $slots.actions" class="flex min-w-0 flex-wrap items-center justify-between gap-2">
      <slot name="header"><h2 v-if="title" class="text-lg font-semibold">{{ title }}</h2></slot>
      <div v-if="$slots.actions" class="flex max-w-full flex-wrap items-center gap-2"><slot name="actions" /></div>
    </header>
    <slot />
  </section>
</template>
