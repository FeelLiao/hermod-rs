<script setup lang="ts">
// Windows 卡片：WinUI ContentDialog/Expander 风格由 token 派生，首期用语义样式。
</script>

<template>
  <div class="rounded-lg border p-4" style="background: var(--h-surface); border-color: var(--h-outline)">
    <slot />
  </div>
</template>
