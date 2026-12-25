<script setup lang="ts">
import { computed, nextTick, ref, watch } from "vue";
import { useI18n } from "vue-i18n";

import AppIcon from "./Icon.vue";

const props = withDefaults(
  defineProps<{
    open: boolean;
    title: string;
    confirmText?: string;
    cancelText?: string;
    variant?: "default" | "danger";
    busy?: boolean;
  }>(),
  { variant: "default", busy: false },
);

const emit = defineEmits<{
  "update:open": [value: boolean];
  confirm: [];
  cancel: [];
}>();

const { t } = useI18n();
const panel = ref<HTMLElement | null>(null);
let lastFocused: HTMLElement | null = null;

const resolvedCancel = computed(() => props.cancelText ?? t("common.cancel"));
const resolvedConfirm = computed(() => props.confirmText ?? t("common.confirm"));

function close(): void {
  if (props.busy) return;
  emit("update:open", false);
  emit("cancel");
}

function confirm(): void {
  if (props.busy) return;
  emit("confirm");
}

function onKeydown(event: KeyboardEvent): void {
  if (event.key === "Escape") {
    event.preventDefault();
    close();
    return;
  }
  if (event.key !== "Tab" || !panel.value) return;
  const focusables = Array.from(
    panel.value.querySelectorAll<HTMLElement>(
      'button:not([disabled]), [href], input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])',
    ),
  );
  if (focusables.length === 0) {
    event.preventDefault();
    return;
  }
  const first = focusables[0];
  const last = focusables[focusables.length - 1];
  if (!first || !last) return;
  if (event.shiftKey && document.activeElement === first) {
    event.preventDefault();
    last.focus();
  } else if (!event.shiftKey && document.activeElement === last) {
    event.preventDefault();
    first.focus();
  }
}

watch(
  () => props.open,
  async (open) => {
    if (open) {
      lastFocused = document.activeElement instanceof HTMLElement ? document.activeElement : null;
      await nextTick();
      const target = panel.value?.querySelector<HTMLElement>("[data-dialog-cancel]");
      target?.focus();
    } else if (lastFocused) {
      lastFocused.focus();
      lastFocused = null;
    }
  },
);
</script>

<template>
  <Teleport to="body">
    <Transition name="dialog">
      <div
        v-if="open"
        class="dialog-scrim"
        role="presentation"
        @mousedown.self="close"
        @keydown="onKeydown"
      >
        <div
          ref="panel"
          class="dialog-panel"
          role="dialog"
          aria-modal="true"
          :aria-label="title"
          tabindex="-1"
        >
          <div class="dialog-head">
            <h2 class="dialog-title">{{ title }}</h2>
            <button
              class="dialog-x"
              type="button"
              :aria-label="t('common.close')"
              :disabled="busy"
              @click="close"
            >
              <AppIcon name="x" :size="16" />
            </button>
          </div>
          <div class="dialog-body">
            <slot />
          </div>
          <div class="dialog-foot">
            <button
              class="dialog-btn dialog-btn--secondary"
              type="button"
              data-dialog-cancel
              :disabled="busy"
              @click="close"
            >
              {{ resolvedCancel }}
            </button>
            <button
              class="dialog-btn"
              :class="variant === 'danger' ? 'dialog-btn--danger' : 'dialog-btn--primary'"
              type="button"
              data-dialog-confirm
              :disabled="busy"
              @click="confirm"
            >
              {{ resolvedConfirm }}
            </button>
          </div>
        </div>
      </div>
    </Transition>
  </Teleport>
</template>

<style scoped>
.dialog-scrim {
  position: fixed;
  inset: 0;
  top: var(--h-titlebar-height, 0px);
  z-index: 900;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: var(--spacingHorizontalXXL);
  background: var(--colorBackgroundOverlay);
}

.dialog-panel {
  width: min(420px, calc(100vw - 48px));
  max-height: calc(100vh - 48px);
  overflow-y: auto;
  padding: var(--spacingVerticalXXL) var(--spacingHorizontalXXL) var(--spacingVerticalXXL);
  border-radius: var(--borderRadius2XLarge);
  border: 1px solid var(--colorNeutralStroke1);
  background: var(--colorNeutralBackground1);
  color: var(--colorNeutralForeground1);
  box-shadow: var(--shadow64);
}

