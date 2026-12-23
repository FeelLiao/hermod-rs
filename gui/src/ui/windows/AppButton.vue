<script setup lang="ts">
import { modeStore } from "../shared/mode";

// 统一接口（src/ui/shared/types.ts 注释）：variant 语义由平台映射；
// theme 跟随系统颜色事件的明暗模式。
defineProps<{
  variant?: "primary" | "secondary" | "outline" | "text";
  disabled?: boolean;
}>();

defineEmits<{ click: [] }>();
</script>

<template>
  <FvButton :theme="modeStore.mode" :disabled="disabled" @click="$emit('click')">
    <slot />
  </FvButton>
</template>
