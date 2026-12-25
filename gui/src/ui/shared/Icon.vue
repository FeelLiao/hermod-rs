<script setup lang="ts">
import { computed } from "vue";

import { icons, type IconName } from "./icons";

const props = withDefaults(
  defineProps<{ name: IconName; size?: number; strokeWidth?: number }>(),
  { size: 16, strokeWidth: 1.5 },
);

// 图标定义均为本仓库内静态字符串，不含外部输入。
const markup = computed(() => icons[props.name] ?? icons.file);
</script>

<template>
  <svg
    class="h-icon"
    :width="size"
    :height="size"
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    :stroke-width="strokeWidth"
    stroke-linecap="round"
    stroke-linejoin="round"
    aria-hidden="true"
    focusable="false"
    v-html="markup"
  />
</template>

<style scoped>
.h-icon {
  display: inline-block;
  flex-shrink: 0;
  vertical-align: middle;
}
</style>
