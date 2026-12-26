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

function onInput(event: Event): void {
  model.value = (event.target as HTMLInputElement).value;
}
</script>

<template>
  <label class="field" :class="{ 'field--mono': mono, 'field--error': !!error }">
    <span v-if="label" class="field-label">{{ label }}</span>
    <input
      ref="inputRef"
      class="field-input"
      type="text"
      :value="model"
      :placeholder="placeholder"
      :disabled="disabled"
      :aria-label="ariaLabel"
      :aria-describedby="error ? errorId : undefined"
      :aria-invalid="error ? 'true' : undefined"
      spellcheck="false"
      @input="onInput"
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
  height: 32px;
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
  font-size: var(--fontSizeBase200);
}

.field-input::placeholder {
  color: var(--colorNeutralForeground4);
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
</style>
