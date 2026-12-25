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
    <AppIcon name="chevron-down" :size="16" class="select-chevron" />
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
  padding: 0 var(--spacingHorizontalXXXL) 0 var(--spacingHorizontalM);
  border-radius: var(--borderRadiusMedium);
  border: 1px solid var(--colorNeutralStroke1);
  background: var(--colorNeutralBackground1);
  color: var(--colorNeutralForeground1);
  font-family: var(--fontFamilyBase);
  font-size: var(--fontSizeBase300);
  line-height: var(--lineHeightBase300);
  appearance: none;
  cursor: pointer;
  transition:
    background-color var(--durationFast) var(--curveLinear),
    border-color var(--durationFast) var(--curveLinear);
}

.select-input:hover:not(:disabled) {
  border-color: var(--colorNeutralStroke1Hover);
  background: var(--colorNeutralBackground1Hover);
}

.select-input:focus-visible {
  outline: none;
  border-color: var(--colorCompoundBrandStroke);
  box-shadow: inset 0 calc(var(--strokeWidthThick) * -1) 0 var(--colorCompoundBrandStroke);
}

.select-input:disabled {
  background: var(--colorNeutralBackgroundDisabled);
  border-color: var(--colorNeutralStrokeDisabled);
  color: var(--colorNeutralForegroundDisabled);
  cursor: default;
}

.select-chevron {
  position: absolute;
  right: var(--spacingHorizontalS);
  pointer-events: none;
  color: var(--colorNeutralForeground2);
}
</style>
