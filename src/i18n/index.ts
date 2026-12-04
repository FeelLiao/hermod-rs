export type LocaleKey = 'zh-CN' | 'en-US';

export interface Messages {
  appTitle: string;
  transfer: string;
  devices: string;
  inbox: string;
  settings: string;
  send: string;
  receive: string;
  chooseFile: string;
  generateCode: string;
  transferCode: string;
  connectReceive: string;
  transferHint: string;
  pairRequest: string;
  pairHint: string;
  pairedDevices: string;
  receivePairedHint: string;
  receiveCodeHint: string;
  paired: string;
  pairingPending: string;
  nextTransfer: string;
  chooseFileHint: string;
  inboxChecksum: string;
  cancel: string;
  refresh: string;
  delete: string;
  rename: string;
  exportFile: string;
  save: string;
  saved: string;
  confirmDelete: string;
  deleteHint: string;
  emptyInbox: string;
  privateInboxHint: string;
  ownDevice: string;
  emptyDevices: string;
  deviceName: string;
  receiveDevice: string;
  deviceHint: string;
  server: string;
  verifyFingerprint: string;
  fingerprintHint: string;
  trust: string;
  settingsHint: string;
  sendTransport: string;
  receiveTransport: string;
  profile: string;
  mtu: string;
  congestion: string;
  words: string;
  verbose: string;
  quiet: string;
  theme: string;
  language: string;
  system: string;
  light: string;
  dark: string;
  auto: string;
  lan: string;
  wan: string;
  advanced: string;
  streams: string;
  chunkBytes: string;
  windowBytes: string;
  udpBufferBytes: string;
  sliceBytes: string;
  prefetch: string;
  keepaliveSecs: string;
  idleTimeoutSecs: string;
  invalidNumber: string;
  cancelFileOperation: string;
  ipFamily: string;
  ipv4: string;
  ipv6: string;
  diagnostics: string;
  noLogs: string;
  retry: string;
  errorTitle: string;
  retryable: string;
  preparingSource: string;
  connectingSignaling: string;
  waitingForPeer: string;
  sending: string;
  receiving: string;
  completed: string;
  cancelled: string;
  failed: string;
  verifying: string;
  closeTitle: string;
  closeHint: string;
  stopClose: string;
  licenses: string;
  licensesText: string;
  copy: string;
  copied: string;
  exportDirectory: string;
  exportDirectoryHint: string;
  chooseDirectory: string;
  clear: string;
  notSet: string;
  gotoTrustServer: string;
  appInfo: string;
  versionLabel: string;
  platformLabel: string;
  localAddresses: string;
  errorDetails: (code: string, message: string) => string;
}

