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
            <AppIcon name="x" :size="14" />
          </button>
        </div>
      </TransitionGroup>
    </div>
  </Teleport>
</template>

<style scoped>
.toast-host {
  position: fixed;
  top: calc(var(--h-titlebar-height, 0px) + var(--spacingVerticalL));
  right: var(--spacingHorizontalL);
  z-index: 1100;
  display: flex;
  flex-direction: column;
  gap: var(--spacingVerticalS);
  width: min(380px, calc(100vw - var(--spacingHorizontalXXXL)));
  pointer-events: none;
}

.toast {
  pointer-events: auto;
  display: flex;
  align-items: flex-start;
  gap: var(--spacingHorizontalS);
  padding: var(--spacingVerticalS) var(--spacingHorizontalS) var(--spacingVerticalS)
    var(--spacingHorizontalM);
  border-radius: var(--borderRadiusLarge);
  border: 1px solid var(--colorNeutralStroke1);
  background: var(--colorNeutralBackground1);
  color: var(--colorNeutralForeground1);
  box-shadow: var(--shadow16);
  font-size: var(--fontSizeBase300);
  line-height: var(--lineHeightBase300);
}

.toast-icon {
  display: inline-flex;
  flex-shrink: 0;
  margin-top: 2px;
  color: var(--h-info);
}

.toast--success .toast-icon {
  color: var(--h-success);
}

.toast--error {
  border-color: color-mix(in srgb, var(--h-danger) 45%, var(--colorNeutralStroke1));
}

.toast--error .toast-icon {
  color: var(--h-danger);
}

.toast--warning {
  border-color: color-mix(in srgb, var(--h-warning) 45%, var(--colorNeutralStroke1));
}

.toast--warning .toast-icon {
  color: var(--h-warning);
}

.toast-message {
  flex: 1;
  min-width: 0;
  overflow-wrap: anywhere;
}

.toast-close {
  position: relative;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 28px;
  height: 28px;
  flex-shrink: 0;
  border: none;
  border-radius: var(--borderRadiusMedium);
  background: transparent;
  color: var(--colorNeutralForeground2);
  cursor: pointer;
  transition: background-color var(--durationFast) var(--curveLinear);
}

.toast-close::after {
  content: "";
  position: absolute;
  inset: -6px;
}

.toast-close:hover {
  background: var(--colorSubtleBackgroundHover);
  color: var(--colorNeutralForeground1);
}

.toast-close:focus-visible {
  outline: var(--strokeWidthThick) solid var(--colorCompoundBrandStroke);
  outline-offset: 2px;
}

.toast-enter-active {
  transition:
    transform var(--durationNormal) var(--curveDecelerateMax),
    opacity var(--durationFast) var(--curveLinear);
}

.toast-leave-active {
  transition:
    transform var(--durationFast) var(--curveDecelerateMax),
    opacity var(--durationFast) var(--curveLinear);
}

.toast-enter-from {
  transform: translateY(calc(var(--spacingHorizontalS) * -1));
  opacity: 0;
}

.toast-leave-to {
  transform: translateX(var(--spacingHorizontalM));
  opacity: 0;
}

.toast-move {
  transition: transform var(--durationNormal) var(--curveDecelerateMax);
}
</style>
