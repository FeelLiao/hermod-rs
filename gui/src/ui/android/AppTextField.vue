<script setup lang="ts">
import { MTextField } from "@m3ui-vue/m3ui-vue";

const model = defineModel<string>({ default: "" });

defineProps<{ label?: string; placeholder?: string; disabled?: boolean }>();
</script>

<template>
  <MTextField
    v-model="model"
    :label="label ?? ''"
    :placeholder="placeholder"
    :disabled="disabled"
    variant="outlined"
  />
</template>