const zhCN: Messages = {
  appTitle: 'Hermod',
  transfer: '传输',
  devices: '设备',
  inbox: '收件箱',
  settings: '设置',
  send: '发送文件',
  receive: '接收',
  chooseFile: '选择文件',
  generateCode: '生成传输码',
  transferCode: '传输码',
  connectReceive: '连接并接收',
  transferHint: '端到端加密文件传输。接收到的文件在主动导出前仅保存在应用私有目录。',
  pairRequest: '请求设备配对',
  pairHint: '双方必须明确同意。若对端不支持配对，请仅在接受单次传输时主动关闭此项。',
  pairedDevices: '已配对设备',
  receivePairedHint: '连接已配对设备当前的发送任务。已配对不代表设备在线。',
  receiveCodeHint: '有传输码？输入后连接发送方。',
  paired: '已配对',
  pairingPending: '配对待确认',
  nextTransfer: '下一次传输',
  chooseFileHint: '选择文件，然后生成传输码交给接收方。',
  inboxChecksum: 'SHA-256 校验和',
  cancel: '取消',
  refresh: '刷新',
  delete: '删除',
  rename: '备注',
  exportFile: '导出',
  save: '保存设置',
  saved: '设置已保存',
  confirmDelete: '确认删除？',
  deleteHint: '此操作无法撤销。请先导出需要保留的文件。',
  emptyInbox: '暂无已验证文件',
  privateInboxHint: '仅显示通过 SHA-256 校验的文件。请主动导出以在应用外保留；卸载应用可能删除私有副本。',
  ownDevice: '本机设备',
  emptyDevices: '暂无可信设备',
  deviceName: '设备备注',
  receiveDevice: '从此设备接收',
  deviceHint: '可信设备仅在协议认证配对完成后添加，不支持远程浏览文件。',
  server: '信令服务器',
  verifyFingerprint: '验证服务器指纹',
  fingerprintHint: '信任前，请通过独立渠道核对以下 SHA-256 SPKI 指纹。',
  trust: '信任',
  settingsHint: '所有值由 Rust 验证并持久化。新任务使用已保存设置的冻结快照。',
  sendTransport: '发送协议',
  receiveTransport: '接收协议',
  profile: '网络档位',
  mtu: 'MTU（auto 或字节数）',
  congestion: '拥塞控制',
  words: '传输码单词数量',
  verbose: '日志级别',
  quiet: '精简传输状态',
  theme: '主题',
  language: '语言',
  system: '跟随系统',
  light: '浅色',
  dark: '深色',
  auto: '自动',
  lan: '局域网',
  wan: '广域网',
  advanced: '高级网络调优',
  streams: '并行流（留空自动）',
  chunkBytes: '分块字节数',
  windowBytes: '窗口字节数',
  udpBufferBytes: 'UDP 缓冲字节数',
  sliceBytes: '切片字节数',
  prefetch: '预取数量',
  keepaliveSecs: '保活秒数',
  idleTimeoutSecs: '空闲超时秒数',
  invalidNumber: '请输入支持范围内的整数。',
  cancelFileOperation: '取消文件操作',
  ipFamily: 'IP 地址族',
  ipv4: '仅 IPv4',
  ipv6: '仅 IPv6',
  diagnostics: '诊断',
  noLogs: '暂无日志。',
  retry: '重试',
  errorTitle: '操作失败',
  retryable: '可重试此操作。',
  preparingSource: '准备文件',
  connectingSignaling: '连接信令服务',
  waitingForPeer: '等待对端',
  sending: '发送中',
  receiving: '接收中',
  completed: '校验完成',
  cancelled: '已取消',
  failed: '失败',
  verifying: '等待完成与校验',
  closeTitle: '停止当前传输？',
  closeHint: '关闭将停止当前传输，已校验收件仍会保留。',
  stopClose: '停止并关闭',
  licenses: '开源许可',
  licensesText:
    'Hermod 基于 MIT 许可证开源。\n底层采用 Rust (hermod-core / quinn / rustls)、Tauri、Vue 3、VFluent3、Naive UI 与 Tailwind CSS。',
  copy: '复制',
  copied: '已复制',
  exportDirectory: '默认导出目录',
  exportDirectoryHint: '导出时另存对话框将默认打开此目录。接收仍先保存在私有收件箱，导出需手动确认。',
  chooseDirectory: '选择目录',
  clear: '清除',
  notSet: '未设置',
  gotoTrustServer: '去验证服务器指纹',
  appInfo: '关于与网络',
  versionLabel: '版本',
  platformLabel: '平台',
  localAddresses: '本机地址',
  errorDetails: (code, message) => `${code}：${message}`,
};

