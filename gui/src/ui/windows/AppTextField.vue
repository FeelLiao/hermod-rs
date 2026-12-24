<script setup lang="ts">
import { onMounted, ref } from "vue";

const model = defineModel<string>({ default: "" });

const props = defineProps<{
  label?: string;
  placeholder?: string;
  disabled?: boolean;
  mono?: boolean;
  error?: string | null;
  autofocus?: boolean;
}>();

const inputRef = ref<HTMLInputElement | null>(null);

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
      :aria-invalid="error ? 'true' : undefined"
      spellcheck="false"
      @input="onInput"
    />
    <span v-if="error" class="field-error" role="alert">{{ error }}</span>
  </label>
</template>

<style scoped>
.field {
  display: flex;
  flex-direction: column;
  gap: 4px;
  min-width: 0;
}

.field-label {
  font-size: 12px;
  line-height: 16px;
  color: var(--h-ink2);
}

.field-input {
  width: 100%;
  height: 32px;
  padding: 0 10px;
  border-radius: var(--h-radius-sm);
  border: 1px solid var(--h-stroke-strong);
  border-bottom-color: color-mix(in srgb, var(--h-foreground) 42%, transparent);
  background: var(--h-control);
  color: var(--h-foreground);
  font-size: 13px;
  line-height: 1;
  transition:
    background-color var(--h-motion-fast) linear,
    border-color var(--h-motion-fast) linear;
}

.field--mono .field-input {
  font-family: var(--h-font-mono);
  font-size: 12px;
}

.field-input::placeholder {
  color: var(--h-ink3);
}

.field-input:hover:not(:disabled) {
  background: var(--h-control-hover);
}

.field-input:focus-visible {
  outline: none;
  box-shadow: inset 0 -2px 0 var(--h-focus);
}

.field-input:disabled {
  opacity: 0.55;
  cursor: default;
}

.field--error .field-input {
  border-bottom-color: var(--h-danger);
}

.field--error .field-input:focus-visible {
  box-shadow: inset 0 -2px 0 var(--h-danger);
}

.field-error {
  font-size: 12px;
  line-height: 16px;
  color: var(--h-danger);
}
</style>
