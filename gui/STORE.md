# HermodTransfer · Windows 商店发布

沿用已上架产品 `FeelLiao.HermodTransfer`（发布者 FeelLiao，Store ID `9PMPWN3HMR3M`）。商店包使用 AppContainer，依赖 WebView2。请在实际安装环境测试启动、文件选择、网络收发和升级，不能用独立 EXE 的测试代替。

## 发布前

1. 同步根工作区、GUI、Android 插件、Tauri 配置、前端版本号和两个 Cargo 锁文件。`X.Y.Z` 对应商店版本 `(X+1).Y.Z.0`，例如 `0.5.3` 对应 `1.5.3.0`。新包须高于商店已有版本，仅改变标签名不会升级包版本。
2. 在 GitHub Actions 手动运行 [Build and release](../.github/workflows/build-release.yml)，验证 x64、ARM64 和双架构 MSIXBundle。手动运行、普通分支推送和 PR 不会发布。
3. 核对仓库 Secrets：`AZURE_AD_TENANT_ID`、`AZURE_AD_APPLICATION_CLIENT_ID`、`AZURE_AD_APPLICATION_SECRET`、`SELLER_ID`、`MS_STORE_APP_ID`。不要把值写入仓库。确认密钥和服务主体授权有效，Partner Center 没有待处理的提交。
4. 在确认过的提交上创建并推送 `v*` 标签。检查和打包通过、GitHub Release 成功后，工作流自动提交 Windows 更新。商店包只作为 Actions 产物，不附加到 GitHub Release。已有草稿不会被自动删除。提交成功不代表审核通过，最终状态以 Partner Center 为准。

## Android 与 Linux 发布附件

版本标签触发 Android ARM64 发布签名、16 KB 对齐验证和 Linux 双架构构建。Android 使用原有 `ANDROID_KEYSTORE_BASE64`、`ANDROID_KEYSTORE_PASSWORD`、`ANDROID_KEY_ALIAS`、`ANDROID_KEY_PASSWORD`，也兼容 `TAURI_ANDROID_KEYSTORE_FILE` 及对应的密码、别名变量。保持签名密钥一致；缺少签名时不发布。普通构建只生成未签名的 Android 检查包。

## 本地验证

Windows SDK、Visual Studio C++、Rust stable、Node 24、pnpm 12、Python 3、PowerShell 7。在仓库根目录执行：

```powershell
pnpm --dir gui install --frozen-lockfile
./gui/scripts/Build-Msix.ps1 -Architecture x64
python gui/scripts/verify-msix.py store-output/hermod-windows-x64.msix x64
python -m unittest discover -s gui/scripts -p 'test_*.py'
```

`arm64` 使用原生 ARM64 runner 构建。`-Preview` 使用独立测试身份，不可提交到商店。产物未本地签名；如需侧载测试，请单独签署测试副本。
