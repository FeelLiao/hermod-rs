<script setup lang="ts">
import { modeStore } from "../shared/mode";

const model = defineModel<string>({ default: "" });

defineProps<{ label?: string; placeholder?: string; disabled?: boolean }>();
</script>

<template>
  <label class="flex flex-col gap-1">
    <span v-if="label" class="text-xs opacity-70">{{ label }}</span>
    <FvTextField
      v-model="model"
      :theme="modeStore.mode"
      :disabled="disabled"
      :placeholder="placeholder"
    />
  </label>
</template>
