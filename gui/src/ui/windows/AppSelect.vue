<script setup lang="ts">
import { computed, nextTick, ref, useId, watch, type CSSProperties } from "vue";
import AppIcon from "../shared/Icon.vue";

const props = defineProps<{
  modelValue: string;
  options: readonly { value: string; label: string }[];
  ariaLabel?: string;
  disabled?: boolean;
}>();
const emit = defineEmits<{ "update:modelValue": [value: string] }>();
const id = useId();
const trigger = ref<HTMLButtonElement>();
const list = ref<HTMLElement>();
const selected = computed(() => props.options.findIndex(o => o.value === props.modelValue));
const disabled = computed(() => props.disabled || !props.options.length);
const active = ref(0);
const open = ref(false);
const above = ref(false);
const placement = ref<CSSProperties>({});

// Keep DOM focus on the combobox. Scroll only its list, never the settings page.
function highlight(index: number) {
  active.value = Math.max(0, Math.min(index, props.options.length - 1));
  nextTick(() => {
    const panel = list.value;
    const option = panel?.children[active.value] as HTMLElement | undefined;
    if (!panel || !option) return;
    const top = option.offsetTop - 4;
    const bottom = option.offsetTop + option.offsetHeight + 4;
    if (top < panel.scrollTop) panel.scrollTop = top;
    else if (bottom > panel.scrollTop + panel.clientHeight) panel.scrollTop = bottom - panel.clientHeight;
  });
}

function show() {
  if (!trigger.value || disabled.value) return;
  const rect = trigger.value.getBoundingClientRect();
  const margin = 8, gap = 4;
  const title = document.querySelector('.app-window > header')?.getBoundingClientRect().bottom ?? 0;
  const up = rect.top - title - gap - margin;
  const down = window.innerHeight - rect.bottom - gap - margin;
  above.value = down < props.options.length * 32 + 10 && up > down;
  const width = Math.min(rect.width, window.innerWidth - 2 * margin);
  placement.value = {
    width: `${width}px`,
    left: `${Math.max(margin, Math.min(rect.left, window.innerWidth - width - margin))}px`,
    maxHeight: `${above.value ? up : down}px`,
    ...(above.value ? { bottom: `${window.innerHeight - rect.top + gap}px` } : { top: `${rect.bottom + gap}px` }),
  };
  open.value = true;
  highlight(selected.value);
}

function close() { open.value = false; }

function choose(index: number) {
  const option = props.options[index];
  if (!open.value || disabled.value || !option) return;
  close();
  if (index !== selected.value) emit("update:modelValue", option.value);
}

function onKey(event: KeyboardEvent) {
  if (disabled.value || event.isComposing || event.ctrlKey || event.metaKey) return;
  const key = event.key;
  if (key === "Tab") return close();
  if (key === "Escape" && !open.value) return;
  if (key === "Escape" || (key === "ArrowUp" && event.altKey)) close();
  else if (key === "Enter" || key === " ") {
    if (!event.repeat) open.value ? choose(active.value) : show();
  } else if (key === "ArrowDown" || key === "ArrowUp") {
    if (!open.value) show();
    else highlight(active.value + (key === "ArrowDown" ? 1 : -1));
  } else if (key === "Home" || key === "End") {
    if (!open.value) show();
    highlight(key === "Home" ? 0 : props.options.length - 1);
  } else if (key.length === 1 && !event.altKey) {
    const match = props.options.findIndex(o => o.label.toLowerCase().startsWith(key.toLowerCase()));
    if (match < 0) return;
    if (!open.value) show();
    highlight(match);
  } else return;
  event.preventDefault();
  event.stopPropagation();
}

