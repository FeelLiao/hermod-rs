<script setup lang="ts">
withDefaults(
  defineProps<{
    tone?: "neutral" | "accent" | "success" | "warning" | "danger" | "info";
  }>(),
  { tone: "neutral" },
);
</script>

<template>
  <span class="badge" :class="`badge--${tone}`">
    <slot />
  </span>
</template>

<style scoped>
.badge {
  display: inline-flex;
  align-items: center;
  gap: var(--spacingHorizontalXS);
  height: 20px;
  padding: 0 var(--spacingHorizontalS);
  border-radius: var(--borderRadiusCircular);
  border: 1px solid transparent;
  font-size: var(--fontSizeBase200);
  line-height: var(--lineHeightBase200);
  font-weight: var(--fontWeightSemibold);
  white-space: nowrap;
}

.badge--neutral {
  background: var(--colorNeutralBackground3);
  border-color: var(--colorNeutralStroke2);
  color: var(--colorNeutralForeground2);
}

.badge--accent {
  background: var(--colorBrandBackground2);
  color: var(--colorBrandForeground1);
}

.badge--success {
  background: var(--h-success-soft);
  color: var(--h-success);
}

.badge--warning {
  background: var(--h-warning-soft);
  color: var(--h-warning);
}

.badge--danger {
  background: var(--h-danger-soft);
  color: var(--h-danger);
}

.badge--info {
  background: var(--h-info-soft);
  color: var(--h-info);
}
</style>
