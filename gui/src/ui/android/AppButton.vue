<script setup lang="ts">
import { MButton } from "@m3ui-vue/m3ui-vue";

withDefaults(defineProps<{
  variant?: "primary" | "secondary" | "outline" | "text" | "danger";
  disabled?: boolean;
  type?: 'button' | 'submit' | 'reset';
}>(), { variant: 'primary', type: 'button' });

defineEmits<{ click: [] }>();
const variantMap = { primary: 'filled', secondary: 'tonal', outline: 'outlined', text: 'text', danger: 'filled' } as const;
</script>

<template>
  <MButton class="md-action" :class="`md-action--${variant}`" :type="type" :variant="variantMap[variant]"
    :color="variant === 'danger' ? 'error' : 'primary'" :disabled="disabled" morph @click="$emit('click')">
    <slot />
  </MButton>
</template>
