<script setup lang="ts">
import AppIcon from "../shared/Icon.vue";
import type { IconName } from "../shared/icons";

withDefaults(defineProps<{ title: string; message?: string; icon?: IconName }>(), {
  icon: "inbox",
});
</script>

<template>
  <div class="empty">
    <span class="empty-icon" aria-hidden="true">
      <AppIcon :name="icon" :size="40" />
    </span>
    <p class="empty-title">{{ title }}</p>
    <p v-if="message" class="empty-message">{{ message }}</p>
    <div v-if="$slots.default" class="empty-actions">
      <slot />
    </div>
  </div>
</template>

<style scoped>
.empty {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: var(--spacingVerticalXS);
  padding: var(--spacingVerticalXXXL) var(--spacingHorizontalL);
  text-align: center;
}

.empty-icon {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  margin-bottom: var(--spacingVerticalXS);
  color: var(--colorNeutralForeground3);
}

.empty-title {
  margin: 0;
  font-size: var(--fontSizeBase400);
  line-height: var(--lineHeightBase400);
  font-weight: var(--fontWeightSemibold);
  color: var(--colorNeutralForeground1);
}

.empty-message {
  margin: 0;
  max-width: 360px;
  font-size: var(--fontSizeBase300);
  line-height: var(--lineHeightBase300);
  color: var(--colorNeutralForeground2);
}

.empty-actions {
  margin-top: var(--spacingHorizontalS);
}
</style>