watch([disabled, selected], close);
watch(open, (visible, _, cleanup) => {
  if (!visible) return;
  const outside = (event: Event) => {
    const target = event.target as Node;
    if (!trigger.value?.contains(target) && !list.value?.contains(target)) close();
  };
  // An automatic scroll into view may fire after click. Only close if the anchor moved.
  const anchor = trigger.value?.getBoundingClientRect();
  const onScroll = () => {
    const rect = trigger.value?.getBoundingClientRect();
    if (rect?.top !== anchor?.top || rect?.left !== anchor?.left) close();
  };
  const controller = new AbortController();
  const options = { signal: controller.signal, capture: true };
  document.addEventListener("pointerdown", outside, options);
  document.addEventListener("focusin", outside, options);
  document.addEventListener("scroll", onScroll, options);
  window.addEventListener("resize", close, options);
  window.addEventListener("blur", close, options);
  cleanup(() => controller.abort());
});
</script>

<template>
  <button
    ref="trigger" type="button" role="combobox" aria-haspopup="listbox"
    :title="options[selected]?.label ?? modelValue"
    :aria-label="ariaLabel" :aria-expanded="open" :aria-controls="open ? id : undefined"
    :aria-activedescendant="open ? `${id}-${active}` : undefined"
    :aria-disabled="disabled" :tabindex="disabled ? -1 : 0"
    class="select-input flex h-8 min-w-36 items-center justify-between gap-3 rounded-fluent-md border border-neutral-stroke-1 px-3 text-body-1 text-neutral-foreground-1 transition-colors duration-fluent-faster"
    @click="open ? close() : show()" @keydown="onKey"
  >
    <span class="truncate">{{ options[selected]?.label ?? modelValue }}</span>
    <AppIcon name="chevron-down" class="transition-transform duration-fluent-fast" :class="open && 'rotate-180'" />
    <Teleport to="body">
      <Transition name="roll">
        <ul
          v-if="open" :id="id" ref="list" role="listbox" :aria-label="ariaLabel"
          :style="placement" :data-above="above" @mousedown.prevent
          class="fixed z-50 overflow-y-auto overscroll-contain rounded-fluent-xl border border-neutral-stroke-1 bg-neutral-background-1 p-1 text-body-1 text-neutral-foreground-1 select-none"
        >
          <li
            v-for="(option, i) in options" :id="`${id}-${i}`" :key="option.value"
            role="option" :aria-selected="selected === i"
            class="relative flex min-h-8 cursor-pointer items-center rounded-fluent-md px-3 py-1.5 active:bg-subtle-background-pressed"
            :class="active === i && 'bg-subtle-background-hover'"
            @pointermove="active = i" @click="choose(i)"
          >
            <span v-if="i === selected" aria-hidden="true" class="absolute left-0 h-4 w-[3px] rounded-full bg-compound-brand-stroke" />
            <span class="min-w-0 [overflow-wrap:anywhere]">{{ option.label }}</span>
          </li>
        </ul>
      </Transition>
    </Teleport>
  </button>
</template>

<style scoped>
.app-window .select-input[aria-disabled="true"] {
  background: var(--colorNeutralBackgroundDisabled);
  border-color: var(--colorNeutralStrokeDisabled);
  color: var(--colorNeutralForegroundDisabled);
  cursor: default;
  pointer-events: none;
}
/* Argus rolls towards the control without an opacity fade. */
.roll-enter-active { transition: clip-path 167ms var(--curveDecelerateMax); }
.roll-leave-active { pointer-events: none; transition: clip-path 83ms linear; }
.roll-enter-active, .roll-leave-active { clip-path: inset(0 round var(--borderRadiusXLarge)); }
.roll-enter-from, .roll-leave-to { clip-path: inset(0 0 100% round var(--borderRadiusXLarge)); }
.roll-enter-from[data-above="true"], .roll-leave-to[data-above="true"] {
  clip-path: inset(100% 0 0 round var(--borderRadiusXLarge));
}
@media (forced-colors: active) {
  [role="option"][aria-selected="true"] { outline: 1px solid Highlight; }
}
</style>
