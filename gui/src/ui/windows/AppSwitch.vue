<script setup lang="ts">
import { modeStore } from "../shared/mode";

const model = defineModel<boolean>({ default: false });

defineProps<{ label?: string; disabled?: boolean }>();
</script>

<template>
  <!--
    原生 checkbox(role="switch") + sr-only：label 包裹提供整行命中区，
    键盘（Space）、鼠标点击与 UIA Toggle 都走浏览器原生通路；
    FvToggleSwitch 仅作视觉呈现（pointer-events: none）。
  -->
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
    <FvToggleSwitch
      :model-value="model"
      :theme="modeStore.mode"
      :disabled="disabled"
      style="pointer-events: none"
    />
  </label>
</template>
