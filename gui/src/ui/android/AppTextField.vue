<script setup lang="ts">
import { onMounted, ref, useId } from 'vue';
const model = defineModel<string>({ default: '' });
const props = defineProps<{
  label?: string;
  ariaLabel?: string;
  placeholder?: string;
  disabled?: boolean;
  mono?: boolean;
  error?: string | null;
  autofocus?: boolean;
}>();
const field = ref<HTMLInputElement>();
const errorId = useId();
onMounted(() => { if (props.autofocus) field.value?.focus(); });
function onKey(event: KeyboardEvent) {
  if (event.isComposing) event.stopPropagation();
}
</script>

<template>
  <label class="md-field flex min-w-0 flex-col gap-1">
    <span v-if="label" class="px-1 text-sm font-medium">{{ label }}</span>
    <input ref="field" v-model="model" :placeholder="placeholder" :aria-label="ariaLabel" :disabled="disabled"
      :aria-invalid="!!error" :aria-describedby="error ? errorId : undefined" :class="mono && 'font-mono'"
      type="text" :autocorrect="mono ? 'off' : undefined" :autocapitalize="mono ? 'none' : undefined" :spellcheck="!mono" autocomplete="off"
      @keydown="onKey" />
    <span v-if="error" :id="errorId" class="px-1 text-xs text-danger" role="alert">{{ error }}</span>
  </label>
</template>
