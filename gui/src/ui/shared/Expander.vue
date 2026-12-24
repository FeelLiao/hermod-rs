<script setup lang="ts">
import { ref } from "vue";

import AppIcon from "./Icon.vue";

const props = withDefaults(defineProps<{ title: string; subtitle?: string; defaultOpen?: boolean }>(), {
  defaultOpen: false,
});

const open = ref(props.defaultOpen);
</script>

<template>
  <div class="expander" :class="{ open }">
    <button class="expander-head" type="button" :aria-expanded="open" @click="open = !open">
      <span class="expander-titles">
        <span class="expander-title">{{ title }}</span>
        <span v-if="subtitle" class="expander-subtitle">{{ subtitle }}</span>
      </span>
      <AppIcon name="chevron-down" :size="14" class="expander-chevron" />
    </button>
    <div class="expander-body">
      <div class="expander-inner">
        <div class="expander-content">
          <slot />
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.expander {
  width: 100%;
}

.expander-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  width: 100%;
  min-height: 32px;
  padding: 0;
  border: none;
  background: transparent;
  color: var(--h-foreground);
  text-align: left;
  cursor: pointer;
}

.expander-titles {
  display: flex;
  flex-direction: column;
  gap: 2px;
  min-width: 0;
}

.expander-title {
  font-size: 13px;
  font-weight: 600;
  line-height: 18px;
}

.expander-subtitle {
  font-size: 12px;
  line-height: 16px;
  color: var(--h-ink2);
}

.expander-chevron {
  color: var(--h-ink2);
  transition: transform var(--h-motion-med) var(--h-ease-standard);
}

.expander.open .expander-chevron {
  transform: rotate(180deg);
}

.expander-body {
  display: grid;
  grid-template-rows: 0fr;
  transition: grid-template-rows var(--h-motion-med) var(--h-ease-standard);
}

.expander.open .expander-body {
  grid-template-rows: 1fr;
}

.expander-inner {
  min-height: 0;
  overflow: hidden;
  opacity: 0;
  transition: opacity var(--h-motion-fast) linear;
}

.expander.open .expander-inner {
  opacity: 1;
}

.expander-content {
  padding-top: 10px;
}
</style>
