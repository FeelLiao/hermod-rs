<script setup lang="ts">
import AppIcon from "../shared/Icon.vue";
import type { IconName } from "../shared/icons";

withDefaults(defineProps<{ title: string; message?: string; icon?: IconName }>(), {
  icon: "inbox",
});
</script>

<template>
  <div class="empty">
    <span class="empty-icon">
      <AppIcon :name="icon" :size="26" />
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
  gap: 6px;
  padding: 48px 16px;
  text-align: center;
}

.empty-icon {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 56px;
  height: 56px;
  margin-bottom: 6px;
  border-radius: 50%;
  border: 1px solid var(--h-stroke);
  background: var(--h-layer);
  color: var(--h-ink3);
}

.empty-title {
  margin: 0;
  font-size: 14px;
  line-height: 20px;
  font-weight: 600;
  color: var(--h-foreground);
}

.empty-message {
  margin: 0;
  max-width: 340px;
  font-size: 12px;
  line-height: 17px;
  color: var(--h-ink2);
}

.empty-actions {
  margin-top: 10px;
}
</style>
