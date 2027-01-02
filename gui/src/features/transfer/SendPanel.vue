<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import { useI18n } from "vue-i18n";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { AppButton, AppCard, AppIcon, AppSelect } from "@ui";
import { formatBytes } from "@/ui/shared/format";
import { activeDevices, deviceIdUnavailable, deviceOptions } from "@/stores/devices";
import { appStore } from "@/stores/app";
import PairOption from "./PairOption.vue";
import DeviceIdHint from "@/features/devices/DeviceIdHint.vue";
import { addItems, archive, clearSelection, compressionLevels, editingDisabled, removeItem, selection, startSend } from "./selection";

const desktop = __HERMOD_PLATFORM__ === "windows";
const { t } = useI18n();
const empty = computed(() => selection.items.length === 0);
const missingPeer = computed(() => !!selection.recipient && !activeDevices.value.some(d => d.id === selection.recipient));
const destinations = computed(() => missingPeer.value
  ? [...deviceOptions.value, { value: selection.recipient, label: t("transfer.unavailablePeer") }]
  : deviceOptions.value);
const folders = computed(() => selection.items.filter(item => item.directory).length);
const summary = computed(() => {
  const files = selection.items.length - folders.value;
  const labels = [];
  if (files) labels.push(t("transfer.files", files));
  if (folders.value) labels.push(t("transfer.folders", folders.value));
  if (files > 1 && !folders.value && selection.items.every(item => item.size != null)) {
    labels.push(formatBytes(selection.items.reduce((sum, item) => sum + (item.size ?? 0), 0)));
  }
  return labels.join(" · ");
});
const levels = computed(() => compressionLevels.map(level => ({
  value: String(level),
  label: t(`transfer.levels.${level}`, { level }),
})));

