<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from "vue";
import { useI18n } from "vue-i18n";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { AppButton, AppCard, AppIcon } from "@ui";
import { transferStore } from "@/stores/transfer";
import { formatBytes } from "@/ui/shared/format";
import PairOption from "./PairOption.vue";

const { t } = useI18n();
const pair = defineModel<boolean>({ required: true });
defineProps<{ disabled: boolean }>();
const emit = defineEmits<{ pick: []; remove: []; send: [] }>();

// WebView2 forwards native drag events to Tauri, not the DOM. Only change
// presentation here: the existing send-file-dropped bridge validates the path.
const dragging = ref(false);
let unlisten: (() => void) | undefined;
let disposed = false;
onMounted(async () => {
  if (!("__TAURI_INTERNALS__" in window)) return;
  const stop = await getCurrentWebview().onDragDropEvent(({ payload }) => {
    dragging.value = payload.type === "enter" || payload.type === "over";
  }).catch(() => undefined);
  if (disposed) stop?.();
  else unlisten = stop;
});
onBeforeUnmount(() => {
  disposed = true;
  unlisten?.();
});
</script>

<template>
  <AppCard :padded="false">
    <div class="p-4 pb-0">
      <div
        class="relative grid grid-cols-1 place-items-center rounded-fluent-xl border border-dashed px-4 py-6 transition-colors duration-fluent-normal min-h-[clamp(180px,34vh,320px)]"
        :class="dragging && !disabled
          ? 'border-compound-brand-stroke bg-brand-background-2 ring-1 ring-compound-brand-stroke ring-inset'
          : 'border-neutral-stroke-1 bg-neutral-background-2 hover:bg-neutral-background-1-hover'"
        @dragover.prevent="dragging = true"
        @dragleave.self="dragging = false"
        @drop.prevent="dragging = false"
      >
        <Transition name="send-content">
          <div v-if="transferStore.pendingFile && !dragging" key="selected" class="flex min-w-0 w-full flex-col items-center gap-2 text-center">
            <AppIcon name="file" :size="48" class="text-brand-foreground-1" />
            <strong class="f-subtitle-2 max-w-full truncate" :title="transferStore.pendingFile.name">{{ transferStore.pendingFile.name }}</strong>
            <span class="text-caption-1 text-neutral-foreground-2">{{ formatBytes(transferStore.pendingFile.size) }}</span>
            <span class="text-caption-1 text-neutral-foreground-3">{{ t('transfer.readyHint') }}</span>
            <div class="mt-2 flex flex-wrap justify-center gap-2">
              <AppButton :disabled="disabled" @click="emit('pick')">{{ t('transfer.pickAnother') }}</AppButton>
              <AppButton variant="primary" :disabled="disabled" @click="emit('send')">
                <AppIcon name="send" />{{ t('transfer.sendAction') }}
              </AppButton>
            </div>
            <button class="h-icon-btn absolute! right-3 top-3" type="button" :disabled="disabled" :aria-label="t('transfer.removeFile')" :title="t('transfer.removeFile')" @click="emit('remove')">
              <AppIcon name="x" />
            </button>
          </div>
          <button v-else key="pick" type="button" class="group flex flex-col items-center gap-3 rounded-fluent-md after:absolute after:inset-0 enabled:cursor-pointer" :aria-label="t('transfer.pickFile')" :disabled="disabled" @click="emit('pick')">
            <!-- Folded document lifts out of a folder on hover / drag. -->
            <svg viewBox="0 0 96 80" class="pointer-events-none h-20 w-24 text-brand-foreground-1" fill="none" aria-hidden="true">
              <path d="M12 63V23q0-5 5-5h21l8 8h33q5 0 5 5v32Z" fill="currentColor" fill-opacity=".23" />
              <g class="origin-center transition-transform duration-fluent-gentle ease-fluent-decelerate-max group-hover:-translate-y-1" :class="dragging && '-translate-y-2'">
                <path d="M30 56V14q0-4 4-4h22l11 11v35Z" fill="var(--colorNeutralBackground1)" stroke="currentColor" stroke-opacity=".6" stroke-width="1.5" />
                <path d="M56 10v8q0 3 3 3h8" stroke="currentColor" stroke-opacity=".6" stroke-width="1.5" />
                <path d="M39 26h12M39 32h18" stroke="currentColor" stroke-opacity=".5" stroke-linecap="round" stroke-width="2" />
              </g>
              <path d="M10 39h76l-5 27q-1 5-6 5H21q-5 0-6-5Z" fill="currentColor" />
              <path d="M48 63V47m-7 7 7-7 7 7" stroke="var(--colorNeutralBackground1)" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round" />
            </svg>
            <span class="f-subtitle-2" aria-live="polite">{{ t(dragging ? 'transfer.releaseHint' : 'transfer.chooseHint') }}</span>
            <span class="f-body-1 text-neutral-foreground-2">{{ t('transfer.readyHint') }}</span>
            <span class="inline-flex h-8 items-center gap-2 rounded-fluent-md bg-brand-background px-3 font-medium text-neutral-foreground-on-brand transition-colors group-hover:bg-brand-background-hover group-active:bg-brand-background-pressed group-disabled:bg-neutral-background-disabled group-disabled:text-neutral-foreground-disabled">
              <AppIcon name="folder" />{{ t('transfer.pickFile') }}
            </span>
          </button>
        </Transition>
      </div>
    </div>
    <div class="px-4 pb-4 pt-1">
      <PairOption v-model="pair" :disabled="disabled" />
    </div>
  </AppCard>
</template>

<style scoped>
.send-content-enter-active {
  transition: opacity var(--durationFast), transform var(--durationGentle) var(--curveDecelerateMax);
}
.send-content-enter-from { opacity: 0; transform: translateY(var(--spacingVerticalS)); }
.send-content-leave-active { position: absolute; pointer-events: none; transition: opacity var(--durationFaster); }
.send-content-leave-to { opacity: 0; }
</style>
