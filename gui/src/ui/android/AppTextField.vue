<script setup lang="ts">
import { MTextField } from "@m3ui-vue/m3ui-vue";

const model = defineModel<string>({ default: "" });

defineProps<{
  label?: string;
  placeholder?: string;
  disabled?: boolean;
  mono?: boolean;
  error?: string | null;
  autofocus?: boolean;
}>();
</script>

<template>
  <div class="flex flex-col gap-1">
    <MTextField
      v-model="model"
      :label="label ?? ''"
      :placeholder="placeholder"
      :disabled="disabled"
      variant="outlined"
    />
    <span v-if="error" class="text-xs" style="color: var(--h-danger)">{{ error }}</span>
  </div>
</template>
