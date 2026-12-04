<script setup lang="ts">
import { computed, reactive, ref, watch } from 'vue';
import { NModal, NSelect, useMessage } from 'naive-ui';
import { useHermodStore } from '../stores/hermod';
import { HERMOD_ACCENT } from '../theme/fluent';
import type { ApiSettings } from '../types/hermod';

const store = useHermodStore();
const l = store.messages;
const message = useMessage();
const themeMode = store.resolvedTheme;
const isDark = computed(() => themeMode.value === 'dark');
const accent = computed(() => (isDark.value ? HERMOD_ACCENT.dark : HERMOD_ACCENT.light));
const accentFg = computed(() => (isDark.value ? '#081F17' : '#FFFFFF'));

interface SettingsFormState {
  server: string;
  mtu: string;
  congestion: string;
  words: string;
  streams: string;
  chunkBytes: string;
  windowBytes: string;
  udpBufferBytes: string;
  sliceBytes: string;
  prefetch: string;
  keepaliveSecs: string;
  idleTimeoutSecs: string;
  transport: string;
  receiveTransport: string;
  ipFamily: string;
  profile: string;
  theme: 'system' | 'light' | 'dark';
  language: 'system' | 'zh-CN' | 'en-US';
  verbose: string;
  quiet: boolean;
}

const form = reactive<SettingsFormState>({
  server: '',
  mtu: 'auto',
  congestion: 'bbr',
  words: '3',
  streams: '',
  chunkBytes: '1048576',
  windowBytes: '67108864',
  udpBufferBytes: '16777216',
  sliceBytes: '4194304',
  prefetch: '16',
  keepaliveSecs: '10',
  idleTimeoutSecs: '30',
  transport: 'quic',
  receiveTransport: 'auto',
  ipFamily: 'auto',
  profile: 'auto',
  theme: 'system',
  language: 'system',
  verbose: 'none',
  quiet: false,
});

const hydrated = ref(false);
const validationErrors = reactive<Record<string, string>>({});
const fingerprintModal = ref<string | null>(null);
const probeTargetServer = ref('');
const licensesModalOpen = ref(false);
const advancedExpanded = ref(false);
const diagnosticsExpanded = ref(false);

// Android 走 SAF 导出、MSIX 打包态走 WinRT FolderPicker，均无目录预填语义。
const showDestinationCard = computed(
  () => !store.state.isAndroid && store.state.bootstrap?.is_packaged !== true,
);

function hydrateFromSettings(s: ApiSettings) {
  form.server = s.server;
  form.mtu = s.connection.mtu;
  form.congestion = s.connection.congestion;
  form.words = String(s.words);
  form.streams = s.tuning.streams === null ? '' : String(s.tuning.streams);
  form.chunkBytes = String(s.tuning.chunk_bytes);
  form.windowBytes = String(s.tuning.window_bytes);
  form.udpBufferBytes = String(s.tuning.udp_buffer_bytes);
  form.sliceBytes = String(s.tuning.slice_bytes);
  form.prefetch = String(s.tuning.prefetch);
  form.keepaliveSecs = String(s.tuning.keepalive_secs);
  form.idleTimeoutSecs = String(s.tuning.idle_timeout_secs);
  form.transport = s.connection.transport;
  form.receiveTransport = s.receive_transport;
  form.ipFamily = s.ip_family;
  form.profile = s.connection.profile;
  form.theme = s.theme;
  form.language = s.language;
  form.verbose = s.verbose;
  form.quiet = s.quiet;
  hydrated.value = true;
}

watch(
  () => store.state.settings,
  (val) => {
    if (val && !hydrated.value) {
      hydrateFromSettings(val);
    }
  },
  { immediate: true },
);

const themeOptions = computed(() => [
  { label: l.value.system, value: 'system' },
  { label: l.value.light, value: 'light' },
  { label: l.value.dark, value: 'dark' },
]);

const languageOptions = [
  { label: '跟随系统 / System', value: 'system' },
  { label: '简体中文', value: 'zh-CN' },
  { label: 'English', value: 'en-US' },
];

const sendTransportOptions = [{ label: 'QUIC', value: 'quic' }];

const receiveTransportOptions = computed(() => [
  { label: l.value.auto, value: 'auto' },
  { label: 'QUIC', value: 'quic' },
]);

