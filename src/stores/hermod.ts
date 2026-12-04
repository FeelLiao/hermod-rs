import { computed, reactive } from 'vue';
import type {
  ApiBootstrap,
  ApiSettings,
  GuiDeviceDto,
  GuiError,
  ReceivedItem,
  Selection,
  StartRequest,
  TransferEvent,
  TransferSnapshot,
} from '../types/hermod';
import { bridge, normalizeError } from '../services/bridge';
import { getMessages, resolveLocale, type LocaleKey, type Messages } from '../i18n';

export type NavTab = 'transfer' | 'devices' | 'inbox' | 'settings';

interface HermodState {
  initialized: boolean;
  busy: boolean;
  operating: boolean;
  fileOperating: boolean;
  fileCancelRequested: boolean;
  cancellingFile: boolean;
  shuttingDown: boolean;
  isAndroid: boolean;
  requestPairing: boolean;
  bootstrap: ApiBootstrap | null;
  settings: ApiSettings | null;
  taskSettings: ApiSettings | null;
  status: TransferSnapshot | null;
  selection: Selection | null;
  inbox: ReceivedItem[];
  devices: GuiDeviceDto[];
  logs: string[];
  error: GuiError | null;
  activeTab: NavTab;
  closeConfirmVisible: boolean;
  systemPrefersDark: boolean;
}

const state = reactive<HermodState>({
  initialized: false,
  busy: true,
  operating: false,
  fileOperating: false,
  fileCancelRequested: false,
  cancellingFile: false,
  shuttingDown: false,
  isAndroid: false,
  requestPairing: true,
  bootstrap: null,
  settings: null,
  taskSettings: null,
  status: null,
  selection: null,
  inbox: [],
  devices: [],
  logs: [],
  error: null,
  activeTab: 'transfer',
  closeConfirmVisible: false,
  systemPrefersDark:
    typeof window !== 'undefined' &&
    window.matchMedia?.('(prefers-color-scheme: dark)').matches,
});

let statusRevision = 0;
let terminalRefreshed = false;
let unlistenStatus: (() => void) | null = null;
let unlistenClose: (() => void) | null = null;

const active = computed(() => state.status !== null && !state.status.done);

const canStart = computed(
  () =>
    state.initialized &&
    !state.shuttingDown &&
    !state.busy &&
    !state.operating &&
    !active.value,
);

const locale = computed<LocaleKey>(() => resolveLocale(state.settings?.language));
const messages = computed<Messages>(() => getMessages(locale.value));

const resolvedTheme = computed<'light' | 'dark'>(() => {
  const mode = state.settings?.theme ?? 'system';
  if (mode === 'light' || mode === 'dark') return mode;
  return state.systemPrefersDark ? 'dark' : 'light';
});

async function refreshStatus(revision = statusRevision) {
  if (!state.initialized || state.shuttingDown) return;
  try {
    const snap = await bridge.status();
    if (state.shuttingDown || revision !== statusRevision) return;
    await applyStatus(snap);
  } catch (err) {
    if (revision === statusRevision) {
      state.error = normalizeError(err);
    }
  }
}

async function applyStatus(value: TransferSnapshot | null) {
  if (state.shuttingDown) return;
  state.status = value;
  const terminal = value?.done === true;
  if (value !== null && !terminal) {
    terminalRefreshed = false;
  }
  const shouldRefresh = terminal && !terminalRefreshed;
  if (shouldRefresh) {
    terminalRefreshed = true;
    state.selection = null;
  }
  if (shouldRefresh) {
    await Promise.all([refreshInbox(), refreshDevices()]);
  }
}

async function runGuarded(action: () => Promise<void>): Promise<boolean> {
  if (state.shuttingDown || !state.initialized || state.operating) return false;
  state.operating = true;
  state.error = null;
  try {
    await action();
    return true;
  } catch (err) {
    state.error = normalizeError(err);
    return false;
  } finally {
    state.operating = false;
  }
}

async function runFileOperation(action: () => Promise<void>): Promise<boolean> {
  return runGuarded(async () => {
    state.fileOperating = true;
    state.fileCancelRequested = false;
    try {
      await action();
    } finally {
      state.fileOperating = false;
    }
  });
}

async function initialize() {
  if (state.initialized || state.operating || state.shuttingDown) return;
  state.operating = true;
  state.error = null;
  try {
    state.isAndroid = await bridge.isAndroidPlatform().catch(() => false);
    if (!unlistenStatus) {
      unlistenStatus = await bridge.onStatus((event: TransferEvent) => {
        if (state.shuttingDown) return;
        statusRevision += 1;
        void applyStatus(event.status);
      });
    }
    if (!unlistenClose) {
      unlistenClose = await bridge.onCloseRequested(() => {
        if (active.value) {
          state.closeConfirmVisible = true;
        } else {
          void confirmClose();
        }
      });
    }
    const revision = statusRevision;
    const boot = await bridge.bootstrap();
    state.bootstrap = boot;
    state.settings = boot.settings;
    state.initialized = true;
    await Promise.all([
      refreshStatus(revision),
      refreshInbox(),
      refreshDevices(),
      refreshLogs(),
    ]);
  } catch (err) {
    state.error = normalizeError(err);
  } finally {
    state.busy = false;
    state.operating = false;
  }
}