const enUS: Messages = {
  appTitle: 'Hermod',
  transfer: 'Transfer',
  devices: 'Devices',
  inbox: 'Inbox',
  settings: 'Settings',
  send: 'Send file',
  receive: 'Receive',
  chooseFile: 'Choose file',
  generateCode: 'Generate transfer code',
  transferCode: 'Transfer code',
  connectReceive: 'Connect and receive',
  transferHint: 'Encrypted peer-to-peer file transfer. Received files remain private until you export them.',
  pairRequest: 'Request device pairing',
  pairHint:
    'Both peers must explicitly agree. If the peer does not support pairing, turn this off only for a one-time transfer.',
  pairedDevices: 'Paired devices',
  receivePairedHint:
    'Connect to a paired device’s current sending task. Pairing does not indicate that a device is online.',
  receiveCodeHint: 'Have a transfer code? Enter it to connect to the sender.',
  paired: 'Paired',
  pairingPending: 'Pairing pending',
  nextTransfer: 'Next transfer',
  chooseFileHint: 'Choose a file, then create a code for the receiver.',
  inboxChecksum: 'SHA-256 checksum',
  cancel: 'Cancel',
  refresh: 'Refresh',
  delete: 'Delete',
  rename: 'Rename',
  exportFile: 'Export',
  save: 'Save settings',
  saved: 'Settings saved',
  confirmDelete: 'Delete this item?',
  deleteHint: 'This cannot be undone. Export any files you want to keep first.',
  emptyInbox: 'No verified files',
  privateInboxHint:
    'Only SHA-256 verified files appear here. Export files to keep them outside the app; uninstalling may remove private copies.',
  ownDevice: 'This device',
  emptyDevices: 'No trusted devices',
  deviceName: 'Device name',
  receiveDevice: 'Receive from device',
  deviceHint: 'Trusted devices are added only after authenticated protocol pairing. This is not remote file browsing.',
  server: 'Signaling server',
  verifyFingerprint: 'Verify fingerprint',
  fingerprintHint: 'Compare this SHA-256 SPKI fingerprint through an independent channel before trusting it.',
  trust: 'Trust',
  settingsHint: 'Rust validates and persists these values. Each new task uses a frozen snapshot of saved settings.',
  sendTransport: 'Send transport',
  receiveTransport: 'Receive transport',
  profile: 'Network profile',
  mtu: 'MTU (auto or bytes)',
  congestion: 'Congestion control',
  words: 'Transfer-code words',
  verbose: 'Log level',
  quiet: 'Compact transfer status',
  theme: 'Theme',
  language: 'Language',
  system: 'System',
  light: 'Light',
  dark: 'Dark',
  auto: 'Automatic',
  lan: 'LAN',
  wan: 'WAN',
  advanced: 'Advanced network tuning',
  streams: 'Streams (empty = automatic)',
  chunkBytes: 'Chunk bytes',
  windowBytes: 'Window bytes',
  udpBufferBytes: 'UDP buffer bytes',
  sliceBytes: 'Slice bytes',
  prefetch: 'Prefetch',
  keepaliveSecs: 'Keepalive seconds',
  idleTimeoutSecs: 'Idle timeout seconds',
  invalidNumber: 'Enter a whole number within the supported range.',
  cancelFileOperation: 'Cancel file operation',
  ipFamily: 'IP address family',
  ipv4: 'IPv4 only',
  ipv6: 'IPv6 only',
  diagnostics: 'Diagnostics',
  noLogs: 'No logs available.',
  retry: 'Retry',
  errorTitle: 'Operation failed',
  retryable: 'You may retry this operation.',
  preparingSource: 'Preparing source',
  connectingSignaling: 'Connecting to signaling',
  waitingForPeer: 'Waiting for peer',
  sending: 'Sending',
  receiving: 'Receiving',
  completed: 'Verified and complete',
  cancelled: 'Cancelled',
  failed: 'Failed',
  verifying: 'Awaiting completion and verification',
  closeTitle: 'Stop the active transfer?',
  closeHint: 'Closing stops the current transfer. Verified inbox files remain stored.',
  stopClose: 'Stop and close',
  licenses: 'Open-source licenses',
  licensesText:
    'Hermod is licensed under the MIT License.\nPowered by Rust (hermod-core / quinn / rustls), Tauri, Vue 3, VFluent3, Naive UI and Tailwind CSS.',
  copy: 'Copy',
  copied: 'Copied',
  exportDirectory: 'Default export directory',
  exportDirectoryHint:
    'The export save dialog opens at this directory. Received files still land in the private inbox first; exporting always asks for confirmation.',
  chooseDirectory: 'Choose directory',
  clear: 'Clear',
  notSet: 'Not set',
  gotoTrustServer: 'Verify the server fingerprint',
  appInfo: 'About & network',
  versionLabel: 'Version',
  platformLabel: 'Platform',
  localAddresses: 'Local addresses',
  errorDetails: (code, message) => `${code}: ${message}`,
};

export function resolveLocale(setting?: string | null): LocaleKey {
  if (setting === 'zh-CN' || setting === 'zh') return 'zh-CN';
  if (setting === 'en-US' || setting === 'en') return 'en-US';
  if (typeof navigator !== 'undefined' && navigator.language.toLowerCase().startsWith('zh')) {
    return 'zh-CN';
  }
  return 'en-US';
}

export function getMessages(locale: LocaleKey): Messages {
  return locale === 'zh-CN' ? zhCN : enUS;
}
