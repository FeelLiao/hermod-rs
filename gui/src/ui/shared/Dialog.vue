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
              <AppIcon name="x" :size="14" />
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
  z-index: 900;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 24px;
  background: var(--h-scrim);
}

.dialog-panel {
  width: min(420px, calc(100vw - 48px));
  max-height: calc(100vh - 48px);
  overflow-y: auto;
  padding: 20px 24px 24px;
  border-radius: var(--h-radius-md);
  border: 1px solid var(--h-stroke-strong);
  background: color-mix(in srgb, var(--h-surface) 97%, transparent);
  color: var(--h-foreground);
  box-shadow: 0 16px 40px rgba(0, 0, 0, 0.28);
}

.dialog-head {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 12px;
}

.dialog-title {
  margin: 0;
  font-size: 16px;
  line-height: 22px;
  font-weight: 600;
}

.dialog-x {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 28px;
  height: 28px;
  flex-shrink: 0;
  margin: -2px -4px 0 0;
  border: none;
  border-radius: var(--h-radius-sm);
  background: transparent;
  color: var(--h-ink2);
  cursor: pointer;
}

.dialog-x:hover:not(:disabled) {
  background: var(--h-hover);
  color: var(--h-foreground);
}

.dialog-x:disabled {
  opacity: 0.4;
  cursor: default;
}

.dialog-body {
  margin-top: 12px;
  font-size: 13px;
  line-height: 19px;
  color: var(--h-ink2);
}

.dialog-foot {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
  margin-top: 20px;
}

.dialog-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  height: 32px;
  padding: 0 14px;
  border-radius: var(--h-radius-sm);
  border: 1px solid transparent;
  font-size: 13px;
  font-weight: 500;
  line-height: 1;
  cursor: pointer;
  transition: background-color var(--h-motion-fast) linear;
}

.dialog-btn:disabled {
  opacity: 0.45;
  cursor: default;
}

.dialog-btn--secondary {
  background: var(--h-control);
  border-color: var(--h-stroke-strong);
  color: var(--h-foreground);
}

.dialog-btn--secondary:hover:not(:disabled) {
  background: var(--h-control-hover);
}

.dialog-btn--primary {
  background: var(--h-accent);
  color: var(--h-on-accent);
}

.dialog-btn--primary:hover:not(:disabled) {
  background: var(--h-accent-light);
}

.dialog-btn--danger {
  background: var(--h-danger);
  color: var(--h-on-danger);
}

.dialog-btn--danger:hover:not(:disabled) {
  background: color-mix(in srgb, var(--h-danger) 88%, #000000);
}

.dialog-enter-active {
  transition: opacity var(--h-motion-med) linear;
}

.dialog-enter-active .dialog-panel {
  transition:
    transform var(--h-motion-slow) var(--h-ease-dialog),
    opacity var(--h-motion-fast) linear;
}

.dialog-enter-from {
  opacity: 0;
}

.dialog-enter-from .dialog-panel {
  transform: scale(0.96);
  opacity: 0;
}

.dialog-leave-active {
  transition: opacity var(--h-motion-med) linear;
}

.dialog-leave-active .dialog-panel {
  transition:
    transform var(--h-motion-med) var(--h-ease-dialog),
    opacity var(--h-motion-fast) linear;
}

.dialog-leave-to {
  opacity: 0;
}

.dialog-leave-to .dialog-panel {
  transform: scale(0.96);
  opacity: 0;
}
</style>
