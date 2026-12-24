<script setup lang="ts">
const model = defineModel<boolean>({ default: false });

defineProps<{ label?: string; disabled?: boolean }>();
</script>

<template>
  <!--
    原生 checkbox(role="switch") + 自绘 Fluent 轨道：
    键盘（Space）、鼠标点击与 UIA Toggle 都走浏览器原生通路；
    轨道仅作视觉呈现（pointer-events: none）。
  -->
  <label class="switch" :class="{ 'is-on': model, 'is-disabled': disabled }">
    <span v-if="label" class="switch-label">{{ label }}</span>
    <input
      type="checkbox"
      role="switch"
      class="sr-only"
      :checked="model"
      :disabled="disabled"
      :aria-label="label"
      @change="model = ($event.target as HTMLInputElement).checked"
    />
    <span class="switch-track" aria-hidden="true">
      <span class="switch-thumb" />
    </span>
  </label>
</template>

<style scoped>
.switch {
  display: inline-flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  width: 100%;
  cursor: pointer;
  user-select: none;
}

.switch.is-disabled {
  opacity: 0.45;
  cursor: default;
}

.switch-label {
  font-size: 13px;
  line-height: 18px;
  color: var(--h-foreground);
}

.switch-track {
  position: relative;
  flex-shrink: 0;
  width: 40px;
  height: 20px;
  border-radius: 10px;
  border: 1px solid color-mix(in srgb, var(--h-foreground) 55%, transparent);
  background: transparent;
  pointer-events: none;
  transition:
    background-color var(--h-motion-med) var(--h-ease-standard),
    border-color var(--h-motion-med) var(--h-ease-standard);
}

.switch-thumb {
  position: absolute;
  top: 50%;
  left: 3px;
  width: 12px;
  height: 12px;
  border-radius: 50%;
  background: var(--h-ink2);
  transform: translateY(-50%);
  transition:
    transform var(--h-motion-med) var(--h-ease-standard),
    background-color var(--h-motion-med) linear;
}

.switch.is-on .switch-track {
  background: var(--h-accent);
  border-color: var(--h-accent);
}

.switch.is-on .switch-thumb {
  background: var(--h-on-accent);
  transform: translate(20px, -50%);
}

.switch input:focus-visible + .switch-track {
  outline: 2px solid var(--h-focus);
  outline-offset: 2px;
}
</style>
