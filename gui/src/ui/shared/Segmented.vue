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
  border-radius: var(--borderRadiusLarge);
  border: 1px solid var(--colorNeutralStroke2);
  background: var(--colorNeutralBackground3);
}

.segmented-pill {
  position: absolute;
  top: 2px;
  left: 2px;
  width: calc((100% - 4px) / var(--seg-count));
  height: calc(100% - 4px);
  border-radius: var(--borderRadiusMedium);
  border: 1px solid var(--colorNeutralStroke1);
  background: var(--colorNeutralBackground1);
  box-shadow: var(--shadow2);
  transform: translateX(calc(var(--seg-index) * 100%));
  transition: transform var(--durationGentle) var(--curveDecelerateMax);
}

.segmented-item {
  position: relative;
  z-index: 1;
  height: 28px;
  padding: 0 var(--spacingHorizontalM);
  border: none;
  border-radius: var(--borderRadiusMedium);
  background: transparent;
  color: var(--colorNeutralForeground2);
  font-family: var(--fontFamilyBase);
  font-size: var(--fontSizeBase300);
  line-height: var(--lineHeightBase300);
  font-weight: var(--fontWeightMedium);
  white-space: nowrap;
  cursor: pointer;
  transition: color var(--durationFast) var(--curveLinear);
}

.segmented-item:hover:not(:disabled) {
  color: var(--colorNeutralForeground1);
}

.segmented-item.active {
  color: var(--colorNeutralForeground1);
  font-weight: var(--fontWeightSemibold);
}

.segmented-item:disabled {
  color: var(--colorNeutralForegroundDisabled);
  cursor: default;
}

.segmented-item:focus-visible {
  outline: var(--strokeWidthThick) solid var(--colorCompoundBrandStroke);
  outline-offset: 1px;
}
</style>
