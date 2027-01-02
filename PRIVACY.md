# HermodTransfer / Hermod Privacy Policy · 隐私政策

[简体中文](#简体中文) · [English](#english)

## 简体中文

本次更新日期为 2027 年 1 月 2 日。

本政策适用于 FeelLiao 发布的 HermodTransfer（Microsoft Store ID：`9PMPWN3HMR3M`），
以及同一项目的 Hermod 桌面端、Android 端和命令行客户端。下文“应用”指这些客户端，
“我们”指发布者 FeelLiao。隐私联系邮箱：[feel2027@outlook.com](mailto:feel2027@outlook.com)。

### 1. 应用如何工作

应用通过传输码或双方选择的已配对设备建立加密的 IPv4 局域网或 IPv6 点对点连接，用于发送你选择的文件或输入的文本。
信令服务器协助双方配对和交换连接信息；文件内容在两台设备之间直传，不经过信令服务器中转。
应用不要求注册账户。我们没有在应用中集成广告、用户行为分析，或自动向开发者上传日志、文件及崩溃报告的功能。
这不表示应用“完全不处理个人信息”：你选择的内容、文件名和连接地址本身可能包含个人信息。

### 2. 处理哪些数据，以及处理目的

- **发送和接收内容**：应用读取你选择的文件、输入的文本，或 CLI 接收的标准输入，并处理文件名、大小、内容类型和 SHA-256 摘要，用于传输、进度显示、完整性校验及保存。接收方会得到内容及传输所需的文件元数据。
- **连接数据**：应用处理本机与对端的 IP 地址、端口、传输码、配对频道编号、协议和握手数据，用于找到对方、验证双方掌握相同传输码并建立连接。对端可以获知建立直连所需的网络地址；传输码不是实名身份认证。
- **设备 ID**　应用在本机读取 Windows 的 WinRT 发布者范围标识、Android 的 `ANDROID_ID` 或 Linux 的 `machine-id`，结合平台和 Hermod 应用范围生成 32 位十六进制设备 ID。系统原始值留在本机。派生 ID 用于显示、配对和按设备收发，有可能跨重装和不同服务器关联同一设备。系统标识不可用时仍可用普通传输码收发。
- **配对信息**　应用在本机保留签名私钥、已配对设备的 ID 和公钥、配对秘密与本机备注。双方使用配对秘密和按发送、接收顺序排列的公钥生成路由标记，供服务器匹配同一次定向收发。设备 ID 或标记本身不足以通过对端认证。隐藏界面上的 ID 或地址只影响显示。
- **本地偏好及授权**：应用按平台保存语言、主题、网络参数、日志等级、信令服务器地址、信任指纹、导出路径或 Android 授权 URI。
- **本地诊断**　图形客户端记录传输阶段、大小、延迟和错误类别等信息。诊断日志在写入内存前会过滤连接地址、路径、文件名和传输码等字段。失败卡片单独提供脱敏诊断，复制内容仅包括可用的版本、阶段、IP 版本、重试次数和错误代码。CLI 详细日志可能包含地址、频道编号和路径，请先检查再分享。应用不会自动上传日志。
- **你主动发送的反馈**：如果你通过邮件或 GitHub 联系我们，我们会收到你的邮箱地址或 GitHub 账号，以及你提供的问题描述和附件，用于回复、排错和处理隐私请求。请仅提供处理问题所需的信息。

### 3. 信令服务器和其他接收方

0.6.0 客户端的默认信令地址是 `wss://oracle.feelt.dpdns.org:443`。这是第三方服务，并非由本应用发布者管理。
信令服务和终止 TLS 连接的反向代理（如启用的 Cloudflare 代理）可以看到各自收到的连接来源地址、请求时间、频道编号和外层信令消息。
按设备收发时，它们还可看到派生设备 ID、签名公钥、收发方向、路由标记、任务标识和等待续期等信息，可能据此关联通信双方及多次活动。
等待期间，客户端会定期续期，断线后可能自动重新登记。本次等待仅授权接收一次，用户可取消。
端点和文件预告（文件名、类型、大小等）在设备之间加密。信令服务及代理无需获取配对秘密、私钥、传输码中的密码单词、明文文件内容或文本正文。
我们无法确认第三方服务及代理的实际日志内容、保存期限或服务器所在地，无法承诺零日志或立即删除数据。
你可以在设置中改用自行信任的兼容信令服务器，并核实其隐私安排。检查连接或获取指纹也会连接该服务并暴露连接来源地址。

文件及文本会发送给掌握完整传输码并成功连接的对端，或你选定并通过认证的已配对设备。请只与预期接收方分享传输码。
对方收到内容后可能自行保存或转发，应用无法远程撤回或删除对方的副本。
连接数据可能发送到信令服务器所在国家或地区，文件会发送到接收方所在地区；应用不限制这些服务或设备的地理位置。

如果你选择系统文件选择器中的云盘或云端文档，或将文件另存到云同步目录，相关提供方可能处理该文件。
Microsoft Store、操作系统、系统文件选择器、剪贴板或备份服务也可能按各自设置和政策处理运行、诊断或同步数据；
这些服务的处理不等于应用向开发者上传文件。使用邮件咨询时，邮箱服务商会处理邮件。
访问 GitHub 上的项目、政策或提交问题时，适用 [GitHub 隐私声明](https://docs.github.com/en/site-policy/privacy-policies/github-general-privacy-statement)。

### 4. 保存位置和保留期限

- **已验证收件**：GUI 将收到的文件和对应文件名、大小、摘要保存在设备的应用私有收件箱，直到你删除或清除相应应用数据。另存副本或导出失败不会自动删除收件箱副本。CLI 将接收结果保存到你指定的位置；这些文件由你自行管理。
- **文件夹与传输包**　选中的目录会递归发送，包括可读取的隐藏文件。接收端只保存压缩包。选择解包导出后才会还原文件和目录，原包继续保留。
- **临时数据**　CLI 发送标准输入前会先暂存内容。Android 在私有缓存中保存选择项的名称和占位文件。单文件发送会缓存所选文件，批量发送按需读取，文档提供者无法报告长度时可能临时缓存当前文件。Android 解包导出时会先在应用缓存还原内容，再写入授权目录。接收和导出时均可能写入临时数据，异常退出可能留下未清理的内容。
- **设置和授权**：配置、信任记录及默认位置保留在设备上，直到你修改或清除相应数据。Android 的持久化目录授权由系统保管。卸载或重置后的残留、备份和同步副本取决于相应平台，不能承诺安全擦除。
- **设备与配对记录**　签名私钥随本地身份数据保存。应用保留配对记录直到你移除联系人或清除对应数据。升级后旧版联系人保留备注，标为旧版，需重新配对。移除联系人只撤销本机信任，对端仍保有自己的记录。重装后即使 ID 一致，丢失密钥也需重新配对。
- **日志和当前任务**　发送失败后，图形客户端会暂时保留已选项目及其读取授权供重试，用户可以清空选择。GUI 诊断日志保存在进程内存中，最多保留最近 500 条，退出进程后不再由该内存缓冲保存。当前任务状态主要保存在内存中。CLI 输出、终端历史、你保存的日志以及操作系统生成的诊断文件，由你和相应系统管理。
- **联系记录**：我们仅在回复问题、处理请求及满足适用法律要求所必需的期间保留你主动提交的联系记录。你可以通过下方邮箱询问或请求删除。第三方信令服务的记录不由我们控制。

### 5. 安全措施及其边界

信令使用 WSS。默认校验 HTTPS 证书，并验证内置服务的签名。自建服务也可采用独立核实的 TLS 公钥指纹。双方通过传输码或已保存的配对关系认证，使用 QUIC 加密传输。
应用使用 SHA-256 检查传输完整性。这些措施保护传输过程，不能阻止已获授权的接收方使用收到的内容。
“私有收件箱”指应用的数据目录，并不表示文件经过应用额外的静态加密。
本地文件、缓存和设置依赖操作系统的权限和设备安全措施；请保护设备和传输码。

### 6. 权限、剪贴板和通知

系统分享只会把内容加入待发送列表，需用户确认发送。Android 将分享的文字和网址暂存为私有缓存中的文本文件。Windows 使用系统的文件访问列表在进程间交接授权，取回后移除临时记录。进程异常退出时，未取回的记录会在后续检查时按时限清理。

Windows 版本以桌面程序运行；其网络及文件访问能力用于应用通信和你发起的文件操作。
桌面 GUI 使用系统文件选择器；应用读写你选择的文件、导出位置及自身应用数据。
点击复制时，应用会把所选传输码、设备 ID、地址等内容写入系统剪贴板，不会持续读取剪贴板。剪贴板历史或跨设备同步由系统设置控制。

Android 使用系统 Storage Access Framework 授权读取选定文件和文件夹、写入选定目录，不申请全盘文件访问权限。
在 Android 17 及以上，首次发起发送或接收时，应用会请求本地网络访问权限，用于和局域网内的另一台设备直连。拒绝后仍可尝试通过可达的公网 IPv6 地址传输。可在系统设置中更改权限。
Android 在传输期间使用数据同步前台服务。允许通知后，可在通知栏查看方向、进度和速度并取消传输。在后台完成并校验成功时，应用还会发出完成通知。通知不显示 IP 地址、传输码或文件名。系统省电策略可能中断后台传输。
选择默认导出目录会保存目录授权；在应用内清除默认目录仅停止使用该默认位置，
不等于撤销系统保存的授权。需要彻底清除时，可使用系统提供的授权管理或清除应用数据功能，并先导出重要文件。
应用不要求通讯录、麦克风、摄像头或精确位置权限来传输文件。

### 7. 你的选择和请求

你可以不选择文件或不开始传输，取消正在进行的任务，修改网络和日志设置，另存或删除收件箱文件，
以及在系统设置中管理应用权限或清除数据。取消传输不会撤回已经发送的数据；
删除收件箱条目不会删除已经导出的副本。原始发送文件、导出副本、系统备份和接收方副本需分别管理。
卸载或清除应用数据前，请先导出你需要保留的收件。

如需查询、更正或请求删除我们持有的联系记录，或行使你所在地适用的其他隐私权利，
请发送邮件至 [feel2027@outlook.com](mailto:feel2027@outlook.com)。我们会根据请求及适用要求处理，
并在必要时核对请求来源。我们不能远程读取或删除仅保存在你的设备、对端设备或独立第三方服务上的数据。
请不要在公开 GitHub Issue 中发布私人文件、完整传输码或未脱敏日志。

### 8. 未成年人和政策更新

应用是通用文件传输工具，没有面向儿童的账户或画像功能。未成年人应在适用法律和监护人指导下使用，
不要分享没有权限披露的个人信息。监护人如担心儿童已向我们提交信息，可通过上述邮箱联系。
功能或数据处理方式变化时，我们会更新本页面及日期；需要额外告知或同意时，将按适用要求处理。

## English

Last updated January 2, 2027.

This policy covers HermodTransfer, published by FeelLiao (Microsoft Store ID:
`9PMPWN3HMR3M`), and the same project's Hermod desktop, Android and command-line
clients. “App” means these clients; “we” means the publisher FeelLiao.
Privacy contact: [feel2027@outlook.com](mailto:feel2027@outlook.com).

### 1. How the app works

The app uses a transfer code or a pairing selected by both devices to establish an encrypted IPv4 LAN or IPv6 peer-to-peer connection
for a file you select or text you enter. A signaling server helps pair devices and
exchange connection information. File contents travel directly between the devices,
not through the signaling server. No app account is required. We have not integrated
advertising, behavioral analytics, or automatic uploads of logs, files or crash reports
to the developer. This does not mean that the app processes no personal information:
selected content, filenames and network addresses can themselves be personal information.

### 2. Data processed and purposes

- **Content sent or received:** the app reads selected files, entered text or CLI standard input, and processes filenames, sizes, content types and SHA-256 digests to transfer, show progress, verify integrity and save data. The recipient receives the content and file metadata needed for the transfer.
- **Connection data:** local and peer IP addresses, ports, transfer codes, pairing channel numbers, protocol choices and handshake data are processed to find a peer, verify possession of the same code and connect. Peers learn network addresses needed for direct communication. A transfer code does not verify a person's real-world identity.
- **Device ID** — The app reads the publisher-scoped WinRT identifier on Windows, `ANDROID_ID` on Android or `machine-id` on Linux. It combines this with the platform and Hermod scope to derive a 32-character hexadecimal ID. The original value stays local. The derived ID appears in the app and is used for pairing and paired transfers. It may link the same device across reinstalls or servers. Ordinary code transfers remain available if the platform ID is unavailable.
- **Pairing data** — The app stores a signing private key, paired device IDs and public keys, pairing secrets and local remarks. The peers derive a routing tag from their pairing secret and their public keys in sender–receiver order. The server uses the tag to match a send and a receive. A device ID or tag alone cannot authenticate a peer. Hiding an ID or address only changes the display.
- **Local preferences and permissions:** depending on platform, the app stores language, theme, network tuning, log level, trusted server and fingerprint, and an export path or authorized Android URI.
- **Local diagnostics** — The GUI records transfer stages, sizes, latency and error categories. It filters fields such as addresses, paths, filenames and transfer codes before storing log entries in memory. The separate copy action on a failed transfer includes only available app version, stage, IP version, retry count and error code. CLI output may include addresses, channel numbers or paths. Review it before sharing. The app does not automatically upload logs.
- **Feedback you send:** if you contact us by email or GitHub, we receive your email address or GitHub account and the description and attachments you provide, to respond, troubleshoot and handle privacy requests. Please provide only information needed to address the issue.

### 3. Signaling servers and other recipients

The default signaling address in 0.6.0 is `wss://oracle.feelt.dpdns.org:443`.
A third party operates the service independently of the app publisher. The signaling
service and any reverse proxy terminating TLS, such as Cloudflare when enabled, can see
the source addresses they receive, request times, channel numbers and outer signaling messages.
For paired transfers they can also see derived device IDs, signing public keys, transfer
direction, routing tags, task identifiers and waiting renewals. This may link the peers
and repeated activity. While waiting, clients renew their requests and may register
again after disconnection. A receive request covers one transfer and can be cancelled.
The devices encrypt endpoint details and file offers (name, type and size) end to end.
The service and proxy do not need pairing secrets, private keys, password words from
the transfer code, plaintext files or message text. We cannot confirm third-party
logging, retention periods or hosting locations and cannot promise zero logging
or immediate deletion. You can choose a compatible service in Settings and review
its privacy practices. Connection checks and fingerprint requests also expose the
source address to the service.

Content goes to a peer that connects with the complete code or to the authenticated
paired device you selected. Share the code only with your intended recipient. Recipients may keep or
forward received content; the app cannot remotely recall or delete their copies.
Connection data may reach the country or region hosting the signaling server, and
files reach the recipient's location. The app does not restrict their geographic locations.

Cloud drives or document providers selected through the system picker, and cloud-synced
export folders, may process the corresponding files. Microsoft Store, operating systems,
system file pickers, clipboard and backup services may separately process runtime,
diagnostic or synchronized data under their own settings and policies; this is distinct
from an app upload of files to the developer. Email providers process support mail.
Visiting the project or policy on GitHub, or submitting an issue there, is subject to
the [GitHub Privacy Statement](https://docs.github.com/en/site-policy/privacy-policies/github-general-privacy-statement).

### 4. Storage and retention

- **Verified receipts:** the GUI keeps received files and their names, sizes and digests in the device's private app inbox until you delete them or clear the corresponding app data. Exporting, or an export failure, does not automatically remove the inbox copy. CLI downloads are saved to your chosen destination and managed by you.
- **Folders and archives** include readable hidden files under the selected folders. The receiver saves the archive and extracts its contents only on request. Export keeps the original archive.
- **Temporary data** includes staged CLI standard input, temporary downloads and export files. Android keeps selection names and placeholders in private cache. It stages a single file before sending and reads batch members on demand, temporarily caching a member if its length is unavailable. When extracting on Android, the app restores the folder in private cache before copying it to the authorized destination. An interrupted process may leave temporary data behind.
- **Settings and authorizations:** configuration, trust records and destinations remain until changed or cleared. Android keeps persistent folder permissions in the system. Residual files, backups or synchronized copies after uninstall/reset depend on the platform; secure erasure is not promised.
- **Devices and pairings** — The signing private key is kept with local identity data. Pairings remain until you remove the contact or clear the corresponding data. Upgrading preserves old contact remarks as legacy entries that require re-pairing. Removing a contact revokes local trust only. The other device retains its records. If keys are lost after a reinstall, you must pair again even if the ID is unchanged.
- **Logs and current tasks** — After a failed send, the GUI retains the selection and access grants for retry until cleared or released. GUI diagnostic logs use an in-memory buffer of up to 500 recent entries, which is no longer retained by that buffer after process exit. Current task state is mainly held in memory. CLI output, terminal history, saved logs and OS-generated diagnostics are managed by you and the relevant systems.
- **Contact records:** we retain correspondence you submit only as long as needed to answer questions, handle requests and meet applicable legal requirements. You can inquire or request deletion using the contact below. Third-party signaling records are outside our control.

System shares add items to a draft that requires confirmation. Android stages shared text and URLs in private cache. Windows uses temporary file access list entries to hand off grants between instances and removes them after retrieval. A later check clears expired entries left by an interrupted process.

### 5. Security and its limits

Signaling uses WSS. By default, clients verify the HTTPS certificate and the built-in service's signature. A self-hosted server can also use an independently verified TLS public key fingerprint. Peers authenticate with a transfer code or a saved pairing and transfer data over QUIC.
SHA-256 verifies transfer integrity. These measures protect transfers, but do not
prevent an authorized recipient from using received content. A “private inbox” is
an app data directory, not additional app-level encryption at rest. Local files,
cache and settings rely on operating-system permissions and device security.
Protect your device and transfer codes.

### 6. Permissions, clipboard and notifications

On Windows, the app runs as a desktop program. Its network and file access capabilities
support app communications and the file operations you initiate.
Desktop GUI operations use native pickers and access your selected files, export
locations and the app's own data. Copy actions write the selected code, ID, address or other value to the system
clipboard; the app does not continuously read it. Clipboard history and cross-device
sync are controlled by the system.

On Android 17 and later, Hermod requests local network access when you first start
sending or receiving. This allows a direct connection to a peer on the LAN. If you
decline, Hermod can still try a reachable public IPv6 address. You can change this
permission in system settings.

Android uses the Storage Access Framework to access selected documents and folders,
without requesting all-files access. During transfers Android uses a data-sync foreground service. With notification permission, you can see the direction, progress and speed and cancel the task. A separate notification reports verified transfers that finish in the background. Notifications omit IP addresses, transfer codes and file names. System power restrictions may interrupt transfers. Choosing
a default export folder saves a folder authorization. Clearing the default in the
app stops using that destination but does not revoke the system's persisted grant.
Use available system permission controls or clear app data to remove it, exporting
important files first. File transfers do not require contacts, microphone, camera
or precise-location permissions.

### 7. Your choices and requests

You can refrain from selecting content or starting a transfer, cancel a task,
change network/log settings, export or delete inbox items, and manage permissions
or clear data through the operating system. Cancellation does not recall data
already sent. Deleting an inbox item does not delete exported copies. Original
source files, exports, backups and recipient copies must be managed separately.
Export important receipts before uninstalling or clearing app data.

To ask about, correct or request deletion of contact records we hold, or exercise
other privacy rights available in your location, email
[feel2027@outlook.com](mailto:feel2027@outlook.com). We will handle the request under
applicable requirements and verify its source when necessary. We cannot remotely
read or erase data held only on your device, a peer's device or an independent
third-party service. Do not post private files, complete transfer codes or
unredacted logs in public GitHub issues.

### 8. Minors and changes

The app is a general-purpose transfer tool, without child-specific accounts or
profiling features. Minors should use it under applicable laws and parental guidance
and avoid sharing personal information they are not authorized to disclose.
Guardians concerned about information a child submitted to us can contact the email
above. We will update this page and its date when features or data practices change,
and provide additional notice or obtain consent where required.
