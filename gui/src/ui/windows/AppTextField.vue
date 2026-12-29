<script setup lang="ts">
import { onMounted, ref, useId } from "vue";

const model = defineModel<string>({ default: "" });

const props = defineProps<{
  label?: string;
  placeholder?: string;
  disabled?: boolean;
  mono?: boolean;
  error?: string | null;
  autofocus?: boolean;
  /** 无可见 label 时提供给屏幕阅读器的名称（设置卡片行等处）。 */
  ariaLabel?: string;
}>();

const inputRef = ref<HTMLInputElement | null>(null);
const errorId = useId();

onMounted(() => {
  if (props.autofocus) inputRef.value?.focus();
});

// Enter and Escape belong to the IME while a name or transfer code is being composed.
function onKey(event: KeyboardEvent) {
  if (event.isComposing) event.stopPropagation();
}
</script>

<template>
  <label class="field" :class="{ 'field--mono': mono, 'field--error': !!error }">
    <span v-if="label" class="field-label">{{ label }}</span>
    <input
      ref="inputRef"
      class="field-input"
      type="text"
      v-model="model"
      :placeholder="placeholder"
      :disabled="disabled"
      :aria-label="ariaLabel"
      :aria-describedby="error ? errorId : undefined"
      :aria-invalid="error ? 'true' : undefined"
      autocomplete="off"
      spellcheck="false"
      @keydown="onKey"
    />
    <span v-if="error" :id="errorId" class="field-error" role="alert">{{ error }}</span>
  </label>
</template>

<style scoped>
.field {
  display: flex;
  flex-direction: column;
  gap: var(--spacingVerticalXS);
  min-width: 0;
}

.field-label {
  font-size: var(--fontSizeBase200);
  line-height: var(--lineHeightBase200);
  color: var(--colorNeutralForeground2);
}

.field-input {
  width: 100%;
  min-height: 32px;
  min-width: 0;
  padding: 0 var(--spacingHorizontalM);
  border-radius: var(--borderRadiusMedium);
  border: 1px solid var(--colorNeutralStroke1);
  background: var(--colorNeutralBackground1);
  color: var(--colorNeutralForeground1);
  font-family: var(--fontFamilyBase);
  font-size: var(--fontSizeBase300);
  line-height: var(--lineHeightBase300);
  transition:
    background-color var(--durationFast) var(--curveLinear),
    border-color var(--durationFast) var(--curveLinear);
}

.field--mono .field-input {
  font-family: var(--fontFamilyMonospace);
}

.field-input::placeholder {
  color: var(--colorNeutralForeground3);
}

.field-input:hover:not(:disabled) {
  border-color: var(--colorNeutralStroke1Hover);
  background: var(--colorNeutralBackground1Hover);
}

.field-input:focus-visible {
  outline: none;
  border-color: var(--colorCompoundBrandStroke);
  box-shadow: inset 0 calc(var(--strokeWidthThick) * -1) 0 var(--colorCompoundBrandStroke);
}

.field-input:disabled {
  background: var(--colorNeutralBackgroundDisabled);
  border-color: var(--colorNeutralStrokeDisabled);
  color: var(--colorNeutralForegroundDisabled);
  cursor: default;
}

.field--error .field-input {
  border-color: var(--h-danger);
}

.field--error .field-input:focus-visible {
  box-shadow: inset 0 calc(var(--strokeWidthThick) * -1) 0 var(--h-danger);
}

.field-error {
  font-size: var(--fontSizeBase200);
  line-height: var(--lineHeightBase200);
  color: var(--h-danger);
}

@media (forced-colors: active) {
  .field-input:focus-visible { outline: 2px solid Highlight; }
}
</style>
