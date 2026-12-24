<script setup lang="ts">
import { MButton } from "@m3ui-vue/m3ui-vue";

defineProps<{
  variant?: "primary" | "secondary" | "outline" | "text" | "danger";
  disabled?: boolean;
}>();

defineEmits<{ click: [] }>();

const variantMap = {
  primary: "filled",
  secondary: "tonal",
  outline: "outlined",
  text: "text",
  danger: "filled",
} as const;
</script>

<template>
  <MButton
    :variant="variantMap[variant ?? 'primary']"
    :disabled="disabled"
    @click="$emit('click')"
  >
    <slot />
  </MButton>
</template>
