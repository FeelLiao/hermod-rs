<script setup lang="ts">
/** Fluent 卡片：半透明 layer + 1px stroke + 8px 圆角，支持标题与右侧动作槽。 */
withDefaults(
  defineProps<{
    title?: string;
    variant?: "default" | "strong";
    padded?: boolean;
  }>(),
  { variant: "default", padded: true },
);
</script>

<template>
  <section class="card" :class="[`card--${variant}`, { 'card--flush': padded === false }]">
    <header v-if="title || $slots.header || $slots.actions" class="card-head">
      <slot name="header">
        <h2 v-if="title" class="card-title">{{ title }}</h2>
      </slot>
      <div v-if="$slots.actions" class="card-actions">
        <slot name="actions" />
      </div>
    </header>
    <slot />
  </section>
</template>

<style scoped>
.card {
  display: flex;
  flex-direction: column;
  gap: 12px;
  min-width: 0;
  padding: 16px;
  border-radius: var(--h-radius-md);
  border: 1px solid var(--h-stroke);
  background: var(--h-layer);
}

.card--strong {
  background: var(--h-layer-strong);
}

.card--flush {
  padding: 0;
}

.card-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  min-width: 0;
}

.card-title {
  margin: 0;
  font-size: 13px;
  line-height: 18px;
  font-weight: 600;
  color: var(--h-foreground);
}

.card-actions {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-shrink: 0;
}
</style>
