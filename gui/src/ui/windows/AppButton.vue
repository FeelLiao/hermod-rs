<script setup lang="ts">
/** Fluent 2 按钮：primary / secondary / outline / text(subtle) / danger；medium 32px。 */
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
  gap: var(--spacingHorizontalS);
  min-height: 32px;
  max-width: 100%;
  padding: var(--spacingVerticalXS) var(--spacingHorizontalM);
  border-radius: var(--borderRadiusMedium);
  border: 1px solid transparent;
  font-family: var(--fontFamilyBase);
  font-size: var(--fontSizeBase300);
  line-height: var(--lineHeightBase300);
  font-weight: var(--fontWeightMedium);
  overflow-wrap: anywhere;
  cursor: pointer;
  user-select: none;
  transition:
    background-color var(--durationFast) var(--curveLinear),
    border-color var(--durationFast) var(--curveLinear),
    color var(--durationFast) var(--curveLinear);
}

.btn:focus-visible {
  outline: var(--strokeWidthThick) solid var(--colorCompoundBrandStroke);
  outline-offset: 2px;
}

.btn:disabled {
  cursor: default;
  pointer-events: none;
}

.btn--primary {
  background: var(--colorBrandBackground);
  color: var(--colorNeutralForegroundOnBrand);
}

.btn--primary:hover:not(:disabled) {
  background: var(--colorBrandBackgroundHover);
}

.btn--primary:active:not(:disabled) {
  background: var(--colorBrandBackgroundPressed);
}

.btn--secondary {
  background: var(--colorNeutralBackground1);
  border-color: var(--colorNeutralStroke1);
  color: var(--colorNeutralForeground1);
}

.btn--secondary:hover:not(:disabled) {
  background: var(--colorNeutralBackground1Hover);
  border-color: var(--colorNeutralStroke1Hover);
}

.btn--secondary:active:not(:disabled) {
  background: var(--colorNeutralBackground1Pressed);
}

.btn--outline {
  background: transparent;
  border-color: var(--colorNeutralStroke1);
  color: var(--colorNeutralForeground1);
}

.btn--outline:hover:not(:disabled) {
  background: var(--colorSubtleBackgroundHover);
}

.btn--outline:active:not(:disabled) {
  background: var(--colorSubtleBackgroundPressed);
}

.btn--text {
  padding-inline: var(--spacingHorizontalS);
  background: transparent;
  color: var(--colorNeutralForeground1);
}

.btn--text:hover:not(:disabled) {
  background: var(--colorSubtleBackgroundHover);
}

.btn--text:active:not(:disabled) {
  background: var(--colorSubtleBackgroundPressed);
}

.btn--danger {
  background: var(--h-danger);
  color: var(--h-on-danger);
}

.btn--danger:hover:not(:disabled) {
  background: var(--h-danger-hover);
}

.btn--danger:active:not(:disabled) {
  background: var(--h-danger-pressed);
}

/* 禁用：Fluent 中性禁用底/前景/描边，不用整体透明度 */
.btn--primary:disabled,
.btn--secondary:disabled,
.btn--danger:disabled {
  background: var(--colorNeutralBackgroundDisabled);
  border-color: var(--colorNeutralStrokeDisabled);
  color: var(--colorNeutralForegroundDisabled);
}

.btn--outline:disabled,
.btn--text:disabled {
  background: transparent;
  border-color: var(--colorNeutralStrokeDisabled);
  color: var(--colorNeutralForegroundDisabled);
}
</style>
