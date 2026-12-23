<script setup lang="ts">
// value 为 null 表示不确定进度（VFluent3 用 loading 表达）。
const props = defineProps<{ value?: number | null }>();
</script>

<template>
  <FvProgressBar
    :model-value="props.value ?? 0"
    :loading="props.value == null"
  />
</template>
