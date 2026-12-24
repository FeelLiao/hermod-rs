<script setup lang="ts">
import { useI18n } from "vue-i18n";

import AppIcon from "./Icon.vue";
import type { IconName } from "./icons";
import { dismissToast, toastState } from "./toast";

const { t } = useI18n();

const toneIcon: Record<string, IconName> = {
  success: "success",
  error: "error",
  warning: "warning",
  info: "info",
};
</script>

<template>
  <Teleport to="body">
    <div class="toast-host" aria-live="polite" aria-atomic="false">
      <TransitionGroup name="toast">
        <div
          v-for="item in toastState.items"
          :key="item.id"
          class="toast"
          :class="`toast--${item.tone}`"
          :role="item.tone === 'error' ? 'alert' : 'status'"
        >
          <span class="toast-icon">
            <AppIcon :name="toneIcon[item.tone] ?? 'info'" :size="16" />
          </span>
          <span class="toast-message">{{ item.message }}</span>
          <button
            class="toast-close"
            type="button"
            :aria-label="t('common.close')"
            @click="dismissToast(item.id)"
          >
            <AppIcon name="x" :size="12" />
          </button>
        </div>
      </TransitionGroup>
    </div>
  </Teleport>
</template>

<style scoped>
.toast-host {
  position: fixed;
  top: 16px;
  right: 16px;
  z-index: 1100;
  display: flex;
  flex-direction: column;
  gap: 8px;
  width: min(380px, calc(100vw - 32px));
  pointer-events: none;
}

.toast {
  pointer-events: auto;
  display: flex;
  align-items: flex-start;
  gap: 10px;
  padding: 10px 10px 10px 12px;
  border-radius: var(--h-radius-md);
  border: 1px solid var(--h-stroke-strong);
  background: var(--h-flyout);
  color: var(--h-foreground);
  font-size: 13px;
  line-height: 18px;
}

.toast-icon {
  display: inline-flex;
  flex-shrink: 0;
  margin-top: 1px;
  color: var(--h-info);
}

.toast--success .toast-icon {
  color: var(--h-success);
}

.toast--error {
  border-color: color-mix(in srgb, var(--h-danger) 45%, var(--h-stroke-strong));
}

.toast--error .toast-icon {
  color: var(--h-danger);
}

.toast--warning {
  border-color: color-mix(in srgb, var(--h-warning) 45%, var(--h-stroke-strong));
}

.toast--warning .toast-icon {
  color: var(--h-warning);
}

.toast-message {
  flex: 1;
  min-width: 0;
  overflow-wrap: anywhere;
  padding-top: 0;
}

.toast-close {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 24px;
  height: 24px;
  flex-shrink: 0;
  border: none;
  border-radius: var(--h-radius-sm);
  background: transparent;
  color: var(--h-ink2);
  cursor: pointer;
}

.toast-close:hover {
  background: var(--h-hover);
  color: var(--h-foreground);
}

.toast-enter-active,
.toast-leave-active {
  transition:
    transform var(--h-motion-med) var(--h-ease-standard),
    opacity var(--h-motion-med) linear;
}

.toast-enter-from {
  transform: translateY(-8px);
  opacity: 0;
}

.toast-leave-to {
  transform: translateX(12px);
  opacity: 0;
}

.toast-move {
  transition: transform var(--h-motion-med) var(--h-ease-standard);
}
</style>
