<script setup lang="ts">
import { useId } from 'vue';
import OptionLabel from '../shared/OptionLabel.vue';
import type { IconName } from '../shared/icons';
const model = defineModel<boolean>({ default: false });

defineProps<{ label?: string; disabled?: boolean; icon?: IconName; description?: string }>();
const descriptionId = useId();
</script>

<template>
  <!--
    原生 checkbox(role="switch") + 自绘 Fluent 轨道：
    键盘（Space）、鼠标点击与 UIA Toggle 都走浏览器原生通路；
    轨道仅作视觉呈现（pointer-events: none）。
  -->
  <label class="switch" :class="{ 'is-on': model, 'is-disabled': disabled }">
    <OptionLabel v-if="icon && label" :icon="icon" :title="label" :desc="description" :description-id="descriptionId" />
    <span v-else-if="label" class="switch-label">{{ label }}</span>
    <input
      type="checkbox"
      role="switch"
      class="sr-only"
      :checked="model"
      :disabled="disabled"
      :aria-label="label"
      :aria-describedby="icon && description ? descriptionId : undefined"
      @change="model = ($event.target as HTMLInputElement).checked"
    />
    <span class="switch-track" aria-hidden="true">
      <span class="switch-thumb" />
    </span>
  </label>
</template>

<style scoped>
.switch {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--spacingHorizontalL);
  width: 100%;
  cursor: pointer;
  user-select: none;
}

.switch.is-disabled {
  cursor: default;
}

.switch-label {
  font-size: var(--fontSizeBase300);
  line-height: var(--lineHeightBase300);
  color: var(--colorNeutralForeground1);
}

.switch-track {
  position: relative;
  flex-shrink: 0;
  width: 40px;
  height: 20px;
  border-radius: var(--borderRadiusCircular);
  border: 1px solid var(--colorNeutralStrokeAccessible);
  background: transparent;
  pointer-events: none;
  transition:
    background-color var(--durationNormal) var(--curveDecelerateMax),
    border-color var(--durationNormal) var(--curveDecelerateMax);
}

.switch-thumb {
  position: absolute;
  top: 50%;
  left: 3px;
  width: 12px;
  height: 12px;
  border-radius: var(--borderRadiusCircular);
  background: var(--colorNeutralForeground2);
  transform: translateY(-50%);
  transition:
    transform var(--durationNormal) var(--curveDecelerateMax),
    background-color var(--durationNormal) var(--curveLinear);
}

.switch.is-on .switch-track {
  background: var(--colorCompoundBrandBackground);
  border-color: var(--colorCompoundBrandBackground);
}

.switch.is-on .switch-thumb {
  background: var(--colorNeutralForegroundOnBrand);
  transform: translate(20px, -50%);
}

.switch.is-disabled .switch-label {
  color: var(--colorNeutralForegroundDisabled);
}

.switch.is-disabled .switch-track {
  border-color: var(--colorNeutralStrokeDisabled);
  background: transparent;
}

.switch.is-disabled.is-on .switch-track {
  background: var(--colorNeutralBackgroundDisabled);
}

.switch.is-disabled .switch-thumb {
  background: var(--colorNeutralForegroundDisabled);
}

.switch input:focus-visible + .switch-track {
  outline: var(--strokeWidthThick) solid var(--colorCompoundBrandStroke);
  outline-offset: 2px;
}

@media (forced-colors: active) {
  .switch .switch-track { forced-color-adjust: none; border-color: ButtonText; background: Canvas; }
  .switch .switch-thumb { background: ButtonText; }
  .switch.is-on .switch-track { border-color: Highlight; background: Highlight; }
  .switch.is-on .switch-thumb { background: HighlightText; }
  .switch.is-disabled .switch-track { border-color: GrayText; background: Canvas; }
  .switch.is-disabled .switch-thumb { background: GrayText; }
  .switch input:focus-visible + .switch-track { outline-color: Highlight; }
}
</style>