.dialog-head {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: var(--spacingHorizontalM);
}

.dialog-title {
  margin: 0;
  font-family: var(--fontFamilyBase);
  font-size: var(--fontSizeBase500);
  line-height: var(--lineHeightBase500);
  font-weight: var(--fontWeightSemibold);
}

.dialog-x {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 32px;
  height: 32px;
  flex-shrink: 0;
  margin: calc(var(--spacingHorizontalXS) * -1) calc(var(--spacingHorizontalXS) * -1) 0 0;
  border: none;
  border-radius: var(--borderRadiusMedium);
  background: transparent;
  color: var(--colorNeutralForeground2);
  cursor: pointer;
  transition: background-color var(--durationFast) var(--curveLinear);
}

.dialog-x:hover:not(:disabled) {
  background: var(--colorSubtleBackgroundHover);
  color: var(--colorNeutralForeground1);
}

.dialog-x:disabled {
  color: var(--colorNeutralForegroundDisabled);
  cursor: default;
}

.dialog-body {
  margin-top: var(--spacingVerticalM);
  font-size: var(--fontSizeBase300);
  line-height: var(--lineHeightBase300);
  color: var(--colorNeutralForeground2);
}

.dialog-foot {
  display: flex;
  justify-content: flex-end;
  gap: var(--spacingHorizontalS);
  margin-top: var(--spacingVerticalXL);
}

.dialog-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  height: 32px;
  padding: 0 var(--spacingHorizontalM);
  border-radius: var(--borderRadiusMedium);
  border: 1px solid transparent;
  font-family: var(--fontFamilyBase);
  font-size: var(--fontSizeBase300);
  line-height: var(--lineHeightBase300);
  font-weight: var(--fontWeightMedium);
  cursor: pointer;
  transition:
    background-color var(--durationFast) var(--curveLinear),
    border-color var(--durationFast) var(--curveLinear);
}

.dialog-btn:disabled {
  background: var(--colorNeutralBackgroundDisabled);
  border-color: var(--colorNeutralStrokeDisabled);
  color: var(--colorNeutralForegroundDisabled);
  cursor: default;
}

.dialog-btn--secondary {
  background: var(--colorNeutralBackground1);
  border-color: var(--colorNeutralStroke1);
  color: var(--colorNeutralForeground1);
}

.dialog-btn--secondary:hover:not(:disabled) {
  background: var(--colorNeutralBackground1Hover);
  border-color: var(--colorNeutralStroke1Hover);
}

.dialog-btn--primary {
  background: var(--colorBrandBackground);
  color: var(--colorNeutralForegroundOnBrand);
}

.dialog-btn--primary:hover:not(:disabled) {
  background: var(--colorBrandBackgroundHover);
}

.dialog-btn--primary:active:not(:disabled) {
  background: var(--colorBrandBackgroundPressed);
}

.dialog-btn--danger {
  background: var(--h-danger);
  color: var(--h-on-danger);
}

.dialog-btn--danger:hover:not(:disabled) {
  background: var(--h-danger-hover);
}

.dialog-btn--danger:active:not(:disabled) {
  background: var(--h-danger-pressed);
}

.dialog-enter-active {
  transition: opacity var(--durationFast) var(--curveLinear);
}

.dialog-enter-active .dialog-panel {
  transition:
    transform var(--durationGentle) var(--curveDecelerateMid),
    opacity var(--durationFaster) var(--curveLinear);
}

.dialog-enter-from {
  opacity: 0;
}

.dialog-enter-from .dialog-panel {
  transform: scale(0.96);
  opacity: 0;
}

.dialog-leave-active {
  transition: opacity var(--durationFast) var(--curveLinear);
}

.dialog-leave-active .dialog-panel {
  transition:
    transform var(--durationFast) var(--curveDecelerateMid),
    opacity var(--durationFaster) var(--curveLinear);
}

.dialog-leave-to {
  opacity: 0;
}

.dialog-leave-to .dialog-panel {
  transform: scale(0.96);
  opacity: 0;
}
</style>