const ipFamilyOptions = computed(() => [
  { label: l.value.auto, value: 'auto' },
  { label: l.value.ipv4, value: 'ipv4' },
  { label: l.value.ipv6, value: 'ipv6' },
]);

const profileOptions = computed(() => [
  { label: l.value.auto, value: 'auto' },
  { label: l.value.lan, value: 'lan' },
  { label: l.value.wan, value: 'wan' },
]);

const verboseOptions = [
  { label: 'none', value: 'none' },
  { label: 'error', value: 'error' },
  { label: 'warning', value: 'warning' },
  { label: 'info', value: 'info' },
  { label: 'debug', value: 'debug' },
];

function validateInteger(raw: string, options: { optional?: boolean; max: bigint }): boolean {
  const trimmed = raw.trim();
  if (options.optional && trimmed === '') return true;
  if (!/^\d+$/.test(trimmed)) return false;
  try {
    const val = BigInt(trimmed);
    return val >= 0n && val <= options.max;
  } catch {
    return false;
  }
}

function validateForm(): boolean {
  Object.keys(validationErrors).forEach((k) => delete validationErrors[k]);
  const u32Max = 0xffffffffn;
  const u64Max = (1n << 64n) - 1n;
  const u8Max = 255n;

  const checks: Array<[keyof SettingsFormState, { optional?: boolean; max: bigint }]> = [
    ['words', { max: u8Max }],
    ['streams', { optional: true, max: u32Max }],
    ['chunkBytes', { max: u32Max }],
    ['windowBytes', { max: u64Max }],
    ['udpBufferBytes', { max: u32Max }],
    ['sliceBytes', { max: u64Max }],
    ['prefetch', { max: u32Max }],
    ['keepaliveSecs', { max: u32Max }],
    ['idleTimeoutSecs', { max: u32Max }],
  ];

  let ok = true;
  for (const [key, cfg] of checks) {
    if (!validateInteger(String(form[key]), cfg)) {
      validationErrors[key] = l.value.invalidNumber;
      ok = false;
    }
  }
  if (!ok) {
    advancedExpanded.value = true;
  }
  return ok;
}

async function handleSave() {
  const initial = store.state.settings;
  if (!initial) return;
  if (!validateForm()) return;

  const payload: ApiSettings = {
    version: initial.version,
    connection: {
      transport: form.transport,
      mtu: form.mtu.trim(),
      congestion: form.congestion.trim(),
      profile: form.profile,
    },
    receive_transport: form.receiveTransport,
    ip_family: form.ipFamily,
    server: form.server.trim(),
    words: Number(form.words.trim()),
    verbose: form.verbose,
    quiet: form.quiet,
    theme: form.theme,
    language: form.language,
    destination: initial.destination,
    tuning: {
      streams: form.streams.trim() === '' ? null : Number(form.streams.trim()),
      chunk_bytes: Number(form.chunkBytes.trim()),
      window_bytes: Number(form.windowBytes.trim()),
      udp_buffer_bytes: Number(form.udpBufferBytes.trim()),
      slice_bytes: Number(form.sliceBytes.trim()),
      prefetch: Number(form.prefetch.trim()),
      keepalive_secs: Number(form.keepaliveSecs.trim()),
      idle_timeout_secs: Number(form.idleTimeoutSecs.trim()),
    },
  };

  const ok = await store.saveSettings(payload);
  if (ok) {
    message.success(l.value.saved);
  }
}

async function handleVerify() {
  const target = form.server.trim();
  const fp = await store.probeServer(target);
  if (fp !== null) {
    probeTargetServer.value = target;
    fingerprintModal.value = fp;
  }
}

async function handleTrust() {
  const fp = fingerprintModal.value;
  if (!fp) return;
  fingerprintModal.value = null;
  const ok = await store.trustServer(probeTargetServer.value, fp);
  if (ok && store.state.settings) {
    form.server = probeTargetServer.value;
    store.state.settings = { ...store.state.settings, server: probeTargetServer.value };
  }
}

watch(diagnosticsExpanded, (open) => {
  if (open) {
    void store.refreshLogs();
  }
});
</script>

