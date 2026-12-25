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
      <AppIcon name="chevron-down" :size="16" class="expander-chevron" />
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
  gap: var(--spacingHorizontalM);
  width: 100%;
  min-height: 32px;
  padding: 0;
  border: none;
  border-radius: var(--borderRadiusMedium);
  background: transparent;
  color: var(--colorNeutralForeground1);
  text-align: left;
  cursor: pointer;
}

.expander-titles {
  display: flex;
  flex-direction: column;
  gap: var(--spacingVerticalXXS);
  min-width: 0;
}

.expander-title {
  font-size: var(--fontSizeBase300);
  font-weight: var(--fontWeightSemibold);
  line-height: var(--lineHeightBase300);
}

.expander-subtitle {
  font-size: var(--fontSizeBase200);
  line-height: var(--lineHeightBase200);
  color: var(--colorNeutralForeground2);
}

.expander-chevron {
  color: var(--colorNeutralForeground2);
  transition: transform var(--durationNormal) var(--curveDecelerateMax);
}

.expander.open .expander-chevron {
  transform: rotate(180deg);
}

.expander-body {
  display: grid;
  grid-template-rows: 0fr;
  transition: grid-template-rows var(--durationNormal) var(--curveDecelerateMax);
}

.expander.open .expander-body {
  grid-template-rows: 1fr;
}

.expander-inner {
  min-height: 0;
  overflow: hidden;
  opacity: 0;
  transition: opacity var(--durationFast) var(--curveLinear);
}

.expander.open .expander-inner {
  opacity: 1;
}

.expander-content {
  padding-top: var(--spacingVerticalM);
}
</style>
