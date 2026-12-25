<script setup lang="ts">
/**
 * 页面标题区（fluent-patterns）：每页唯一 h1（title3 24/32）+ 可选说明 + 页面工具栏槽。
 */
defineProps<{ title: string; description?: string; divider?: boolean }>();
</script>

<template>
  <header class="flex flex-col gap-3">
    <div class="flex flex-wrap items-end justify-between gap-4">
      <div class="min-w-0">
        <h1 class="f-title-3 text-neutral-foreground-1">{{ title }}</h1>
        <p v-if="description" class="f-body-1 m-0 mt-1 text-neutral-foreground-2">
          {{ description }}
        </p>
      </div>
      <div v-if="$slots.actions" class="flex flex-wrap items-center justify-end gap-2">
        <slot name="actions" />
      </div>
    </div>
    <div v-if="divider" class="h-px w-full bg-neutral-stroke-2" aria-hidden="true" />
  </header>
</template>
