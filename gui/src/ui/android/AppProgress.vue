<script setup lang="ts">
import { computed } from "vue";

const props = defineProps<{ value?: number | null; tone?: "accent" | "success" | "danger"; ariaLabel?: string }>();
const percentage = computed(() => props.value == null ? undefined : Math.max(0, Math.min(100, props.value)));
</script>

<template>
  <div class="md-progress" :data-tone="tone" role="progressbar" :aria-label="ariaLabel"
    aria-valuemin="0" aria-valuemax="100" :aria-valuenow="percentage">
    <div v-if="percentage != null" class="md-progress-fill" :style="{ width: `${percentage}%` }" />
    <div v-else class="md-progress-wait" />
  </div>
</template>

<style scoped>
.md-progress {
  width: 100%;
  height: 8px;
  border-radius: 8px;
  overflow: hidden;
  background: var(--md-outline-variant);
  color: var(--md-primary);
}
.md-progress[data-tone="success"] { color: var(--h-success); }
.md-progress[data-tone="danger"] { color: var(--md-error); }
.md-progress-fill { height: 100%; border-radius: inherit; background: currentColor; }
/* A static segmented track also identifies an unknown duration without motion. */
.md-progress-wait {
  height: 100%;
  background: linear-gradient(90deg, currentColor 0 16px, transparent 16px) 0 0 / 24px 100%;
}
@media (prefers-reduced-motion: no-preference) {
  .md-progress-fill { transition: width 140ms linear; }
  .md-progress-wait { animation: md-wait 800ms linear infinite; }
}
@keyframes md-wait {
  to { background-position: 24px 0; }
}
</style>
