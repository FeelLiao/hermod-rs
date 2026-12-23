<script setup lang="ts">
defineProps<{ title: string; message?: string }>();
</script>

<template>
  <div class="flex flex-col items-center justify-center gap-2 py-10 text-center">
    <p class="text-sm font-semibold opacity-80">{{ title }}</p>
    <p v-if="message" class="text-xs opacity-60">{{ message }}</p>
    <div v-if="$slots.default" class="mt-2">
      <slot />
    </div>
  </div>
</template>