<template>
  <div v-if="!hydrated" class="fluent-card p-6 text-sm" style="color: var(--hermod-text-secondary);">
    {{ l.errorTitle }}
  </div>

  <form v-else class="flex flex-col gap-5" @submit.prevent="handleSave">
    <p class="text-[13.5px] leading-relaxed m-0" style="color: var(--hermod-text-secondary);">
      {{ l.settingsHint }}
    </p>

    <!-- Signaling Server Card -->
    <section class="fluent-card p-5 flex flex-col gap-3.5">
      <div class="flex items-center gap-2.5">
        <i class="ms-Icon ms-Icon--Globe text-base" style="color: var(--hermod-accent);" />
        <h3 class="text-[15px] font-semibold m-0" style="color: var(--hermod-text);">
          {{ l.server }}
        </h3>
      </div>

      <fv-text-box
        v-model="form.server"
        :theme="themeMode"
        :disabled="store.state.operating"
        :placeholder="l.server"
        :focus-border-color="accent"
        :border-radius="6"
        class="w-full"
      />

      <div>
        <fv-button
          :theme="themeMode"
          icon="Shield"
          :disabled="store.state.operating"
          :border-radius="6"
          @click="handleVerify"
        >
          {{ l.verifyFingerprint }}
        </fv-button>
      </div>
    </section>

    <!-- Appearance & Language Card -->
    <section class="fluent-card p-5 flex flex-col gap-4">
      <div class="flex items-center gap-2.5">
        <i class="ms-Icon ms-Icon--Color text-base" style="color: var(--hermod-accent);" />
        <h3 class="text-[15px] font-semibold m-0" style="color: var(--hermod-text);">
          {{ l.theme }} & {{ l.language }}
        </h3>
      </div>

      <div class="grid grid-cols-1 sm:grid-cols-2 gap-4">
        <label class="flex flex-col gap-1.5">
          <span class="text-xs font-medium" style="color: var(--hermod-text-secondary);">
            {{ l.theme }}
          </span>
          <n-select
            v-model:value="form.theme"
            :options="themeOptions"
            :disabled="store.state.operating"
          />
        </label>

        <label class="flex flex-col gap-1.5">
          <span class="text-xs font-medium" style="color: var(--hermod-text-secondary);">
            {{ l.language }}
          </span>
          <n-select
            v-model:value="form.language"
            :options="languageOptions"
            :disabled="store.state.operating"
          />
        </label>
      </div>
    </section>

    <!-- Default Export Directory Card -->
    <section
      v-if="showDestinationCard"
      class="fluent-card p-5 flex flex-col gap-3.5"
    >
      <div class="flex items-center gap-2.5">
        <i class="ms-Icon ms-Icon--Save text-base" style="color: var(--hermod-accent);" />
        <h3 class="text-[15px] font-semibold m-0" style="color: var(--hermod-text);">
          {{ l.exportDirectory }}
        </h3>
      </div>

      <p class="text-[13.5px] leading-relaxed m-0" style="color: var(--hermod-text-secondary);">
        {{ l.exportDirectoryHint }}
      </p>

      <div
        class="fluent-card-subtle fluent-mono text-xs px-3 py-2.5 break-all"
        style="color: var(--hermod-text-secondary);"
      >
        {{ store.state.settings?.destination || l.notSet }}
      </div>

      <div class="flex flex-wrap gap-2.5">
        <fv-button
          :theme="themeMode"
          :background="accent"
          :foreground="accentFg"
          icon="Folder"
          :disabled="store.state.operating"
          :border-radius="6"
          @click="store.chooseDestination()"
        >
          {{ l.chooseDirectory }}
        </fv-button>
        <fv-button
          v-if="store.state.settings?.destination"
          :theme="themeMode"
          icon="Cancel"
          :disabled="store.state.operating"
          :border-radius="6"
          @click="store.clearDestination()"
        >
          {{ l.clear }}
        </fv-button>
      </div>
    </section>

    <!-- Advanced Network Tuning Expander -->
    <fv-expander
      v-model="advancedExpanded"
      :title="l.advanced"
      content=""
      icon="Settings"
      :theme="themeMode"
      :default-height="52"
      :max-height="1200"
      :class="{ 'fluent-expander-auto': advancedExpanded }"
      :title-background="isDark ? 'rgba(44,50,47,0.72)' : 'rgba(255,255,255,0.82)'"
      :expand-background="isDark ? 'rgba(37,42,40,0.68)' : 'rgba(255,255,255,0.72)'"
    >
      <div class="p-4 sm:p-5 flex flex-col gap-4">
        <div class="grid grid-cols-1 sm:grid-cols-2 gap-4">
          <label class="flex flex-col gap-1.5">
            <span class="text-xs font-medium" style="color: var(--hermod-text-secondary);">
              {{ l.sendTransport }}
            </span>
            <n-select
              v-model:value="form.transport"
              :options="sendTransportOptions"
              :disabled="store.state.operating"
            />
          </label>

          <label class="flex flex-col gap-1.5">
            <span class="text-xs font-medium" style="color: var(--hermod-text-secondary);">
              {{ l.receiveTransport }}
            </span>
            <n-select
              v-model:value="form.receiveTransport"
              :options="receiveTransportOptions"
              :disabled="store.state.operating"
            />
          </label>

          <label class="flex flex-col gap-1.5">
            <span class="text-xs font-medium" style="color: var(--hermod-text-secondary);">
              {{ l.ipFamily }}
            </span>
            <n-select
              v-model:value="form.ipFamily"
              :options="ipFamilyOptions"
              :disabled="store.state.operating"
            />
          </label>

          <label class="flex flex-col gap-1.5">
            <span class="text-xs font-medium" style="color: var(--hermod-text-secondary);">
              {{ l.profile }}
            </span>
            <n-select
              v-model:value="form.profile"
              :options="profileOptions"
              :disabled="store.state.operating"
            />
          </label>

          <label class="flex flex-col gap-1.5">
            <span class="text-xs font-medium" style="color: var(--hermod-text-secondary);">
              {{ l.mtu }}
            </span>
            <fv-text-box
              v-model="form.mtu"
              :theme="themeMode"
              :disabled="store.state.operating"
              :focus-border-color="accent"
              :border-radius="6"
              class="w-full"
            />
          </label>

          <label class="flex flex-col gap-1.5">
            <span class="text-xs font-medium" style="color: var(--hermod-text-secondary);">
              {{ l.congestion }}
            </span>
            <fv-text-box
              v-model="form.congestion"
              :theme="themeMode"
              :disabled="store.state.operating"
              :focus-border-color="accent"
              :border-radius="6"
              class="w-full"
            />
          </label>

          <label class="flex flex-col gap-1.5">
            <span class="text-xs font-medium" style="color: var(--hermod-text-secondary);">
              {{ l.words }}
            </span>
            <fv-text-box
              v-model="form.words"
              inputmode="numeric"
              :theme="themeMode"
              :disabled="store.state.operating"
              :focus-border-color="accent"
              :border-radius="6"
              class="w-full"
            />
            <span v-if="validationErrors.words" class="text-xs" style="color: var(--hermod-danger);">
              {{ validationErrors.words }}
            </span>
          </label>

          <label class="flex flex-col gap-1.5">
            <span class="text-xs font-medium" style="color: var(--hermod-text-secondary);">
              {{ l.streams }}
            </span>
            <fv-text-box
              v-model="form.streams"
              inputmode="numeric"
              :theme="themeMode"
              :disabled="store.state.operating"
              :focus-border-color="accent"
              :border-radius="6"
              class="w-full"
            />
            <span v-if="validationErrors.streams" class="text-xs" style="color: var(--hermod-danger);">
              {{ validationErrors.streams }}
            </span>
          </label>

          <label class="flex flex-col gap-1.5">
            <span class="text-xs font-medium" style="color: var(--hermod-text-secondary);">
              {{ l.chunkBytes }}
            </span>
            <fv-text-box
              v-model="form.chunkBytes"
              inputmode="numeric"
              :theme="themeMode"
              :disabled="store.state.operating"
              :focus-border-color="accent"
              :border-radius="6"
              class="w-full"
            />
            <span v-if="validationErrors.chunkBytes" class="text-xs" style="color: var(--hermod-danger);">
              {{ validationErrors.chunkBytes }}
            </span>
          </label>

          <label class="flex flex-col gap-1.5">
            <span class="text-xs font-medium" style="color: var(--hermod-text-secondary);">
              {{ l.windowBytes }}
            </span>
            <fv-text-box
              v-model="form.windowBytes"
              inputmode="numeric"
              :theme="themeMode"
              :disabled="store.state.operating"
              :focus-border-color="accent"
              :border-radius="6"
              class="w-full"
            />
            <span v-if="validationErrors.windowBytes" class="text-xs" style="color: var(--hermod-danger);">
              {{ validationErrors.windowBytes }}
            </span>
          </label>

          <label class="flex flex-col gap-1.5">
            <span class="text-xs font-medium" style="color: var(--hermod-text-secondary);">
              {{ l.udpBufferBytes }}
            </span>
            <fv-text-box
              v-model="form.udpBufferBytes"
              inputmode="numeric"
              :theme="themeMode"
              :disabled="store.state.operating"
              :focus-border-color="accent"
              :border-radius="6"
              class="w-full"
            />
            <span
              v-if="validationErrors.udpBufferBytes"
              class="text-xs"
              style="color: var(--hermod-danger);"
            >
              {{ validationErrors.udpBufferBytes }}
            </span>
          </label>

          <label class="flex flex-col gap-1.5">
            <span class="text-xs font-medium" style="color: var(--hermod-text-secondary);">
              {{ l.sliceBytes }}
            </span>
            <fv-text-box
              v-model="form.sliceBytes"
              inputmode="numeric"
              :theme="themeMode"
              :disabled="store.state.operating"
              :focus-border-color="accent"
              :border-radius="6"
              class="w-full"
            />
            <span v-if="validationErrors.sliceBytes" class="text-xs" style="color: var(--hermod-danger);">
              {{ validationErrors.sliceBytes }}
            </span>
          </label>

          <label class="flex flex-col gap-1.5">
            <span class="text-xs font-medium" style="color: var(--hermod-text-secondary);">
              {{ l.prefetch }}
            </span>
            <fv-text-box
              v-model="form.prefetch"
              inputmode="numeric"
              :theme="themeMode"
              :disabled="store.state.operating"
              :focus-border-color="accent"
              :border-radius="6"
              class="w-full"
            />
            <span v-if="validationErrors.prefetch" class="text-xs" style="color: var(--hermod-danger);">
              {{ validationErrors.prefetch }}
            </span>
          </label>

          <label class="flex flex-col gap-1.5">
            <span class="text-xs font-medium" style="color: var(--hermod-text-secondary);">
              {{ l.keepaliveSecs }}
            </span>
            <fv-text-box
              v-model="form.keepaliveSecs"
              inputmode="numeric"
              :theme="themeMode"
              :disabled="store.state.operating"
              :focus-border-color="accent"
              :border-radius="6"
              class="w-full"
            />
            <span
              v-if="validationErrors.keepaliveSecs"
              class="text-xs"
              style="color: var(--hermod-danger);"
            >
              {{ validationErrors.keepaliveSecs }}
            </span>
          </label>

          <label class="flex flex-col gap-1.5">
            <span class="text-xs font-medium" style="color: var(--hermod-text-secondary);">
              {{ l.idleTimeoutSecs }}
            </span>
            <fv-text-box
              v-model="form.idleTimeoutSecs"
              inputmode="numeric"
              :theme="themeMode"
              :disabled="store.state.operating"
              :focus-border-color="accent"
              :border-radius="6"
              class="w-full"
            />
            <span
              v-if="validationErrors.idleTimeoutSecs"
              class="text-xs"
              style="color: var(--hermod-danger);"
            >
              {{ validationErrors.idleTimeoutSecs }}
            </span>
          </label>

          <label class="flex flex-col gap-1.5">
            <span class="text-xs font-medium" style="color: var(--hermod-text-secondary);">
              {{ l.verbose }}
            </span>
            <n-select
              v-model:value="form.verbose"
              :options="verboseOptions"
              :disabled="store.state.operating"
            />
          </label>
        </div>

        <div
          class="flex items-center justify-between gap-4 pt-2 border-t"
          style="border-color: var(--hermod-border);"
        >
          <span class="text-[14px] font-medium" style="color: var(--hermod-text);">
            {{ l.quiet }}
          </span>
          <fv-toggle-switch
            v-model="form.quiet"
            :theme="themeMode"
            :switch-on-background="accent"
            :disabled="store.state.operating"
            on=""
            off=""
          />
        </div>
      </div>
    </fv-expander>

    <div>
      <fv-button
        :theme="themeMode"
        :background="accent"
        :foreground="accentFg"
        icon="Save"
        :disabled="store.state.operating"
        :border-radius="6"
        @click="handleSave"
      >
        {{ l.save }}
      </fv-button>
    </div>

    <!-- Diagnostics & Licenses -->
    <fv-expander
      v-model="diagnosticsExpanded"
      :title="l.diagnostics"
      content=""
      icon="Diagnostic"
      :theme="themeMode"
      :default-height="52"
      :max-height="420"
      :class="{ 'fluent-expander-auto': diagnosticsExpanded }"
      :title-background="isDark ? 'rgba(44,50,47,0.72)' : 'rgba(255,255,255,0.82)'"
      :expand-background="isDark ? 'rgba(37,42,40,0.68)' : 'rgba(255,255,255,0.72)'"
    >
      <div class="p-4 sm:p-5 flex flex-col gap-3">
        <!-- Bootstrap 元数据：版本 / 平台 / 本机地址，便于排查网络与版本问题 -->
        <div
          v-if="store.state.bootstrap"
          class="grid grid-cols-1 sm:grid-cols-[auto_1fr] gap-x-6 gap-y-1.5 text-[13px]"
        >
          <span class="font-medium" style="color: var(--hermod-text-secondary);">
            {{ l.versionLabel }}
          </span>
          <span class="fluent-mono break-all" style="color: var(--hermod-text);">
            {{ store.state.bootstrap.version }}
          </span>
          <span class="font-medium" style="color: var(--hermod-text-secondary);">
            {{ l.platformLabel }}
          </span>
          <span class="fluent-mono break-all" style="color: var(--hermod-text);">
            {{ store.state.bootstrap.platform }}
          </span>
          <template v-if="store.state.bootstrap.ipv4.length > 0">
            <span class="font-medium" style="color: var(--hermod-text-secondary);">
              {{ l.localAddresses }}
            </span>
            <span class="fluent-mono break-all" style="color: var(--hermod-text);">
              {{ [...store.state.bootstrap.ipv4, ...store.state.bootstrap.ipv6].join('  ·  ') }}
            </span>
          </template>
        </div>

        <div class="flex items-center justify-between gap-2">
          <fv-button
            :theme="themeMode"
            icon="Document"
            :border-radius="6"
            @click="licensesModalOpen = true"
          >
            {{ l.licenses }}
          </fv-button>
          <fv-button
            :theme="themeMode"
            icon="Refresh"
            :border-radius="6"
            @click="store.refreshLogs()"
          >
            {{ l.refresh }}
          </fv-button>
        </div>

        <pre
          class="fluent-card-subtle fluent-mono text-xs p-3.5 m-0 max-h-64 overflow-auto whitespace-pre-wrap break-all select-all"
          style="color: var(--hermod-text-secondary);"
        >{{ store.state.logs.length === 0 ? l.noLogs : store.state.logs.join('\n') }}</pre>
      </div>
    </fv-expander>

    <!-- Server Fingerprint Verification Modal -->
    <n-modal
      :show="fingerprintModal !== null"
      preset="card"
      :title="l.verifyFingerprint"
      style="width: min(460px, calc(100vw - 32px));"
      @update:show="(v) => !v && (fingerprintModal = null)"
    >
      <div class="flex flex-col gap-4">
        <p class="text-[14px] m-0" style="color: var(--hermod-text-secondary);">
          {{ l.fingerprintHint }}
        </p>
        <div
          class="fluent-card-subtle fluent-mono text-xs p-3 break-all select-all"
          style="color: var(--hermod-text);"
        >
          {{ fingerprintModal }}
        </div>
        <div class="flex justify-end gap-2.5 pt-1">
          <fv-button :theme="themeMode" :border-radius="6" @click="fingerprintModal = null">
            {{ l.cancel }}
          </fv-button>
          <fv-button
            :theme="themeMode"
            :background="accent"
            :foreground="accentFg"
            :border-radius="6"
            @click="handleTrust"
          >
            {{ l.trust }}
          </fv-button>
        </div>
      </div>
    </n-modal>

    <!-- Licenses Modal -->
    <n-modal
      :show="licensesModalOpen"
      preset="card"
      :title="l.licenses"
      style="width: min(460px, calc(100vw - 32px));"
      @update:show="(v) => (licensesModalOpen = v)"
    >
      <p
        class="text-[13.5px] leading-relaxed whitespace-pre-line m-0"
        style="color: var(--hermod-text-secondary);"
      >
        {{ l.licensesText }}
      </p>
    </n-modal>
  </form>
</template>
