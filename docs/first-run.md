# First run

[中文](#中文) · [Try in browser](https://unrattle.pages.dev/playground/) · [Stable downloads](https://github.com/wnzai/unrattle/releases/latest)

Choose an example, convert it and download the Cargo ZIP. The browser checks syntax only. Use Cargo locally to build it. Save the source ZIP before refreshing an older tab.

**CLI · Mac arm64 / Linux x64 tar.gz · Windows x64 ZIP**

Compare the download with the same release’s SHA256SUMS.txt before opening. A match checks file integrity only. macOS builds lack Apple notarization. Windows builds lack Authenticode signatures. Gatekeeper, Smart App Control or admin policy may block launch. Keep protections enabled. If blocked, use the browser link above or ask your administrator.

Use `unrattle new hello` then `unrattle hello --out hello-rs --run` in an empty folder with Rust 1.88+ and Cargo. Expect `total area 19`. Only run trusted code. For unknown input, omit `--run`, read MIGRATION.md and inspect the generated code. Strict mode stops on unsupported constructs. Conversion does not verify proofs.

## 中文

[免安装体验](https://unrattle.pages.dev/playground/) · [正式版下载](https://github.com/wnzai/unrattle/releases/latest)

选择示例，转换后下载 Cargo ZIP。网页只检查语法，编译要用本地 Cargo。旧标签页更新前先另存源码。

**CLI · Mac arm64 / Linux x64 tar.gz · Windows x64 ZIP**

打开前对照同版本 SHA256SUMS.txt 核对文件。校验一致只能说明文件匹配，不能证明发布者身份。macOS 未经 Apple 公证，Windows 无 Authenticode 签名。系统或公司策略可能阻止启动，请保留安全防护，改用网页体验或联系管理员。

在空目录运行 `unrattle new hello`，再执行 `unrattle hello --out hello-rs --run`，预期看到 `total area 19`。需要 Rust 1.88+ 和 Cargo。陌生代码不要加 `--run`，先读 MIGRATION.md 并检查输出。默认严格模式会阻止不支持的结构，转换不等于验证证明。

## SHA-256

Replace FILE with the downloaded file path / 将 FILE 替换为下载文件路径。

```powershell
Get-FileHash -Algorithm SHA256 -LiteralPath "FILE"
```

```sh
shasum -a 256 "FILE"  # macOS
sha256sum "FILE"     # Linux
```

## Local test / 本地自测

From a source checkout with Python 3 and the installed CLI on PATH plus Cargo. Run from the repository root. Look for PASS.

在源码仓库根目录运行，需 Python 3、已加入 PATH 的命令行工具 和 Cargo。看到 PASS 即通过。

```sh
python3 scripts/first-run.py
```

```powershell
py -3 scripts/first-run.py
```

[Apple Gatekeeper](https://support.apple.com/102445) · [Windows Smart App Control](https://support.microsoft.com/en-gb/windows/security/threat-malware-protection/smart-app-control-frequently-asked-questions) · [All projects](https://github.com/wnzai)
