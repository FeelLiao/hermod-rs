<script setup lang="ts">
/** Fluent 2 卡片：NeutralBackground1 表面 + NeutralStroke2 描边 + XLarge 8px 圆角。 */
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
  gap: var(--spacingVerticalM);
  min-width: 0;
  padding: var(--spacingHorizontalL);
  border-radius: var(--borderRadiusXLarge);
  border: 1px solid var(--colorNeutralStroke2);
  background: var(--colorNeutralBackground1);
  color: var(--colorNeutralForeground1);
}

.card--strong {
  background: var(--colorNeutralBackground3);
}

.card--flush {
  padding: 0;
}

.card-head {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: var(--spacingHorizontalM);
  min-width: 0;
}

.card-title {
  margin: 0;
  font-family: var(--fontFamilyBase);
  font-size: var(--fontSizeBase400);
  line-height: var(--lineHeightBase400);
  font-weight: var(--fontWeightSemibold);
  color: var(--colorNeutralForeground1);
}

.card-actions {
  display: flex;
  flex-wrap: wrap;
  max-width: 100%;
  align-items: center;
  gap: var(--spacingHorizontalS);
  flex-shrink: 0;
}
</style>
