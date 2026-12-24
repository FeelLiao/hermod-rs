<script setup lang="ts">
/** Fluent 按钮：variant 真实映射到系统语义 token（primary/secondary/outline/text/danger）。 */
withDefaults(
  defineProps<{
    variant?: "primary" | "secondary" | "outline" | "text" | "danger";
    disabled?: boolean;
    type?: "button" | "submit" | "reset";
  }>(),
  { variant: "secondary", disabled: false, type: "button" },
);

const emit = defineEmits<{ click: [event: MouseEvent] }>();
</script>

<template>
  <button
    class="btn"
    :class="`btn--${variant}`"
    :type="type"
    :disabled="disabled"
    @click="emit('click', $event)"
  >
    <slot />
  </button>
</template>

<style scoped>
.btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  height: 32px;
  padding: 0 14px;
  border-radius: var(--h-radius-sm);
  border: 1px solid transparent;
  font-size: 13px;
  font-weight: 500;
  line-height: 1;
  white-space: nowrap;
  cursor: pointer;
  user-select: none;
  transition:
    background-color var(--h-motion-fast) linear,
    border-color var(--h-motion-fast) linear,
    color var(--h-motion-fast) linear;
}

.btn:focus-visible {
  outline: 2px solid var(--h-focus);
  outline-offset: 2px;
}

.btn:disabled {
  opacity: 0.45;
  cursor: default;
  pointer-events: none;
}

.btn--primary {
  background: var(--h-accent);
  color: var(--h-on-accent);
}

.btn--primary:hover:not(:disabled) {
  background: var(--h-accent-light);
}

.btn--primary:active:not(:disabled) {
  background: var(--h-accent-dark);
}

.btn--secondary {
  background: var(--h-control);
  border-color: var(--h-stroke-strong);
  color: var(--h-foreground);
}

.btn--secondary:hover:not(:disabled) {
  background: var(--h-control-hover);
}

.btn--secondary:active:not(:disabled) {
  background: var(--h-pressed);
}

.btn--outline {
  background: transparent;
  border-color: var(--h-stroke-strong);
  color: var(--h-foreground);
}

.btn--outline:hover:not(:disabled) {
  background: var(--h-hover);
}

.btn--outline:active:not(:disabled) {
  background: var(--h-pressed);
}

.btn--text {
  padding: 0 10px;
  background: transparent;
  color: var(--h-foreground);
}

.btn--text:hover:not(:disabled) {
  background: var(--h-hover);
}

.btn--text:active:not(:disabled) {
  background: var(--h-pressed);
}

.btn--danger {
  background: var(--h-danger);
  color: var(--h-on-danger);
}

.btn--danger:hover:not(:disabled) {
  background: color-mix(in srgb, var(--h-danger) 88%, #000000);
}

.btn--danger:active:not(:disabled) {
  background: color-mix(in srgb, var(--h-danger) 78%, #000000);
}
</style>