async function refreshAll() {
  await Promise.all([
    refreshStatus(),
    refreshInbox(),
    refreshDevices(),
    refreshLogs(),
  ]);
}

async function refreshInbox() {
  if (!state.initialized || state.shuttingDown) return;
  try {
    state.inbox = await bridge.inbox();
  } catch (err) {
    state.error = normalizeError(err);
  }
}

async function refreshDevices() {
  if (!state.initialized || state.shuttingDown) return;
  try {
    state.devices = await bridge.devices();
  } catch (err) {
    state.error = normalizeError(err);
  }
}

async function refreshLogs() {
  if (!state.initialized || state.shuttingDown) return;
  try {
    state.logs = await bridge.logs();
  } catch (err) {
    state.error = normalizeError(err);
  }
}

async function chooseFile(): Promise<boolean> {
  if (active.value) return false;
  return runFileOperation(async () => {
    const value = await bridge.chooseSource();
    if (!state.fileCancelRequested && value !== null) {
      state.selection = value;
    }
  });
}

async function cancelFileOperation(): Promise<boolean> {
  if (state.shuttingDown || !state.fileOperating || state.cancellingFile) return false;
  state.cancellingFile = true;
  state.fileCancelRequested = true;
  try {
    await bridge.cancelFileOperation();
    return true;
  } catch (err) {
    state.error = normalizeError(err);
    return false;
  } finally {
    state.cancellingFile = false;
  }
}

async function startTransfer(params: {
  sourceId?: string | null;
  code?: string | null;
  fromDevice?: string | null;
}): Promise<boolean> {
  if (!canStart.value) return false;
  return runGuarded(async () => {
    const sourceId = params.sourceId ?? null;
    const code = params.code ?? null;
    const fromDevice = params.fromDevice ?? null;
    if (sourceId === null && code === null && fromDevice === null) {
      throw { code: 'invalid_input', message: 'Choose a source first.', retryable: false };
    }
    const revision = statusRevision;
    terminalRefreshed = false;
    state.taskSettings = state.settings;
    const request: StartRequest = {
      source_id: sourceId,
      code,
      text: null,
      from_device: fromDevice,
      pair: fromDevice === null && state.requestPairing,
    };
    await bridge.start(request);
    await refreshStatus(revision);
  });
}

function sendFile() {
  return startTransfer({ sourceId: state.selection?.id ?? null });
}

function receiveCode(code: string) {
  return startTransfer({ code: code.trim() });
}

function receiveFromDevice(deviceId: string) {
  return startTransfer({ fromDevice: deviceId });
}

function cancelTransfer() {
  return runGuarded(async () => {
    const revision = statusRevision;
    await bridge.cancel();
    await refreshStatus(revision);
  });
}

function chooseDestination(): Promise<string | null> {
  let result: string | null = null;
  return runGuarded(async () => {
    result = await bridge.chooseDestination();
    if (result !== null && state.settings) {
      state.settings = { ...state.settings, destination: result };
    }
  }).then((ok) => (ok ? result : null));
}

function clearDestination() {
  return runGuarded(async () => {
    await bridge.clearDestination();
    if (state.settings) {
      state.settings = { ...state.settings, destination: null };
    }
  });
}

function exportItem(item: ReceivedItem) {
  return runFileOperation(async () => {
    await bridge.exportReceived(item.id);
  });
}

function removeItem(item: ReceivedItem) {
  return runGuarded(async () => {
    await bridge.removeReceived(item.id);
    await refreshInbox();
  });
}

function renameDevice(id: string, name: string) {
  return runGuarded(async () => {
    await bridge.renameDevice(id, name);
    await refreshDevices();
  });
}

function removeDevice(id: string) {
  return runGuarded(async () => {
    await bridge.removeDevice(id);
    await refreshDevices();
  });
}

async function probeServer(server: string): Promise<string | null> {
  let result: string | null = null;
  await runGuarded(async () => {
    result = await bridge.probeServer(server);
  });
  return result;
}

function trustServer(server: string, fingerprint: string) {
  return runGuarded(() => bridge.trustServer(server, fingerprint));
}

function saveSettings(value: ApiSettings) {
  return runGuarded(async () => {
    await bridge.saveSettings(value);
    state.settings = value;
  });
}

function setPairing(value: boolean) {
  if (canStart.value) {
    state.requestPairing = value;
  }
}

async function confirmClose() {
  state.shuttingDown = true;
  state.closeConfirmVisible = false;
  await bridge.confirmClose();
}

function cancelClose() {
  state.closeConfirmVisible = false;
}

function disposeListeners() {
  unlistenStatus?.();
  unlistenStatus = null;
  unlistenClose?.();
  unlistenClose = null;
}

export function useHermodStore() {
  return {
    state,
    active,
    canStart,
    locale,
    messages,
    resolvedTheme,
    initialize,
    refreshAll,
    refreshInbox,
    refreshDevices,
    refreshLogs,
    chooseFile,
    cancelFileOperation,
    sendFile,
    receiveCode,
    receiveFromDevice,
    cancelTransfer,
    exportItem,
    chooseDestination,
    clearDestination,
    removeItem,
    renameDevice,
    removeDevice,
    probeServer,
    trustServer,
    saveSettings,
    setPairing,
    confirmClose,
    cancelClose,
    disposeListeners,
  };
}
