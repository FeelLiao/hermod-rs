<script setup lang="ts">
import AppIcon from "./Icon.vue";

export interface SelectOption {
  value: string;
  label: string;
}

defineProps<{
  modelValue: string;
  options: SelectOption[];
  disabled?: boolean;
  ariaLabel?: string;
}>();

const emit = defineEmits<{ "update:modelValue": [value: string] }>();

function onChange(event: Event): void {
  emit("update:modelValue", (event.target as HTMLSelectElement).value);
}
</script>

<template>
  <span class="select">
    <select
      class="select-input"
      :value="modelValue"
      :disabled="disabled"
      :aria-label="ariaLabel"
      @change="onChange"
    >
      <option v-for="option in options" :key="option.value" :value="option.value">
        {{ option.label }}
      </option>
    </select>
    <AppIcon name="chevron-down" :size="14" class="select-chevron" />
  </span>
</template>

<style scoped>
.select {
  position: relative;
  display: inline-flex;
  align-items: center;
  min-width: 140px;
}

.select-input {
  width: 100%;
  height: 32px;
  padding: 0 30px 0 10px;
  border-radius: var(--h-radius-sm);
  border: 1px solid var(--h-stroke-strong);
  border-bottom-color: color-mix(in srgb, var(--h-foreground) 42%, transparent);
  background: var(--h-control);
  color: var(--h-foreground);
  font-size: 13px;
  line-height: 1;
  appearance: none;
  cursor: pointer;
}

.select-input:hover:not(:disabled) {
  background: var(--h-control-hover);
}

.select-input:focus-visible {
  outline: none;
  box-shadow: inset 0 -2px 0 var(--h-focus);
}

.select-input:disabled {
  opacity: 0.5;
  cursor: default;
}

.select-chevron {
  position: absolute;
  right: 8px;
  pointer-events: none;
  color: var(--h-ink2);
}
</style>
