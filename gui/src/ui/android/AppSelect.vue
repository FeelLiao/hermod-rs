<script setup lang="ts">
import { computed, ref, useId, watch } from 'vue';
import { useI18n } from 'vue-i18n';
import Icon from '../shared/Icon.vue';

const props = defineProps<{
  modelValue: string;
  options: readonly { value: string; label: string }[];
  disabled?: boolean;
  ariaLabel?: string;
}>();
const emit = defineEmits<{ 'update:modelValue': [value: string] }>();
const { t } = useI18n();
const title = useId();
const panel = ref<HTMLDialogElement>();
const selected = computed(() => props.options.find(o => o.value === props.modelValue));
const expanded = ref(false);
const focused = ref(0);
let start: {y:number; time:number} | null = null;
let closing = false;
const reduced = () => matchMedia('(prefers-reduced-motion: reduce)').matches;
function show() {
  const dialog = panel.value;
  if (!dialog || dialog.open || props.disabled) return;
  dialog.showModal();
  expanded.value = true;
  focusOption(props.options.findIndex(option => option.value === props.modelValue));
}
function focusOption(index: number) {
  focused.value = Math.min(Math.max(index, 0), props.options.length - 1);
  const current = panel.value?.querySelectorAll<HTMLButtonElement>('[role=option]')[focused.value];
  current?.focus({preventScroll: true});
  current?.scrollIntoView({block:'nearest'});
}
function onKey(event: KeyboardEvent) {
  if (closing || event.altKey || event.ctrlKey || event.metaKey) return;
  switch (event.key) {
    case 'ArrowDown': focusOption(focused.value + 1); break;
    case 'ArrowUp': focusOption(focused.value - 1); break;
    case 'Home': focusOption(0); break;
    case 'End': focusOption(props.options.length - 1); break;
    default: return;
  }
  event.preventDefault();
}
async function dismiss() {
  const dialog = panel.value;
  if (!dialog?.open || closing) return;
  closing = true;
  if (!reduced()) {
    dialog.classList.add('leaving');
    const animation = dialog.animate([
      { transform:getComputedStyle(dialog).transform, opacity:1 },
      { transform:innerWidth >= 720 ? 'scale(.96)' : 'translateY(100%)', opacity:0 }
    ], {duration:190, easing:'cubic-bezier(.4,0,.8,.4)'});
    await animation.finished.catch(() => {});
  }
  dialog.close();
  dialog.style.removeProperty('transform');
  dialog.classList.remove('leaving');
  closing = false;
}
function choose(value: string) {
  if (closing) return;
  void dismiss();
  if (!props.disabled && value !== props.modelValue) emit('update:modelValue',value);
}
function grab(event: PointerEvent) {
  if (!event.isPrimary || closing) return;
  start = { y:event.clientY, time:event.timeStamp };
  (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
}
function drag(event: PointerEvent) {
  if (!start || !event.isPrimary || !panel.value || reduced()) return;
  const dy = event.clientY - start.y;
  panel.value.style.transform = `translateY(${dy > 0 ? dy : Math.max(-12,dy * .12)}px)`;
}
function release(event: PointerEvent) {
  const dialog = panel.value;
  if (!start || !event.isPrimary || !dialog) return;
  const dy = event.clientY - start.y;
  const speed = dy / Math.max(1,event.timeStamp - start.time);
  start = null;
  if (event.type !== 'pointercancel' && (dy > Math.min(96,dialog.offsetHeight * .25) || (dy > 18 && speed > .6))) {
    void dismiss();
  } else {
    if (!reduced()) dialog.animate([{transform:getComputedStyle(dialog).transform},{transform:'none'}], {duration:260,easing:'cubic-bezier(.2,.9,.24,1.07)'});
    dialog.style.removeProperty('transform');
  }
}
watch(() => props.disabled, disabled => { if (disabled) void dismiss(); });
</script>

<template>
  <button type="button" class="md-choice" :aria-label="`${ariaLabel ?? ''} ${selected?.label ?? modelValue}`"
    aria-haspopup="dialog" :aria-expanded="expanded" :disabled="disabled || !options.length" @click="show">
    <span class="truncate">{{ selected?.label ?? modelValue }}</span><Icon name="chevron-down" :size="20" />
    <Teleport to="body">
      <dialog ref="panel" class="md-sheet" :aria-labelledby="title" @close="expanded = false" @cancel.prevent="dismiss" @click.self="dismiss">
        <div class="md-sheet-body">
          <div class="md-grip" aria-hidden="true" @pointerdown="grab" @pointermove="drag" @pointerup="release" @pointercancel="release" />
          <div class="flex items-center justify-between gap-3 px-4 pb-3">
            <h2 :id="title" class="text-xl font-semibold">{{ ariaLabel }}</h2>
            <button type="button" class="grid size-12 place-items-center rounded-full" :aria-label="t('common.cancel')" @click="dismiss"><Icon name="x" :size="22" /></button>
          </div>
          <div class="min-h-0 overflow-y-auto overscroll-contain px-3" role="listbox" :aria-labelledby="title" @keydown="onKey">
            <button v-for="(option, index) in options" :key="option.value" type="button" role="option" class="md-option"
              :tabindex="index === focused ? 0 : -1" :aria-selected="modelValue === option.value" @focus="focused = index" @click="choose(option.value)">
              <span class="min-w-0 flex-1 [overflow-wrap:anywhere]">{{ option.label }}</span>
              <Icon v-if="modelValue === option.value" name="check" :size="24" />
            </button>
          </div>
        </div>
      </dialog>
    </Teleport>
  </button>
</template>

<style scoped>
.md-choice { display:flex; align-items:center; justify-content:space-between; min-width:0; gap:8px; min-height:48px; padding:0 16px; font-size:15px; font-weight:600; color:var(--md-on-secondary-container); background:var(--md-secondary-container); border-radius:24px; transition:border-radius .2s; }
.md-choice:active { border-radius:14px; }
.md-choice:disabled { opacity:.48; }
.md-sheet { position:fixed; inset:auto 0 0; margin:auto auto 0; width:min(100%,560px); max-width:100%; max-height:none; border:0; padding:0; background:transparent; color:var(--md-on-surface); }
.md-sheet[open] { animation:sheet-up .3s var(--md-arrive); }
.md-sheet::backdrop { background:rgb(0 0 0 / .36); animation:veil .2s ease-out; }
.md-sheet.leaving::backdrop { animation:unveil .19s ease-in forwards; }
@keyframes veil { from {opacity:0} }
@keyframes unveil { to {opacity:0} }
.md-sheet-body { display:flex; flex-direction:column; background:var(--md-surface-container-high); border-radius:32px 32px 0 0; max-height:min(82dvh,620px); padding-bottom:calc(20px + var(--md-inset-bottom)); }
.md-grip { display:grid; place-items:center; min-height:30px; touch-action:none; }
.md-grip::before { content:''; width:36px; height:4px; background:var(--md-on-surface-variant); opacity:.45; border-radius:4px; }
.md-option { display:flex; align-items:center; text-align:start; gap:16px; width:100%; min-height:56px; padding:10px 20px; font-size:16px; border-radius:20px; }
.md-option:active { background:var(--md-surface-container); }
.md-option[aria-selected=true] { background:var(--md-primary-container); color:var(--md-on-primary-container); font-weight:600; }
.md-option:focus-visible { outline-offset:-3px; }
@keyframes sheet-up { from { transform:translateY(100%); } to { transform:none; } }
@keyframes dialog-in { from { transform:scale(.94); opacity:0; } }
@media (min-width:720px) { .md-sheet { margin:auto; inset:0; width:420px; } .md-sheet[open] { animation-name:dialog-in; } .md-sheet-body { border-radius:28px; padding-top:12px; } .md-grip { display:none; } }
@media (prefers-reduced-motion:reduce) { .md-sheet[open],.md-sheet[open]::backdrop { animation:none; } }
</style>
