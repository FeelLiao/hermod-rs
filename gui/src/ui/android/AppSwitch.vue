<script setup lang="ts">
import { MSwitch } from "@m3ui-vue/m3ui-vue";

const model = defineModel<boolean>({ default: false });

defineProps<{ label?: string; disabled?: boolean }>();
</script>

<template>
  <!-- 与 Windows 适配层同构：原生 checkbox 承载交互，MSwitch 仅作视觉。 -->
  <label class="flex w-full cursor-pointer items-center justify-between gap-3">
    <span v-if="label">{{ label }}</span>
    <input
      type="checkbox"
      role="switch"
      class="sr-only"
      :checked="model"
      :disabled="disabled"
      :aria-label="label"
      @change="model = ($event.target as HTMLInputElement).checked"
    />
    <MSwitch
      :model-value="model"
      :disabled="disabled"
      style="pointer-events: none"
    />
  </label>
</template>
