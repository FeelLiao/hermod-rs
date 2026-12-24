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
  gap: 4px;
  height: 20px;
  padding: 0 8px;
  border-radius: 999px;
  border: 1px solid transparent;
  font-size: 11px;
  font-weight: 600;
  line-height: 1;
  white-space: nowrap;
}

.badge--neutral {
  background: var(--h-control);
  border-color: var(--h-stroke);
  color: var(--h-ink2);
}

.badge--accent {
  background: var(--h-accent-soft);
  color: var(--h-accent);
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
