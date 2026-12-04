<script setup lang="ts">
import { computed, getCurrentInstance, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import { NConfigProvider, NMessageProvider, NModal } from 'naive-ui';
import FluentTitlebar from './components/FluentTitlebar.vue';
import TransferView from './views/TransferView.vue';
import DevicesView from './views/DevicesView.vue';
import InboxView from './views/InboxView.vue';
import SettingsView from './views/SettingsView.vue';
import { useHermodStore, type NavTab } from './stores/hermod';
import { bridge } from './services/bridge';
import { getNaiveTheme, getNaiveThemeOverrides, HERMOD_ACCENT } from './theme/fluent';

const store = useHermodStore();
const l = store.messages;
const themeMode = store.resolvedTheme;
const isDark = computed(() => themeMode.value === 'dark');
const accent = computed(() => (isDark.value ? HERMOD_ACCENT.dark : HERMOD_ACCENT.light));
const accentFg = computed(() => (isDark.value ? '#081F17' : '#FFFFFF'));

const naiveTheme = computed(() => getNaiveTheme(isDark.value));
const naiveOverrides = computed(() => getNaiveThemeOverrides(isDark.value));

const navExpanded = ref(true);
const internalInstance = getCurrentInstance();

function applyThemeBindings(mode: 'light' | 'dark') {
  document.documentElement.dataset.theme = mode;
  const fvConfig = internalInstance?.appContext.config.globalProperties.$FvConfig;
  if (fvConfig && typeof fvConfig.changeTheme === 'function') {
    fvConfig.changeTheme(mode);
  }
}

watch(themeMode, (mode) => {
  applyThemeBindings(mode);
  // 同步原生窗口标题栏深浅色（bootstrap 之外的设置变更走这里）。
  void bridge.syncWindowTheme(mode).catch(() => {
    // 非窗口环境或早期调用失败可忽略
  });
}, { immediate: true });

// 同步 document lang，浏览器/辅助技术按此选择语言。
watch(store.locale, (value) => {
  document.documentElement.lang = value;
}, { immediate: true });

let mediaQuery: MediaQueryList | null = null;
function onSystemThemeChange(e: MediaQueryListEvent) {
  store.state.systemPrefersDark = e.matches;
}

onMounted(() => {
  if (typeof window !== 'undefined' && window.matchMedia) {
    mediaQuery = window.matchMedia('(prefers-color-scheme: dark)');
    store.state.systemPrefersDark = mediaQuery.matches;
    mediaQuery.addEventListener?.('change', onSystemThemeChange);
  }
  void store.initialize();
});

onBeforeUnmount(() => {
  mediaQuery?.removeEventListener?.('change', onSystemThemeChange);
  store.disposeListeners();
});

const desktopNavOptions = computed(() => [
  { key: 'transfer', name: l.value.transfer, icon: 'Send' },
  { key: 'devices', name: l.value.devices, icon: 'Devices3' },
  { key: 'inbox', name: l.value.inbox, icon: 'Inbox' },
]);

const mobileTabs = computed<Array<{ key: NavTab; label: string; icon: string }>>(() => [
  { key: 'transfer', label: l.value.transfer, icon: 'ms-Icon--Send' },
  { key: 'devices', label: l.value.devices, icon: 'ms-Icon--Devices3' },
  { key: 'inbox', label: l.value.inbox, icon: 'ms-Icon--Inbox' },
  { key: 'settings', label: l.value.settings, icon: 'ms-Icon--Settings' },
]);

const desktopNavValue = computed({
  get() {
    if (store.state.activeTab === 'settings') {
      return { key: '>setting', name: '>setting', type: 'setting' };
    }
    return (
      desktopNavOptions.value.find((item) => item.key === store.state.activeTab) ??
      desktopNavOptions.value[0]
    );
  },
  set(item: { key?: string; type?: string }) {
    if (item?.type === 'setting' || item?.key === '>setting') {
      store.state.activeTab = 'settings';
    } else if (
      item?.key === 'transfer' ||
      item?.key === 'devices' ||
      item?.key === 'inbox'
    ) {
      store.state.activeTab = item.key;
    }
  },
});

const activeTabTitle = computed(() => {
  switch (store.state.activeTab) {
    case 'transfer':
      return l.value.transfer;
    case 'devices':
      return l.value.devices;
    case 'inbox':
      return l.value.inbox;
    case 'settings':
      return l.value.settings;
  }
});

function retryError() {
  if (store.state.operating) return;
  if (store.state.bootstrap === null) {
    void store.initialize();
  } else {
    void store.refreshAll();
  }
}

// 服务器未信任时直接引导到设置页完成指纹验证。
function gotoTrustServer() {
  store.state.error = null;
  store.state.activeTab = 'settings';
}
</script>

<template>
  <n-config-provider :theme="naiveTheme" :theme-overrides="naiveOverrides">
    <n-message-provider>
      <div
        class="hermod-shell flex flex-col w-full h-full overflow-hidden"
        :class="{ 'hermod-shell--android': store.state.isAndroid }"
      >
        <!-- Desktop Custom Fluent Titlebar -->
        <FluentTitlebar :title="l.appTitle" />

        <!-- Mobile Top Compact Fluent Header -->
        <header
          class="flex md:hidden items-center justify-between px-4 min-h-13 pt-safe border-b shrink-0"
          style="border-color: var(--hermod-border); background: var(--hermod-nav-bg);"
        >
          <div class="flex items-center gap-2.5 py-2.5">
            <span
              class="inline-flex items-center justify-center w-6 h-6 rounded-md text-xs font-semibold"
              style="background: var(--hermod-accent); color: var(--hermod-accent-fg);"
            >
              H
            </span>
            <h1 class="text-base font-semibold m-0" style="color: var(--hermod-text);">
              {{ activeTabTitle }}
            </h1>
          </div>
          <fv-button
            v-if="store.state.fileOperating"
            :theme="themeMode"
            icon="Cancel"
            :font-size="12"
            :border-radius="6"
            @click="store.cancelFileOperation()"
          >
            {{ l.cancelFileOperation }}
          </fv-button>
        </header>

        <!-- Main Workspace Body -->
        <div class="flex flex-1 min-h-0 overflow-hidden">
          <!-- Desktop Fluent NavigationView Sidebar -->
          <aside class="hidden md:flex shrink-0 h-full border-r" style="border-color: var(--hermod-border);">
            <fv-navigation-view
              v-model="desktopNavValue"
              v-model:expand="navExpanded"
              :options="desktopNavOptions"
              :title="l.appTitle"
              :setting-title="l.settings"
              :theme="themeMode"
              :show-back="false"
              :show-search="false"
              :show-setting="true"
              :expand-width="220"
              :compact-width="52"
              :expand-display="920"
              :full-size-display="768"
              :mobile-display="0"
              background="transparent"
              class="h-full"
              @setting-click="store.state.activeTab = 'settings'"
            />
          </aside>

          <!-- Page Content Area -->
          <main class="flex-1 min-w-0 h-full overflow-y-auto fluent-scroll">
            <div class="w-full max-w-4xl mx-auto px-4 py-4 md:px-8 md:py-6 flex flex-col gap-4">
              <!-- Desktop Page Heading -->
              <div class="hidden md:flex items-center justify-between gap-4 pb-1">
                <h1 class="text-2xl font-semibold tracking-tight m-0" style="color: var(--hermod-text);">
                  {{ activeTabTitle }}
                </h1>
                <fv-button
                  v-if="store.state.fileOperating"
                  :theme="themeMode"
                  icon="Cancel"
                  :border-radius="6"
                  @click="store.cancelFileOperation()"
                >
                  {{ l.cancelFileOperation }}
                </fv-button>
              </div>

              <!-- Error Banner -->
              <section
                v-if="store.state.error"
                class="fluent-card p-4 flex flex-col sm:flex-row sm:items-center justify-between gap-3"
                style="border-color: var(--hermod-danger); background: var(--hermod-danger-bg);"
                role="alert"
              >
                <div class="flex items-start gap-3 min-w-0">
                  <i
                    class="ms-Icon ms-Icon--ErrorBadge text-lg mt-0.5 shrink-0"
                    style="color: var(--hermod-danger);"
                  />
                  <div class="min-w-0 text-[13.5px] leading-snug">
                    <div class="font-semibold" style="color: var(--hermod-danger);">
                      {{ l.errorTitle }}
                    </div>
                    <div class="break-words mt-0.5" style="color: var(--hermod-text);">
                      {{ l.errorDetails(store.state.error.code, store.state.error.message) }}
                    </div>
                    <div
                      v-if="store.state.error.retryable"
                      class="text-xs mt-1"
                      style="color: var(--hermod-text-secondary);"
                    >
                      {{ l.retryable }}
                    </div>
                  </div>
                </div>
                <div class="flex flex-col sm:flex-row gap-2.5 shrink-0 self-start sm:self-center">
                  <fv-button
                    v-if="store.state.error.code === 'untrusted_server'"
                    :theme="themeMode"
                    :background="accent"
                    :foreground="accentFg"
                    icon="Shield"
                    :border-radius="6"
                    @click="gotoTrustServer"
                  >
                    {{ l.gotoTrustServer }}
                  </fv-button>
                  <fv-button
                    :theme="themeMode"
                    icon="Refresh"
                    :disabled="store.state.operating"
                    :border-radius="6"
                    @click="retryError"
                  >
                    {{ l.retry }}
                  </fv-button>
                </div>
              </section>

              <!-- Initial Busy Spinner -->
              <div
                v-if="store.state.busy"
                class="flex items-center justify-center py-20"
              >
                <fv-progress-ring :loading="true" :color="accent" size="md" />
              </div>

              <!-- Keep Views Alive to Preserve Draft Inputs -->
              <template v-else>
                <TransferView v-show="store.state.activeTab === 'transfer'" />
                <DevicesView v-show="store.state.activeTab === 'devices'" />
                <InboxView v-show="store.state.activeTab === 'inbox'" />
                <SettingsView v-show="store.state.activeTab === 'settings'" />
              </template>
            </div>
          </main>
        </div>

        <!-- Mobile Bottom Navigation Bar -->
        <nav
          class="flex md:hidden items-stretch justify-around border-t pb-safe shrink-0"
          style="border-color: var(--hermod-border); background: var(--hermod-nav-bg); backdrop-filter: blur(20px);"
          :aria-label="l.appTitle"
        >
          <button
            v-for="tab in mobileTabs"
            :key="tab.key"
            type="button"
            class="mobile-tab-btn"
            :class="{ 'mobile-tab-btn--active': store.state.activeTab === tab.key }"
            @click="store.state.activeTab = tab.key"
          >
            <span class="mobile-tab-indicator" />
            <i class="ms-Icon text-[17px]" :class="tab.icon" />
            <span class="text-[11px] font-medium leading-tight truncate max-w-full">
              {{ tab.label }}
            </span>
          </button>
        </nav>

        <!-- Close Confirmation Modal -->
        <n-modal
          :show="store.state.closeConfirmVisible"
          preset="card"
          :title="l.closeTitle"
          style="width: min(420px, calc(100vw - 32px));"
          @update:show="(v) => !v && store.cancelClose()"
        >
          <div class="flex flex-col gap-4">
            <p class="text-[14px] m-0" style="color: var(--hermod-text-secondary);">
              {{ l.closeHint }}
            </p>
            <div class="flex justify-end gap-2.5 pt-1">
              <fv-button :theme="themeMode" :border-radius="6" @click="store.cancelClose()">
                {{ l.cancel }}
              </fv-button>
              <fv-button
                :theme="themeMode"
                :background="accent"
                :foreground="accentFg"
                :border-radius="6"
                @click="store.confirmClose()"
              >
                {{ l.stopClose }}
              </fv-button>
            </div>
          </div>
        </n-modal>
      </div>
    </n-message-provider>
  </n-config-provider>
</template>

<style scoped>
.mobile-tab-btn {
  position: relative;
  flex: 1 1 0;
  min-width: 0;
  min-height: 54px;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 3px;
  padding: 6px 4px;
  border: none;
  background: transparent;
  color: var(--hermod-text-secondary);
  cursor: pointer;
  transition: color 0.15s ease, background-color 0.15s ease;
}

.mobile-tab-btn--active {
  color: var(--hermod-accent);
}

.mobile-tab-indicator {
  position: absolute;
  top: 0;
  width: 24px;
  height: 3px;
  border-radius: 0 0 999px 999px;
  background: transparent;
  transition: background-color 0.15s ease, width 0.15s ease;
}

.mobile-tab-btn--active .mobile-tab-indicator {
  background: var(--hermod-accent);
  width: 32px;
}
</style>