// WebView2 delivers the paths separately through send-file-dropped.
const dragging = ref(false);
let unlisten: (() => void) | undefined;
let disposed = false;
onMounted(async () => {
  if (!desktop || !("__TAURI_INTERNALS__" in window)) return;
  const stop = await getCurrentWebview().onDragDropEvent(({ payload }) => {
    dragging.value = !appStore.requiresPicker && (payload.type === "enter" || payload.type === "over");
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
  <AppCard :class="!desktop && empty && 'md-tonal'" :aria-busy="selection.picking || selection.submitting">
    <div
      class="flex min-w-0 flex-col gap-3"
      :class="[
        desktop && empty && 'min-h-[clamp(180px,34vh,320px)] justify-center rounded-fluent-xl border border-dashed border-neutral-stroke-1 bg-neutral-background-2 px-4 py-6',
        dragging && !editingDisabled && 'rounded-fluent-xl bg-brand-background-2 ring-2 ring-compound-brand-stroke ring-inset',
      ]"
      @dragover.prevent="dragging = !appStore.requiresPicker"
      @dragleave.self="dragging = false"
      @drop.prevent="dragging = false"
    >
      <div v-if="empty" class="flex flex-col items-center gap-2 text-center">
        <svg v-if="desktop" viewBox="0 0 96 80" class="pointer-events-none h-20 w-24 text-brand-foreground-1" fill="none" aria-hidden="true">
          <path d="M12 63V23q0-5 5-5h21l8 8h33q5 0 5 5v32Z" fill="currentColor" fill-opacity=".23" />
          <g class="origin-center transition-transform duration-fluent-gentle ease-fluent-decelerate-max" :class="dragging && '-translate-y-2'">
            <path d="M30 56V14q0-4 4-4h22l11 11v35Z" fill="var(--colorNeutralBackground1)" stroke="currentColor" stroke-opacity=".6" stroke-width="1.5" />
            <path d="M56 10v8q0 3 3 3h8" stroke="currentColor" stroke-opacity=".6" stroke-width="1.5" />
            <path d="M39 26h12M39 32h18" stroke="currentColor" stroke-opacity=".5" stroke-linecap="round" stroke-width="2" />
          </g>
          <path d="M10 39h76l-5 27q-1 5-6 5H21q-5 0-6-5Z" fill="currentColor" />
          <path d="M48 63V47m-7 7 7-7 7 7" stroke="var(--colorNeutralBackground1)" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round" />
        </svg>
        <svg v-else viewBox="0 0 168 112" class="mt-2 h-28 w-42 max-w-full" fill="none" aria-hidden="true">
          <circle cx="82" cy="56" r="54" fill="var(--md-surface)" opacity=".6" />
          <g transform="rotate(-10 78 54)">
            <rect x="39" y="20" width="68" height="78" rx="14" fill="var(--md-surface)" />
            <path d="M53 38h23m-23 10h37m-37 10h19" stroke="var(--md-primary)" stroke-width="5" stroke-linecap="round" opacity=".55" />
          </g>
          <g transform="rotate(9 111 65)">
            <rect x="76" y="36" width="62" height="62" rx="21" fill="var(--md-primary)" />
            <path d="M88 69l38-19-14 35-7-13-17-3zm17 3 21-22" stroke="var(--md-on-primary)" stroke-width="3" stroke-linejoin="round" />
          </g>
          <path d="M133 7l3 8 8 3-8 3-3 8-3-8-8-3 8-3zM24 70l2 6 6 2-6 2-2 6-2-6-6-2 6-2z" fill="var(--md-primary)" />
        </svg>
        <h2 :class="desktop ? 'f-subtitle-2' : 'text-xl font-semibold'" aria-live="polite">
          {{ desktop && !appStore.requiresPicker ? t(dragging ? 'transfer.releaseHint' : 'transfer.chooseHint') : t('mobile.choose') }}
        </h2>
        <p :class="desktop ? 'f-body-1 text-neutral-foreground-2' : 'max-w-xs text-sm'">
          {{ t(!desktop ? 'mobile.sendHint' : appStore.requiresPicker ? 'mobile.explorerShare' : 'transfer.readyHint') }}
        </p>
      </div>

      <template v-else>
        <header class="flex flex-wrap items-center justify-between gap-2">
          <h2 class="f-subtitle-2" aria-live="polite">{{ dragging ? t('transfer.releaseHint') : summary }}</h2>
          <AppButton v-if="selection.items.length > 1" variant="text" :disabled="editingDisabled" @click="clearSelection">
            {{ t('transfer.clear') }}
          </AppButton>
        </header>
        <TransitionGroup tag="ul" name="chosen" class="send-list overflow-y-auto rounded-fluent-xl bg-neutral-background-2 px-3">
          <li v-for="(item, index) in selection.items" :key="item.path"
            class="flex min-w-0 items-center gap-3 border-b border-neutral-stroke-2 py-1 last:border-b-0">
            <AppIcon :name="item.directory ? 'folder' : 'file'" :size="22" class="text-brand-foreground-1" />
            <div class="flex min-w-0 flex-1 flex-col">
              <span class="font-medium [overflow-wrap:anywhere]">{{ item.name }}</span>
              <span class="text-caption-1 text-neutral-foreground-2">
                {{ item.directory ? t('transfer.folder') : item.size == null ? t('transfer.sizeUnknown') : formatBytes(item.size) }}
              </span>
            </div>
            <button class="h-icon-btn" type="button" :aria-label="t('transfer.removeFile', { name: item.name })"
              :title="t('transfer.removeFile', { name: item.name })" :disabled="editingDisabled" @click="removeItem(index)">
              <AppIcon name="x" />
            </button>
          </li>
        </TransitionGroup>
      </template>

      <div class="flex flex-wrap items-center gap-2" :class="empty && 'justify-center'">
        <AppButton :variant="empty ? 'primary' : 'secondary'" :disabled="editingDisabled" @click="addItems('files')">
          <AppIcon name="file" />{{ t(empty ? 'transfer.pickFile' : 'transfer.addFiles') }}
        </AppButton>
        <AppButton :variant="empty && !desktop ? 'outline' : 'secondary'" :disabled="editingDisabled" @click="addItems('folder')">
          <AppIcon name="folder" />{{ t(empty ? 'transfer.pickFolder' : 'transfer.addFolder') }}
        </AppButton>
        <span v-if="selection.picking" role="status" class="text-body-1">{{ t('mobile.preparing') }}</span>
      </div>
    </div>

    <p v-if="desktop && folders" class="text-caption-1 text-neutral-foreground-2">{{ t('transfer.linkPolicy') }}</p>
    <div v-if="archive" class="flex flex-wrap items-center gap-3 border-t border-neutral-stroke-2 pt-3">
      <div class="min-w-0 flex-[1_1_220px]">
        <h3 class="text-body-1 font-medium">{{ t('transfer.compression') }}</h3>
        <p class="mt-1 text-caption-1 text-neutral-foreground-2">
          {{ t(folders ? 'transfer.folderHint' : 'transfer.archiveHint') }}
        </p>
      </div>
      <AppSelect :model-value="String(selection.zstdLevel)" :options="levels" :aria-label="t('transfer.compression')"
        :disabled="editingDisabled" :class="!desktop && 'w-full'" @update:model-value="value => selection.zstdLevel = Number(value)" />
    </div>
    <div v-if="!empty" class="send-action flex flex-wrap items-end justify-between gap-3">
      <label v-if="destinations.length > 1" class="flex min-w-0 flex-col gap-1" :class="desktop ? 'flex-[1_1_220px]' : 'w-full'">
        <span class="text-caption-1 text-neutral-foreground-2">{{ t('transfer.destination') }}</span>
        <AppSelect v-model="selection.recipient" :options="destinations" :aria-label="t('transfer.destination')" :disabled="editingDisabled" />
      </label>
      <span v-else class="min-w-0 flex-[1_1_200px] self-center text-caption-1 text-neutral-foreground-2">
        {{ t(archive ? 'transfer.oneCode' : 'transfer.original') }}
      </span>
      <AppButton variant="primary" :class="!desktop && 'w-full'" :disabled="editingDisabled || missingPeer" @click="startSend(selection.pair)">
        <AppIcon :name="selection.retry ? 'refresh' : 'send'" />
        {{ t(selection.submitting ? 'transfer.status.preparing' : selection.recipient ? 'transfer.sendDirect' : selection.retry ? 'transfer.retry' : 'transfer.sendAction') }}
      </AppButton>
    </div>
    <p v-if="selection.recipient" role="status" class="text-caption-1 text-neutral-foreground-2">
      {{ t(missingPeer ? 'transfer.missingPeer' : 'transfer.recipientHint') }}
    </p>
    <div v-else class="border-t border-neutral-stroke-2 pt-3">
      <DeviceIdHint v-if="deviceIdUnavailable" />
      <PairOption v-else v-model="selection.pair" :disabled="editingDisabled" />
    </div>
  </AppCard>
</template>

<style scoped>
/* Keep room for the options and the send action, and show at least two ordinary rows. */
.send-list { max-height: clamp(98px, 100dvh - 400px, 220px); }
.md-card .send-list { max-height: clamp(118px, 100dvh - 550px, 260px); }
@media (max-height: 720px) {
  .md-card .send-action > span { display: none; }
}
</style>
