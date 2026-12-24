<script setup lang="ts">
import { computed } from "vue";

export interface SegmentedOption {
  value: string;
  label: string;
}

const props = defineProps<{
  modelValue: string;
  options: SegmentedOption[];
  disabled?: boolean;
  ariaLabel?: string;
}>();

const emit = defineEmits<{ "update:modelValue": [value: string] }>();

const activeIndex = computed(() => {
  const index = props.options.findIndex((option) => option.value === props.modelValue);
  return index >= 0 ? index : 0;
});

const count = computed(() => Math.max(1, props.options.length));
</script>

<template>
  <div
    class="segmented"
    role="radiogroup"
    :aria-label="ariaLabel"
    :style="{ '--seg-count': count, '--seg-index': activeIndex }"
  >
    <span class="segmented-pill" aria-hidden="true" />
    <button
      v-for="option in options"
      :key="option.value"
      class="segmented-item"
      :class="{ active: option.value === modelValue }"
      type="button"
      role="radio"
      :aria-checked="option.value === modelValue"
      :disabled="disabled"
      @click="emit('update:modelValue', option.value)"
    >
      {{ option.label }}
    </button>
  </div>
</template>

<style scoped>
.segmented {
  position: relative;
  display: inline-grid;
  grid-template-columns: repeat(var(--seg-count), minmax(0, 1fr));
  padding: 2px;
  border-radius: 6px;
  border: 1px solid var(--h-stroke);
  background: var(--h-control);
}

.segmented-pill {
  position: absolute;
  top: 2px;
  left: 2px;
  width: calc((100% - 4px) / var(--seg-count));
  height: calc(100% - 4px);
  border-radius: 4px;
  border: 1px solid var(--h-stroke);
  background: var(--h-control-checked);
  box-shadow: 0 1px 2px color-mix(in srgb, var(--h-foreground) 12%, transparent);
  transform: translateX(calc(var(--seg-index) * 100%));
  transition: transform var(--h-motion-slow) var(--h-ease-standard);
}

.segmented-item {
  position: relative;
  z-index: 1;
  height: 28px;
  padding: 0 12px;
  border: none;
  border-radius: 4px;
  background: transparent;
  color: var(--h-ink2);
  font-size: 12px;
  font-weight: 500;
  white-space: nowrap;
  cursor: pointer;
  transition: color var(--h-motion-med) linear;
}

.segmented-item:hover:not(:disabled) {
  color: var(--h-foreground);
}

.segmented-item.active {
  color: var(--h-foreground);
  font-weight: 600;
}

.segmented-item:disabled {
  opacity: 0.5;
  cursor: default;
}

.segmented-item:focus-visible {
  outline: 2px solid var(--h-focus);
  outline-offset: 1px;
}
</style>
