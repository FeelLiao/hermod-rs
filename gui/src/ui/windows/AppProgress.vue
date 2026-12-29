<script setup lang="ts">
import { computed } from "vue";

const props = withDefaults(
  defineProps<{ value?: number | null; tone?: "accent" | "success" | "danger" }>(),
  { tone: "accent" },
);

const clamped = computed(() => Math.max(0, Math.min(100, props.value ?? 0)));
const indeterminate = computed(() => props.value == null);
</script>

<template>
  <div
    class="progress"
    role="progressbar"
    aria-valuemin="0"
    aria-valuemax="100"
    :aria-valuenow="indeterminate ? undefined : Math.round(clamped)"
    :data-tone="tone"
  >
    <div v-if="!indeterminate" class="progress-bar" :style="{ width: `${clamped}%` }" />
    <div v-else class="progress-indeterminate" />
  </div>
</template>

<style scoped>
.progress {
  --progress-color: var(--colorCompoundBrandBackground);
  position: relative;
  width: 100%;
  height: 4px;
  border-radius: var(--borderRadiusSmall);
  background: var(--colorNeutralBackground4);
  overflow: hidden;
}

.progress[data-tone="success"] {
  --progress-color: var(--h-success);
}

.progress[data-tone="danger"] {
  --progress-color: var(--h-danger);
}

.progress-bar {
  height: 100%;
  border-radius: var(--borderRadiusSmall);
  background: var(--progress-color);
  transition: width var(--durationFaster) var(--curveLinear);
}

.progress-indeterminate {
  width: 35%;
  height: 100%;
  border-radius: var(--borderRadiusSmall);
  background: var(--progress-color);
  animation: h-indeterminate calc(var(--durationUltraSlow) * 3) var(--curveDecelerateMax) infinite;
}

@keyframes h-indeterminate {
  0% {
    transform: translateX(-110%);
  }
  100% {
    transform: translateX(360%);
  }
}

@media (forced-colors: active) {
  .progress {
    --progress-color: Highlight !important;
    forced-color-adjust: none;
    background: Canvas;
    outline: 1px solid CanvasText;
  }
}
</style>
