import { FIRST } from './playground/messages.js';
import { languageMenu } from './language.js';
import './stage.js';

const translations = {
  "zh-CN": {
    "skip": "跳到正文",
    "title": "在线试用",
    "whyNav": "优势",
    "example": "示例",
    "modes": "模式",
    "install": "安装",
    "results": "上游实测",
    "limits": "限制",
    "starLabel": "Star",
    "eyebrow": "v0.6.31 · 纯 Rust &amp; WASM · MIT",
    "heroIntro": "将符合子集的 <code>#![dialect(Rust)]</code> 源码在本地（WASM 或 CLI）转为可移植 Cargo 工程，便于在 macOS、Linux、Windows 与 ARM64 上构建。",
    "heroLimits": "<strong>仅语法转换 ≠ 编译或证明通过。</strong>需用 <code>cargo</code> 编译验证；证明、<code>.antt</code>、<code>unsafe</code> 与 <code>&amp;pin</code> 按 <code>file:line</code> 阻断。<a href=\"#limits\">详细限制 →</a>",
    "winTitle": "真实上游程序",
    "hudExact": "语法已转换",
    "winOpen": "在 Playground 查看 →",
    "copyCmd": "复制",
    "cli": "安装 CLI",
    "seeBench": "查看实测数据",
    "getApkLink": "Android APK ↗",
    "bFirst": "官方 <code>first_programs</code> 经 CLI <code>cargo run</code> 实测逐字节一致",
    "bUpstream": "上游可运行程序 · <code>0</code> 编译失败 / <code>0</code> 输出偏差",
    "bParity": "WASM/CLI 逐字节一致回归（71 组输入）",
    "bPin": "证明与 <code>unsafe</code> 精确到行号，绝不静默丢弃",
    "bLocal": "上传 · 310 KB gzip 纯本地 WebAssembly",
    "whyTitle": "为什么用 UnRattle",
    "whyLead": "官方 <code>anthropics/rattle</code> 仅面向 <code>x86_64-linux</code> 与 Bazel，社区多平台移植（如 PR #1704 的 Windows/ARM64/macOS 方案）也明确注明 OS 运行时层未经完整证明。针对符合子集的 <code>#![dialect(Rust)]</code> 代码，UnRattle 提供本地转出标准 Rust Cargo 工程的出口，并用 <code>file:line</code> 阻断报告避免静默降级。",
    "cmpCap": "核心能力",
    "cmpRattle": "Rattle / Bazel（x86_64-linux）",
    "cmpManual": "人工逐行重写",
    "cmpUnrattle": "UnRattle（浏览器 WASM + CLI + Android）",
    "cmpPlatform": "目标平台",
    "cmpPlatformR": "官方仅 <code>x86_64-linux</code>（社区移植未完整证明）",
    "cmpPlatformM": "任意 Rust 目标平台",
    "cmpPlatformU": "标准 Cargo 工程，可用 cargo 构建 macOS / Linux / Windows / ARM64",
    "cmpTry": "零安装浏览器检查",
    "cmpTryR": "需配置 Bazel 与 Rattle 环境",
    "cmpTryM": "无",
    "cmpTryU": "本地 WebAssembly（310 KB gzip，0 上传）",
    "cmpSpeed": "转换吞吐",
    "cmpSpeedR": "不适用",
    "cmpSpeedM": "数小时至数天人工改写",
    "cmpSpeedU": "690 个 crate（76,595 行）仅 3.92 s（CLI）",
    "cmpVerified": "CLI 编译与输出实测",
    "cmpVerifiedR": "仅限 Rattle 工具链",
    "cmpVerifiedM": "需手动编写回归测试",
    "cmpVerifiedU": "26/26 官方 <code>first_programs</code> · 84/97 上游 · 0 失败",
    "cmpBlockers": "证明与 unsafe 处理",
    "cmpBlockersR": "在 Rattle 内验证（Linux x86_64）",
    "cmpBlockersM": "人工排查易遗漏",
    "cmpBlockersU": "精确到 <code>file:line</code> 阻断，绝不静默丢弃证明",
    "cmpOffline": "体积与离线能力",
    "cmpOfflineR": "Bazel + 完整 Rattle 仓库 + 构建缓存",
    "cmpOfflineM": "本地编辑器",
    "cmpOfflineU": "310 KB WASM · 856–980 KB CLI · 514 KB APK（离线）",
    "before": "真实示例转换前后",
    "fixture": "输入来自 <code>tests/fixtures/contracts.rt</code>。下方只列出检查模式下首个函数的实际输出，完整文件见<a href=\"demo/\">离线演示</a>。",
    "input": "Rattle 输入",
    "generated": "生成的 Rust",
    "excerpt": "报告节选",
    "refused": "严格模式会拒绝此文件，逐项报告无法保留的 <code>requires</code> 和 <code>ensures</code> 契约，不写入文件。",
    "three": "三种模式",
    "strict": "严格",
    "default": "默认",
    "strictText": "全部输入均可转换时才写出 Cargo 项目和 <code>MIGRATION.md</code>。遇到阻断项时向 stderr 输出报告，返回非零状态码，不写入文件。",
    "checked": "检查",
    "checkedText": "在严格模式的基础上，将支持的无符号整数相等契约转换为运行时断言。仅实际调用时检查，发布构建中仍生效。",
    "auditLabel": "审计",
    "auditText": "仅按严格模式的规则生成 <code>MIGRATION.md</code>，包括阻断项。审计完成即返回 <code>0</code>。",
    "start": "安装与试用",
    "need": "编译并验证生成的项目需要 <code>cargo</code>（Rust 1.88 或更高版本）。",
    "installPath": "默认安装到 <code>~/.local/bin</code>。请运行 <code>export PATH=\"$HOME/.local/bin:$PATH\"</code>（写入 <code>~/.zshrc</code> 或 <code>~/.bashrc</code> 等 shell 配置文件可长期生效）。",
    "version": "只检查或运行可信代码。Cargo 离线运行，没有沙箱隔离。",
    "sourceBuild": "从源码构建",
    "vendor": "需要 Rust 1.88 或更高版本。仓库包含依赖，可离线构建。",
    "archives": "发布包",
    "release": "Linux x86_64（980 KB）、macOS arm64（856 KB）和 Windows x86_64（899 KB）压缩包与 <code>.sha256</code> 校验文件均发布于 <a href=\"https://github.com/wnzai/unrattle/releases\">GitHub Releases</a>。在 Linux 或 macOS 仓库目录中运行：",
    "windows": "Windows 安装步骤与 SHA-256 校验方法见<a href=\"https://github.com/wnzai/unrattle/blob/main/docs/installation.md\">安装指南</a>。",
    "corpusSummary": "在全部 97 个带 <code>expected.txt</code> 和 <code>src/</code> 的上游可运行程序中，<strong>84/97</strong> 成功转换、经 <code>cargo</code> 编译且输出逐字节一致，0 编译失败、0 结果偏差（含 26/26 <code>first_programs</code>；Apple M5 扫描转换 690 个 crate / 76,595 行耗时 3.92 s）；其余 13 个含形式化证明、<code>unsafe</code> 或 Rattle 专属语义，均按文件与行号主动阻断。",
    "measure": "实测于 <code>anthropics/rattle@3237c14</code>。用 <code>sh scripts/measure-upstream.sh</code> 复现，详见<a href=\"https://github.com/wnzai/unrattle#upstream-measurements\">上游实测</a>。",
    "corpus": "上游可运行程序（97 个）",
    "result": "结果",
    "equal": "直接转为标准 Rust、顺利构建且输出与上游 <code>expected.txt</code> 逐字节一致",
    "denied": "含形式化证明、<code>unsafe</code> 或 Rattle 专属语义；主动按文件、行号与原因精准拦截（不写出文件）",
    "fail": "转换成功但编译失败",
    "different": "输出存在偏差",
    "manual": "需要手动迁移的部分",
    "proofText": "<strong>证明不会继承。</strong> 生成的 Rust 不具备 Rattle 的形式化保证。检查模式只将一种特定契约转为运行时断言，仅覆盖实际执行的调用。",
    "antt": "<strong>AnTT 文件和复杂证明需要手动迁移。</strong> 工具仅报告文件、行号与原因。",
    "unsafe": "幽灵语法、<code>#[total]</code> 等验证属性、unsafe 代码、<code>&amp;pin</code> 引用和不符合条件的 <code>main</code> 数字退出码也会附带恢复建议精确报告，不静默丢弃。",
    "subset": "仅支持 Rust 方言的子集。每个独立或 crate 根 <code>.rt</code> 文件都必须声明 <code>#![dialect(Rust)]</code>。",
    "syntax": "只检查输出语法。请在目标平台构建、测试，并核对依赖、宏、模块解析和标准库差异。",
    "matrix": "支持矩阵",
    "guide": "迁移指南",
    "license": "UnRattle 采用 MIT 许可证，上游测试样例沿用 Apache-2.0。独立开源项目，与 Anthropic 无隶属或背书关系。",
    "repo": "GitHub 源码"
  },
  "zh-TW": {
    "skip": "跳到正文",
    "title": "線上試用",
    "whyNav": "優勢",
    "example": "範例",
    "modes": "模式",
    "install": "安裝",
    "results": "上游實測",
    "limits": "限制",
    "starLabel": "Star",
    "eyebrow": "v0.6.31 · 純 Rust &amp; WASM · MIT",
    "heroIntro": "在瀏覽器 WASM 或離線 CLI 本機將符合子集的 <code>#![dialect(Rust)]</code> 原始碼轉為可移植 Cargo 專案，支援 macOS、Linux、Windows 與 ARM64 建置。",
    "heroLimits": "<strong>僅語法轉換 ≠ 編譯或證明通過。</strong>需以 <code>cargo</code> 編譯驗證；證明、<code>.antt</code>、<code>unsafe</code> 與 <code>&amp;pin</code> 按 <code>file:line</code> 阻斷。<a href=\"#limits\">詳細限制 →</a>",
    "winTitle": "真實上游程式",
    "hudExact": "語法已轉換",
    "winOpen": "在 Playground 檢視 →",
    "copyCmd": "複製",
    "cli": "安裝 CLI",
    "seeBench": "檢視實測數據",
    "getApkLink": "Android APK ↗",
    "bFirst": "官方 <code>first_programs</code> 經 CLI <code>cargo run</code> 實測逐位元組一致",
    "bUpstream": "上游可執行程式 · <code>0</code> 編譯失敗 / <code>0</code> 輸出偏差",
    "bParity": "WASM/CLI 逐位元組一致回歸（71 組輸入）",
    "bPin": "證明與 <code>unsafe</code> 精確到行號，絕不靜默丟棄",
    "bLocal": "上傳 · 310 KB gzip 純本機 WebAssembly",
    "whyTitle": "為什麼選擇 UnRattle",
    "whyLead": "官方 <code>anthropics/rattle</code> 僅面向 <code>x86_64-linux</code> 與 Bazel，社群多平台移植（如 PR #1704 的 Windows/ARM64/macOS 方案）亦註明 OS 執行層未經完整證明。針對符合子集的 <code>#![dialect(Rust)]</code> 程式碼，UnRattle 提供本機轉出標準 Rust Cargo 專案的出口，並以 <code>file:line</code> 阻斷報告避免靜默降級。",
    "cmpCap": "核心能力",
    "cmpRattle": "Rattle / Bazel（x86_64-linux）",
    "cmpManual": "人工逐行重寫",
    "cmpUnrattle": "UnRattle（瀏覽器 WASM + CLI + Android）",
    "cmpPlatform": "目標平台",
    "cmpPlatformR": "官方僅 <code>x86_64-linux</code>（社群移植未完整證明）",
    "cmpPlatformM": "任意 Rust 目標平台",
    "cmpPlatformU": "標準 Cargo 專案，可用 cargo 建置 macOS / Linux / Windows / ARM64",
    "cmpTry": "免安裝瀏覽器檢查",
    "cmpTryR": "需設定 Bazel 與 Rattle 環境",
    "cmpTryM": "無",
    "cmpTryU": "本機 WebAssembly（310 KB gzip，0 上傳）",
    "cmpSpeed": "轉換吞吐",
    "cmpSpeedR": "不適用",
    "cmpSpeedM": "數小時至數天人工改寫",
    "cmpSpeedU": "690 個 crate（76,595 行）僅 3.92 s（CLI）",
    "cmpVerified": "CLI 編譯與輸出實測",
    "cmpVerifiedR": "僅限 Rattle 工具鏈",
    "cmpVerifiedM": "需手動撰寫回歸測試",
    "cmpVerifiedU": "26/26 官方 <code>first_programs</code> · 84/97 上游 · 0 失敗",
    "cmpBlockers": "證明與 unsafe 處理",
    "cmpBlockersR": "在 Rattle 內驗證（Linux x86_64）",
    "cmpBlockersM": "人工排查易遺漏",
    "cmpBlockersU": "精確到 <code>file:line</code> 阻斷，絕不靜默丟棄證明",
    "cmpOffline": "體積與離線能力",
    "cmpOfflineR": "Bazel + 完整 Rattle 儲存庫 + 建置快取",
    "cmpOfflineM": "本機編輯器",
    "cmpOfflineU": "310 KB WASM · 856–980 KB CLI · 514 KB APK（離線）",
    "before": "真實範例轉換前後",
    "fixture": "輸入來自 <code>tests/fixtures/contracts.rt</code>。下方只列出檢查模式下首個函式的實際輸出，完整檔案見<a href=\"demo/\">離線示範</a>。",
    "input": "Rattle 輸入",
    "generated": "產生的 Rust",
    "excerpt": "報告節選",
    "refused": "嚴格模式會拒絕此檔案，逐項報告無法保留的 <code>requires</code> 和 <code>ensures</code> 契約，不寫入檔案。",
    "three": "三種模式",
    "strict": "嚴格",
    "default": "預設",
    "strictText": "全部輸入均可轉換時才寫出 Cargo 專案和 <code>MIGRATION.md</code>。遇到阻斷項時向 stderr 輸出報告，回傳非零狀態碼，不寫入檔案。",
    "checked": "檢查",
    "checkedText": "在嚴格模式的基礎上，將支援的無符號整數相等契約轉換為執行時斷言。僅實際呼叫時檢查，釋出建置中仍生效。",
    "auditLabel": "審計",
    "auditText": "僅按嚴格模式的規則產生 <code>MIGRATION.md</code>，包括阻斷項。審計完成即回傳 <code>0</code>。",
    "start": "安裝與試用",
    "need": "編譯並驗證產生的專案需要 <code>cargo</code>（Rust 1.88 或更新版本）。",
    "installPath": "預設安裝到 <code>~/.local/bin</code>。請執行 <code>export PATH=\"$HOME/.local/bin:$PATH\"</code>（寫入 <code>~/.zshrc</code> 或 <code>~/.bashrc</code> 等 shell 設定檔可長期生效）。",
    "version": "只檢查或執行可信的程式碼。Cargo 離線執行，沒有沙箱隔離。",
    "sourceBuild": "從原始碼建置",
    "vendor": "需要 Rust 1.88 或更高版本。儲存庫包含依賴，可離線建置。",
    "archives": "發行封存檔",
    "release": "Linux x86_64（980 KB）、macOS arm64（856 KB）與 Windows x86_64（899 KB）壓縮檔與 <code>.sha256</code> 校驗檔均發佈於 <a href=\"https://github.com/wnzai/unrattle/releases\">GitHub Releases</a>。在 Linux 或 macOS 儲存庫目錄中執行：",
    "windows": "Windows 安裝步驟與 SHA-256 驗證方法見<a href=\"https://github.com/wnzai/unrattle/blob/main/docs/installation.md\">安裝指南</a>。",
    "corpusSummary": "在全部 97 個附 <code>expected.txt</code> 與 <code>src/</code> 的上游可執行程式中，<strong>84/97</strong> 成功轉換、經 <code>cargo</code> 編譯且輸出逐位元組一致，0 編譯失敗、0 結果偏差（含 26/26 <code>first_programs</code>；Apple M5 轉換 690 個 crate / 76,595 行耗時 3.92 s）；其餘 13 個含形式化證明、<code>unsafe</code> 或 Rattle 專屬語意，均按檔案與行號主動阻斷。",
    "measure": "實測於 <code>anthropics/rattle@3237c14</code>。用 <code>sh scripts/measure-upstream.sh</code> 重現，詳見<a href=\"https://github.com/wnzai/unrattle#upstream-measurements\">上游實測</a>。",
    "corpus": "上游可執行程式（97 個）",
    "result": "結果",
    "equal": "直接轉為標準 Rust、順利建置且輸出與上游 <code>expected.txt</code> 逐位元組一致",
    "denied": "含形式化證明、<code>unsafe</code> 或 Rattle 專屬語意；主動按檔案、行號與原因精準攔截（不寫出檔案）",
    "fail": "轉換成功但編譯失敗",
    "different": "輸出存在偏差",
    "manual": "需要手動遷移的部分",
    "proofText": "<strong>證明不會繼承。</strong> 產生的 Rust 不具備 Rattle 的形式化保證。檢查模式只將一種特定契約轉為執行時斷言，僅涵蓋實際執行的呼叫。",
    "antt": "<strong>AnTT 檔案和複雜證明需要手動遷移。</strong> 工具僅報告檔案、行號與原因。",
    "unsafe": "幽靈語法、<code>#[total]</code> 等驗證屬性、unsafe 程式碼、<code>&amp;pin</code> 參考和不符合條件的 <code>main</code> 數字退出碼也會附帶恢復建議精確報告，不靜默丟棄。",
    "subset": "僅支援 Rust 方言的子集。每個獨立或 crate 根 <code>.rt</code> 檔案都必須宣告 <code>#![dialect(Rust)]</code>。",
    "syntax": "只檢查輸出語法。請在目標平臺建置、測試，並核對依賴、巨集、模組解析和標準函式庫差異。",
    "matrix": "支援矩陣",
    "guide": "遷移指南",
    "license": "UnRattle 採用 MIT 授權條款，上游測試樣例沿用 Apache-2.0。獨立開源專案，與 Anthropic 無隸屬或背書關係。",
    "repo": "GitHub 原始碼"
  },
  "ja": {
    "skip": "本文へ",
    "title": "ブラウザーで試す",
    "whyNav": "特長",
    "example": "例",
    "modes": "モード",
    "install": "インストール",
    "results": "測定結果",
    "limits": "制限",
    "starLabel": "Star",
    "eyebrow": "v0.6.31 · 純 Rust &amp; WASM · MIT",
    "heroIntro": "対象内の <code>#![dialect(Rust)]</code> コードをローカル（WASM / CLI）で標準 Cargo プロジェクトへ変換し、macOS・Linux・Windows・ARM64 で利用可能に。",
    "heroLimits": "<strong>構文変換のみ ≠ ビルド・証明通過。</strong><code>cargo</code> で検証が必要。証明・<code>.antt</code>・<code>unsafe</code>・<code>&amp;pin</code> は <code>file:line</code> で拒否。<a href=\"#limits\">制限の詳細 →</a>",
    "winTitle": "実際の上流プログラム",
    "hudExact": "構文変換済",
    "winOpen": "Playground で確認 →",
    "copyCmd": "コピー",
    "cli": "CLI を導入",
    "seeBench": "測定結果を見る",
    "getApkLink": "Android APK ↗",
    "bFirst": "公式 <code>first_programs</code> が CLI <code>cargo run</code> でバイト単位一致",
    "bUpstream": "上流実行可能プログラム · ビルド失敗 <code>0</code> / 出力不一致 <code>0</code>",
    "bParity": "WASM/CLI バイト単位一致回帰（71 入力）",
    "bPin": "証明と <code>unsafe</code> は行番号で特定・黙って破棄しない",
    "bLocal": "アップロード · 310 KB gzip ローカル WebAssembly",
    "whyTitle": "なぜ UnRattle なのか",
    "whyLead": "公式 <code>anthropics/rattle</code> は <code>x86_64-linux</code> と Bazel 向けで、PR #1704 などのマルチプラットフォーム移植でも OS 実行層の未証明境界が明記されています。対象内の <code>#![dialect(Rust)]</code> コードに対し、UnRattle は標準 Rust Cargo プロジェクトへのローカル変換口と正確な <code>file:line</code> 診断を提供します。",
    "cmpCap": "比較項目",
    "cmpRattle": "Rattle / Bazel（x86_64-linux）",
    "cmpManual": "手動で逐行書き換え",
    "cmpUnrattle": "UnRattle（ブラウザー WASM + CLI + Android）",
    "cmpPlatform": "対応プラットフォーム",
    "cmpPlatformR": "公式は <code>x86_64-linux</code> のみ（コミュニティ移植は未証明部あり）",
    "cmpPlatformM": "任意の Rust ターゲット",
    "cmpPlatformU": "macOS / Linux / Windows / ARM64 でビルド可能な標準 Cargo 出力",
    "cmpTry": "インストール不要の検証",
    "cmpTryR": "Bazel と Rattle 環境の構築が必要",
    "cmpTryM": "なし",
    "cmpTryU": "ローカル WebAssembly（310 KB gzip・送信なし）",
    "cmpSpeed": "変換スループット",
    "cmpSpeedR": "対象外",
    "cmpSpeedM": "手作業で数時間〜数日",
    "cmpSpeedU": "690 クレート（76,595 行）を 3.92 秒（CLI）",
    "cmpVerified": "CLI ビルド・出力検証",
    "cmpVerifiedR": "Rattle ツールチェーン専用",
    "cmpVerifiedM": "手動テストが必要",
    "cmpVerifiedU": "26/26 公式 <code>first_programs</code> · 84/97 上流 · 失敗 0",
    "cmpBlockers": "証明と unsafe の扱い",
    "cmpBlockersR": "Rattle 内で検証（Linux x86_64）",
    "cmpBlockersM": "手作業の確認で見落としやすい",
    "cmpBlockersU": "<code>file:line</code> で正確に拒否し証明を黙って捨てない",
    "cmpOffline": "サイズとオフライン動作",
    "cmpOfflineR": "Bazel + Rattle 全リポジトリ + キャッシュ",
    "cmpOfflineM": "ローカルエディター",
    "cmpOfflineU": "310 KB WASM · 856–980 KB CLI · 514 KB APK（オフライン）",
    "before": "実際のテスト例で見る変換前後",
    "fixture": "入力は <code>tests/fixtures/contracts.rt</code> です。検査モードの実際の出力から最初の関数を抜粋しました。全文は<a href=\"demo/\">オフラインデモ</a>で確認できます。",
    "input": "Rattle の入力",
    "generated": "生成した Rust",
    "excerpt": "報告書の抜粋",
    "refused": "厳密モードでは <code>requires</code> と <code>ensures</code> を維持できないため、それぞれを報告して変換を拒否し、何も書き込みません。",
    "three": "3 つのモード",
    "strict": "厳密",
    "default": "既定",
    "strictText": "全入力が変換可能な場合のみ Cargo プロジェクトと <code>MIGRATION.md</code> を書き込みます。問題があれば標準エラーに報告し、何も書かずに非ゼロで終了します。",
    "checked": "検査",
    "checkedText": "厳密モードに加え、対応する符号なし整数の等値契約を実行時アサーションに変換します。実際の呼び出しだけが対象で、リリースビルドでも有効です。",
    "auditLabel": "監査",
    "auditText": "厳密モードの基準で問題を含む <code>MIGRATION.md</code> のみを生成し、監査完了時に <code>0</code> を返します。",
    "start": "導入と実行",
    "need": "生成したプロジェクトのビルドと検証には <code>cargo</code>（Rust 1.88 以降）が必要です。",
    "installPath": "<code>~/.local/bin</code> にインストールされます。<code>export PATH=\"$HOME/.local/bin:$PATH\"</code> を実行してください（<code>~/.zshrc</code> や <code>~/.bashrc</code> などのシェル設定ファイルに追記すると永続化できます）。",
    "version": "信頼できるコードだけを検査・実行してください。Cargo はオフラインで動作し、サンドボックスはありません。",
    "sourceBuild": "ソースからビルド",
    "vendor": "Rust 1.88 以降が必要です。依存関係を同梱しているためオフラインでビルドできます。",
    "archives": "配布アーカイブ",
    "release": "Linux x86_64（980 KB）、macOS arm64（856 KB）、Windows x86_64（899 KB）の各アーカイブと <code>.sha256</code> ファイルは <a href=\"https://github.com/wnzai/unrattle/releases\">GitHub Releases</a> で公開しています。Linux / macOS のチェックアウトから：",
    "windows": "Windows の手順と SHA-256 の検証方法は<a href=\"https://github.com/wnzai/unrattle/blob/main/docs/installation.md\">導入ガイド</a>をご覧ください。",
    "corpusSummary": "<code>expected.txt</code> と <code>src/</code> を持つ上流プログラム 97 件中 <strong>84/97</strong> が変換・<code>cargo</code> ビルドに成功し出力がバイト単位で一致（ビルド失敗 0・出力差異 0、<code>first_programs</code> 26/26、Apple M5 で 690 クレート / 76,595 行を 3.92 秒）。残り 13 件は形式証明・<code>unsafe</code>・Rattle 独自仕様を含み、ファイルと行番号で明示的に拒否します。",
    "measure": "<code>anthropics/rattle@3237c14</code> にて実測。再現には <code>sh scripts/measure-upstream.sh</code> を使用。詳細は<a href=\"https://github.com/wnzai/unrattle#upstream-measurements\">上流での測定結果</a>を参照。",
    "corpus": "上流の実行可能プログラム（97 本）",
    "result": "結果",
    "equal": "標準 Rust へ直接変換・ビルド成功し、上流 <code>expected.txt</code> とバイト単位で一致",
    "denied": "形式的証明・<code>unsafe</code>・Rattle 固有構文を含むため、ファイル・行番号・理由を明示して安全にブロック（書き込みなし）",
    "fail": "変換後にビルド失敗",
    "different": "出力が不一致",
    "manual": "手作業が必要な箇所",
    "proofText": "<strong>証明は引き継がれません。</strong> 生成した Rust に Rattle の形式的保証はありません。検査モードが実行時に検査するのは特定の契約形式だけで、実際に呼び出された場合に限ります。",
    "antt": "<strong>AnTT ファイルと複雑な証明は手動で移行してください。</strong> ファイル、行、理由のみを報告します。",
    "unsafe": "ゴースト構文、<code>#[total]</code> などの検証属性、unsafe コード、<code>&amp;pin</code> 参照、対象外の <code>main</code> 数値終了ステータスは復旧手順付きで報告し、黙って削除しません。",
    "subset": "Rust 方言の一部に対応します。単独またはクレートルートの各 <code>.rt</code> に <code>#![dialect(Rust)]</code> の宣言が必要です。",
    "syntax": "出力は構文のみ検査します。対象環境でビルドとテストを行い、依存関係、マクロ、モジュール解決、標準ライブラリの違いを確認してください。",
    "matrix": "対応一覧",
    "guide": "移行ガイド",
    "license": "UnRattle は MIT ライセンス。上流のテストデータは Apache-2.0 を維持します。独立したオープンソースプロジェクトであり、Anthropic とは提携・所属関係にありません。",
    "repo": "GitHub のソース"
  },
  "ko": {
    "skip": "본문으로",
    "title": "온라인 실습",
    "whyNav": "장점",
    "example": "예제",
    "modes": "모드",
    "install": "설치",
    "results": "측정 결과",
    "limits": "제약 사항",
    "starLabel": "Star",
    "eyebrow": "v0.6.31 · 순수 Rust &amp; WASM · MIT",
    "heroIntro": "지원 범위의 <code>#![dialect(Rust)]</code> 코드를 로컬(WASM·CLI)에서 표준 Cargo 프로젝트로 변환해 macOS·Linux·Windows·ARM64에서 빌드합니다.",
    "heroLimits": "<strong>구문 변환만 수행 ≠ 빌드·증명 통과.</strong> <code>cargo</code> 검증 필요. 증명·<code>.antt</code>·<code>unsafe</code>·<code>&amp;pin</code>은 <code>file:line</code> 차단. <a href=\"#limits\">제한 상세 →</a>",
    "winTitle": "실제 업스트림 프로그램",
    "hudExact": "구문 변환됨",
    "winOpen": "Playground에서 확인 →",
    "copyCmd": "복사",
    "cli": "CLI 설치",
    "seeBench": "측정 결과 보기",
    "getApkLink": "Android APK ↗",
    "bFirst": "공식 <code>first_programs</code> CLI <code>cargo run</code> 바이트 단위 일치",
    "bUpstream": "업스트림 실행 프로그램 · 빌드 실패 <code>0</code> / 출력 오차 <code>0</code>",
    "bParity": "WASM/CLI 바이트 일치 회귀(71개 입력)",
    "bPin": "증명과 <code>unsafe</code>를 파일:줄 번호로 고정, 절대 누락 없음",
    "bLocal": "업로드 · 310 KB gzip 로컬 WebAssembly",
    "whyTitle": "왜 UnRattle인가",
    "whyLead": "공식 <code>anthropics/rattle</code>은 <code>x86_64-linux</code>와 Bazel을 대상으로 하며, PR #1704 등 커뮤니티 멀티플랫폼 포팅도 OS 계층의 미증명 한계를 명시합니다. 지원 범위의 <code>#![dialect(Rust)]</code> 코드에 대해 UnRattle은 표준 Rust Cargo 프로젝트로의 로컬 변환과 정확한 <code>file:line</code> 차단 진단을 제공합니다.",
    "cmpCap": "비교 항목",
    "cmpRattle": "Rattle / Bazel (x86_64-linux)",
    "cmpManual": "수동 한 줄씩 재작성",
    "cmpUnrattle": "UnRattle(브라우저 WASM + CLI + Android)",
    "cmpPlatform": "대상 플랫폼",
    "cmpPlatformR": "공식 <code>x86_64-linux</code> 전용(커뮤니티 포팅 일부 미증명)",
    "cmpPlatformM": "모든 Rust 타깃",
    "cmpPlatformU": "macOS / Linux / Windows / ARM64용 표준 Cargo 프로젝트",
    "cmpTry": "무설치 브라우저 점검",
    "cmpTryR": "Bazel + Rattle 환경 구성 필요",
    "cmpTryM": "없음",
    "cmpTryU": "로컬 WebAssembly(310 KB gzip, 업로드 없음)",
    "cmpSpeed": "변환 처리량",
    "cmpSpeedR": "해당 없음",
    "cmpSpeedM": "수작업 수 시간~수일",
    "cmpSpeedU": "690개 크레이트(76,595줄) 3.92초(CLI)",
    "cmpVerified": "CLI 빌드 및 출력 실측",
    "cmpVerifiedR": "Rattle 툴체인 한정",
    "cmpVerifiedM": "수동 회귀 테스트 필요",
    "cmpVerifiedU": "26/26 공식 <code>first_programs</code> · 84/97 업스트림 · 오류 0",
    "cmpBlockers": "증명 및 unsafe 처리",
    "cmpBlockersR": "Rattle 내부 검증(Linux x86_64)",
    "cmpBlockersM": "수동 검토 시 누락 위험",
    "cmpBlockersU": "<code>file:line</code>으로 차단, 증명을 조용히 버리지 않음",
    "cmpOffline": "용량 및 오프라인 사용",
    "cmpOfflineR": "Bazel + 전체 Rattle 저장소 + 빌드 캐시",
    "cmpOfflineM": "로컬 편집기",
    "cmpOfflineU": "310 KB WASM · 856–980 KB CLI · 514 KB APK(오프라인)",
    "before": "실제 테스트 예제의 변환 전후",
    "fixture": "<code>tests/fixtures/contracts.rt</code>를 검사 모드로 변환한 결과 중 첫 함수만 발췌했습니다. 전체 파일은 <a href=\"demo/\">오프라인 데모</a>에서 확인하세요.",
    "input": "Rattle 입력",
    "generated": "생성된 Rust",
    "excerpt": "보고서 발췌",
    "refused": "엄격 모드는 보존할 수 없는 <code>requires</code> 및 <code>ensures</code> 계약을 각각 보고하고 변환을 거부합니다. 파일은 쓰지 않습니다.",
    "three": "세 가지 모드",
    "strict": "엄격",
    "default": "기본값",
    "strictText": "모든 입력을 변환할 수 있을 때만 Cargo 프로젝트와 <code>MIGRATION.md</code>를 씁니다. 문제가 있으면 표준 오류로 보고하고 파일을 쓰지 않은 채 0이 아닌 값으로 종료합니다.",
    "checked": "검사",
    "checkedText": "엄격 모드에 더해 지원되는 부호 없는 정수의 동등성 계약을 런타임 단언문으로 변환합니다. 실제 호출에만 적용되며 릴리스 빌드에서도 유효합니다.",
    "auditLabel": "감사",
    "auditText": "엄격 모드 기준으로 문제를 포함한 <code>MIGRATION.md</code>만 쓰고 감사가 끝나면 <code>0</code>을 반환합니다.",
    "start": "설치하고 실행하기",
    "need": "생성된 프로젝트를 빌드하고 테스트하려면 <code>cargo</code>(Rust 1.88 이상)가 필요합니다.",
    "installPath": "<code>~/.local/bin</code>에 설치됩니다. <code>export PATH=\"$HOME/.local/bin:$PATH\"</code>를 실행하세요(<code>~/.zshrc</code> 또는 <code>~/.bashrc</code> 같은 셸 설정 파일에 추가하면 계속 적용됩니다).",
    "version": "신뢰하는 코드만 검사하고 실행하세요. Cargo는 샌드박스 없이 오프라인으로 실행됩니다.",
    "sourceBuild": "소스에서 빌드",
    "vendor": "Rust 1.88 이상이 필요합니다. 의존성이 포함되어 오프라인으로 빌드할 수 있습니다.",
    "archives": "릴리스 파일",
    "release": "Linux x86_64(980 KB), macOS arm64(856 KB), Windows x86_64(899 KB) 아카이브와 <code>.sha256</code> 파일은 <a href=\"https://github.com/wnzai/unrattle/releases\">GitHub Releases</a>에 게시됩니다. Linux 또는 macOS 체크아웃에서:",
    "windows": "Windows 설치 및 SHA-256 검증 방법은 <a href=\"https://github.com/wnzai/unrattle/blob/main/docs/installation.md\">설치 가이드</a>를 참고하세요.",
    "corpusSummary": "<code>expected.txt</code>와 <code>src/</code>가 있는 97개 업스트림 실행 프로그램 중 <strong>84/97</strong>이 변환·<code>cargo</code> 빌드 및 바이트 단위 출력 일치에 성공했습니다(빌드 실패 0, 출력 불일치 0, <code>first_programs</code> 26/26, Apple M5에서 690개 크레이트/76,595줄 3.92초). 나머지 13개는 형식 증명·<code>unsafe</code>·Rattle 전용 구문을 포함해 파일과 줄 번호로 차단합니다.",
    "measure": "<code>anthropics/rattle@3237c14</code>에서 실측. <code>sh scripts/measure-upstream.sh</code>로 재현할 수 있습니다. <a href=\"https://github.com/wnzai/unrattle#upstream-measurements\">원본 측정 결과</a>를 참고하세요.",
    "corpus": "실행 가능 상류 프로그램(97개)",
    "result": "결과",
    "equal": "표준 Rust로 변환·빌드되어 원본 <code>expected.txt</code>와 바이트 단위 일치",
    "denied": "형식적 증명, <code>unsafe</code>, Rattle 전용 의미 포함으로 파일·줄·사유와 함께 안전하게 차단(쓰기 없음)",
    "fail": "변환 후 빌드 실패",
    "different": "출력 불일치",
    "manual": "수동 마이그레이션이 필요한 부분",
    "proofText": "<strong>증명은 이전되지 않습니다.</strong> 생성된 Rust에는 Rattle의 형식적 보장이 없습니다. 검사 모드는 특정 형태의 계약만 런타임 단언문으로 바꾸며 실제 호출에만 적용합니다.",
    "antt": "<strong>AnTT 파일과 복잡한 증명은 직접 이전해야 합니다.</strong> 파일, 줄, 사유만 보고합니다.",
    "unsafe": "고스트 구문, <code>#[total]</code> 같은 검증 속성, unsafe 코드, <code>&amp;pin</code> 참조, 지원되지 않는 <code>main</code> 숫자 종료 코드는 복구 안내와 함께 보고되며 조용히 버려지지 않습니다.",
    "subset": "Rust 방언의 일부만 지원합니다. 단독 또는 크레이트 루트 <code>.rt</code> 파일마다 <code>#![dialect(Rust)]</code>를 선언해야 합니다.",
    "syntax": "출력은 구문만 검사합니다. 대상 환경에서 빌드하고 테스트한 뒤 의존성, 매크로, 모듈 해석 및 표준 라이브러리 차이를 확인하세요.",
    "matrix": "지원 목록",
    "guide": "마이그레이션 가이드",
    "license": "UnRattle은 MIT 라이선스이며 원본 테스트 데이터에는 Apache-2.0이 유지됩니다. 독립 오픈 소스 프로젝트이며 Anthropic과 제휴하거나 소속되어 있지 않습니다.",
    "repo": "GitHub 소스"
  },
  "es": {
    "skip": "Ir al contenido",
    "title": "Editor en línea",
    "whyNav": "Ventajas",
    "example": "Ejemplo",
    "modes": "Modos",
    "install": "Instalación",
    "results": "Mediciones",
    "limits": "Límites",
    "starLabel": "Star",
    "eyebrow": "v0.6.31 · Rust puro y WASM · MIT",
    "heroIntro": "Convierte código <code>#![dialect(Rust)]</code> compatible en proyectos Cargo portables (macOS, Linux, Windows, ARM64) localmente en WASM o CLI.",
    "heroLimits": "<strong>Solo sintaxis ≠ compilación ni pruebas.</strong> Compila con <code>cargo</code>; pruebas, <code>.antt</code>, <code>unsafe</code> y <code>&amp;pin</code> se bloquean en <code>file:line</code>. <a href=\"#limits\">Límites →</a>",
    "winTitle": "programa real del proyecto original",
    "hudExact": "Sintaxis convertida",
    "winOpen": "Inspeccionar en Playground →",
    "copyCmd": "Copiar",
    "cli": "Instalar la CLI",
    "seeBench": "Ver mediciones",
    "getApkLink": "APK de Android ↗",
    "bFirst": "<code>first_programs</code> oficiales idénticos byte a byte vía CLI <code>cargo run</code>",
    "bUpstream": "programas upstream · <code>0</code> fallos de compilación / <code>0</code> desvíos",
    "bParity": "ejecuciones WASM/CLI idénticas byte a byte (71 entradas)",
    "bPin": "pruebas y <code>unsafe</code> fijados a archivo:línea, nunca descartados",
    "bLocal": "subidos · 310 KB gzip WebAssembly local",
    "whyTitle": "Por qué UnRattle",
    "whyLead": "<code>anthropics/rattle</code> oficial apunta a <code>x86_64-linux</code> con Bazel, y los ports comunitarios (como PR #1704 para Windows/ARM64/macOS) señalan capas de SO sin demostrar. Para el subconjunto <code>#![dialect(Rust)]</code>, UnRattle ofrece una salida local a Cargo estándar con diagnósticos <code>file:line</code> exactos.",
    "cmpCap": "Capacidad",
    "cmpRattle": "Rattle / Bazel (x86_64-linux)",
    "cmpManual": "Reescritura manual",
    "cmpUnrattle": "UnRattle (WASM + CLI + Android)",
    "cmpPlatform": "Plataformas destino",
    "cmpPlatformR": "<code>x86_64-linux</code> oficial (ports comunitarios sin prueba completa)",
    "cmpPlatformM": "Cualquier destino Rust",
    "cmpPlatformU": "Cargo estándar para macOS, Linux, Windows y ARM64",
    "cmpTry": "Inspección sin instalación",
    "cmpTryR": "Requiere configurar Bazel + Rattle",
    "cmpTryM": "Ninguna",
    "cmpTryU": "WebAssembly local (310 KB gzip, 0 subidas)",
    "cmpSpeed": "Rendimiento de conversión",
    "cmpSpeedR": "No aplica",
    "cmpSpeedM": "Horas o días a mano",
    "cmpSpeedU": "3.92 s en 690 crates (76,595 líneas, CLI)",
    "cmpVerified": "Compilación CLI y salida",
    "cmpVerifiedR": "Solo toolchain de Rattle",
    "cmpVerifiedM": "Requiere pruebas manuales",
    "cmpVerifiedU": "26/26 <code>first_programs</code> · 84/97 upstream · 0 errores",
    "cmpBlockers": "Pruebas y código unsafe",
    "cmpBlockersR": "Verificado en Rattle (Linux x86_64)",
    "cmpBlockersM": "Revisión manual propensa a omisiones",
    "cmpBlockersU": "Bloqueos exactos <code>file:line</code>; nunca descarta pruebas en silencio",
    "cmpOffline": "Tamaño y uso sin conexión",
    "cmpOfflineR": "Bazel + repositorio Rattle completo + caché",
    "cmpOfflineM": "Editor local",
    "cmpOfflineU": "310 KB WASM · 856–980 KB CLI · 514 KB APK (sin conexión)",
    "before": "Un caso real antes y después",
    "fixture": "La entrada es <code>tests/fixtures/contracts.rt</code>. Mostramos solo la primera función de la salida real del modo con comprobaciones. Consulta los archivos completos en la <a href=\"demo/\">demo sin conexión</a>.",
    "input": "Entrada Rattle",
    "generated": "Rust generado",
    "excerpt": "Extracto del informe",
    "refused": "El modo estricto rechaza el archivo, señala cada contrato <code>requires</code> y <code>ensures</code> que no puede conservar y no escribe nada.",
    "three": "Tres modos",
    "strict": "Estricto",
    "default": "predeterminado",
    "strictText": "Solo escribe el proyecto Cargo y <code>MIGRATION.md</code> si todas las entradas son compatibles. Si hay bloqueos, envía el informe a stderr y termina con un código distinto de cero sin escribir archivos.",
    "checked": "Con comprobaciones",
    "checkedText": "Amplía el modo estricto convirtiendo los contratos de igualdad admitidos para enteros sin signo en aserciones en tiempo de ejecución. Solo se comprueban las llamadas ejecutadas, incluso en compilaciones de producción.",
    "auditLabel": "Auditoría",
    "auditText": "Solo escribe <code>MIGRATION.md</code> con los criterios del modo estricto e incluye los bloqueos. Devuelve <code>0</code> al finalizar la auditoría.",
    "start": "Instalación y primeros pasos",
    "need": "Necesitas <code>cargo</code> (Rust 1.88 o posterior) para compilar y probar el proyecto generado.",
    "installPath": "Se instala en <code>~/.local/bin</code>. Ejecuta <code>export PATH=\"$HOME/.local/bin:$PATH\"</code> (añádelo a la configuración de tu shell, como <code>~/.zshrc</code> o <code>~/.bashrc</code>, para mantenerlo en <code>PATH</code>).",
    "version": "Comprueba y ejecuta solo código de confianza. Cargo funciona sin conexión y sin aislamiento.",
    "sourceBuild": "Desde el código fuente",
    "vendor": "Rust 1.88 o posterior. Las dependencias se incluyen para compilar sin conexión.",
    "archives": "Binarios publicados",
    "release": "Los archivos Linux x86_64 (980 KB), macOS arm64 (856 KB) y Windows x86_64 (899 KB) se publican en <a href=\"https://github.com/wnzai/unrattle/releases\">GitHub Releases</a> con sus <code>.sha256</code>. Desde una copia local en Linux o macOS:",
    "windows": "Consulta la <a href=\"https://github.com/wnzai/unrattle/blob/main/docs/installation.md\">guía de instalación</a> para Windows y la verificación SHA-256.",
    "corpusSummary": "De los 97 programas ejecutables originales con <code>expected.txt</code> y <code>src/</code>, <strong>84/97</strong> se convierten, compilan con <code>cargo</code> y coinciden byte a byte con 0 fallos de compilación ni salida (26/26 en <code>first_programs</code>; 3.92 s en 690 crates / 76,595 líneas en Apple M5). Los otros 13 contienen pruebas formales, <code>unsafe</code> o semántica propia de Rattle y se bloquean con archivo y línea.",
    "measure": "Medido en <code>anthropics/rattle@3237c14</code>. Para reproducirla usa <code>sh scripts/measure-upstream.sh</code>. Consulta las <a href=\"https://github.com/wnzai/unrattle#upstream-measurements\">mediciones con Rattle</a>.",
    "corpus": "Programas ejecutables upstream (97)",
    "result": "Resultado",
    "equal": "Se convierten a Rust estándar, compilan sin errores y coinciden byte a byte con <code>expected.txt</code>",
    "denied": "Contienen demostraciones formales, <code>unsafe</code> o semántica propia de Rattle; bloqueados con archivo, línea y motivo sin escribir nada",
    "fail": "Se convierten pero fallan al compilar",
    "different": "Producen una salida diferente",
    "manual": "Límites y migración manual",
    "proofText": "<strong>Las demostraciones no se transfieren.</strong> El Rust generado pierde las garantías formales de Rattle. El modo con comprobaciones solo verifica un patrón concreto de contrato en las llamadas que se ejecutan.",
    "antt": "<strong>Los archivos AnTT y las demostraciones complejas requieren migración manual.</strong> Se indican el archivo, la línea y el motivo sin traducirlos.",
    "unsafe": "También se señalan con pasos de recuperación la sintaxis fantasma, los atributos de verificación como <code>#[total]</code>, el código unsafe, las referencias <code>&amp;pin</code> y los estados de salida numéricos no admitidos de <code>main</code>.",
    "subset": "Solo se admite parte del dialecto Rust. Cada archivo <code>.rt</code> independiente o raíz de crate debe declarar <code>#![dialect(Rust)]</code>.",
    "syntax": "Solo se comprueba la sintaxis. Compila y prueba en las plataformas de destino y revisa las dependencias, las macros, la resolución de módulos y las diferencias de la biblioteca estándar.",
    "matrix": "Matriz de compatibilidad",
    "guide": "Guía de migración",
    "license": "UnRattle usa la licencia MIT. Los casos de prueba originales conservan Apache-2.0. Proyecto independiente de código abierto; sin afiliación ni respaldo de Anthropic.",
    "repo": "Código en GitHub"
  },
  "de": {
    "skip": "Zum Inhalt",
    "title": "Online-Editor",
    "whyNav": "Vorteile",
    "example": "Beispiel",
    "modes": "Modi",
    "install": "Installation",
    "results": "Messwerte",
    "limits": "Grenzen",
    "starLabel": "Star",
    "eyebrow": "v0.6.31 · Reines Rust &amp; WASM · MIT",
    "heroIntro": "Konvertiert unterstützten <code>#![dialect(Rust)]</code>-Code lokal (WASM/CLI) in portable Cargo-Projekte für macOS, Linux, Windows &amp; ARM64.",
    "heroLimits": "<strong>Nur Syntax ≠ Build oder Beweis.</strong> Mit <code>cargo</code> prüfen; Beweise, <code>.antt</code>, <code>unsafe</code> &amp; <code>&amp;pin</code> blockieren bei <code>file:line</code>. <a href=\"#limits\">Grenzen →</a>",
    "winTitle": "echtes Upstream-Programm",
    "hudExact": "Syntax konvertiert",
    "winOpen": "Im Playground prüfen →",
    "copyCmd": "Kopieren",
    "cli": "CLI installieren",
    "seeBench": "Messwerte ansehen",
    "getApkLink": "Android-APK ↗",
    "bFirst": "offizielle <code>first_programs</code> per CLI <code>cargo run</code> bytegleich",
    "bUpstream": "Upstream-Programme · <code>0</code> Build- / <code>0</code> Ausgabefehler",
    "bParity": "bytegleiche WASM/CLI-Prüfläufe (71 Eingaben)",
    "bPin": "Beweise &amp; <code>unsafe</code> mit Datei:Zeile fixiert, nie still entfernt",
    "bLocal": "hochgeladen · 310 KB gzip lokales WebAssembly",
    "whyTitle": "Warum UnRattle",
    "whyLead": "Offizielles <code>anthropics/rattle</code> zielt auf <code>x86_64-linux</code> mit Bazel, und Community-Ports (wie PR #1704 für Windows/ARM64/macOS) dokumentieren unbewiesene OS-Schichten. Für unterstützten <code>#![dialect(Rust)]</code>-Code bietet UnRattle einen lokalen Ausweg zu portablen Cargo-Projekten mit exakten <code>file:line</code>-Diagnosen.",
    "cmpCap": "Merkmal",
    "cmpRattle": "Rattle / Bazel (x86_64-linux)",
    "cmpManual": "Manuell umschreiben",
    "cmpUnrattle": "UnRattle (WASM + CLI + Android)",
    "cmpPlatform": "Zielplattformen",
    "cmpPlatformR": "Offiziell <code>x86_64-linux</code> (Community-Ports unbewiesen)",
    "cmpPlatformM": "Beliebiges Rust-Ziel",
    "cmpPlatformU": "Standard-Cargo für macOS, Linux, Windows &amp; ARM64",
    "cmpTry": "Browser-Prüfung ohne Installation",
    "cmpTryR": "Erfordert Bazel + Rattle-Setup",
    "cmpTryM": "Keiner",
    "cmpTryU": "Lokales WebAssembly (310 KB gzip, 0 Uploads)",
    "cmpSpeed": "Konvertierungsdurchsatz",
    "cmpSpeedR": "Nicht anwendbar",
    "cmpSpeedM": "Stunden bis Tage Handarbeit",
    "cmpSpeedU": "3.92 s für 690 Crates (76,595 Zeilen, CLI)",
    "cmpVerified": "CLI-Build &amp; Ausgabevergleich",
    "cmpVerifiedR": "Nur Rattle-Toolchain",
    "cmpVerifiedM": "Manuelle Tests nötig",
    "cmpVerifiedU": "26/26 offizielle <code>first_programs</code> · 84/97 Upstream · 0 Fehler",
    "cmpBlockers": "Beweise &amp; unsafe",
    "cmpBlockersR": "In Rattle geprüft (Linux x86_64)",
    "cmpBlockersM": "Fehleranfällige Handprüfung",
    "cmpBlockersU": "Exakte <code>file:line</code>-Blocker; Beweise nie still verworfen",
    "cmpOffline": "Größe &amp; Offline-Nutzung",
    "cmpOfflineR": "Bazel + komplettes Rattle-Repo + Build-Cache",
    "cmpOfflineM": "Lokaler Editor",
    "cmpOfflineU": "310 KB WASM · 856–980 KB CLI · 514 KB APK (offline)",
    "before": "Ein echter Testfall im Vergleich",
    "fixture": "Die Eingabe stammt aus <code>tests/fixtures/contracts.rt</code>. Gezeigt wird die erste Funktion der tatsächlichen Ausgabe im Modus mit Prüfungen. Die vollständigen Dateien enthält die <a href=\"demo/\">Offline-Demo</a>.",
    "input": "Rattle-Eingabe",
    "generated": "Erzeugtes Rust",
    "excerpt": "Berichtsauszug",
    "refused": "Der strikte Modus lehnt die Datei ab, meldet jeden nicht übertragbaren Vertrag mit <code>requires</code> oder <code>ensures</code> und schreibt keine Dateien.",
    "three": "Drei Modi",
    "strict": "Strikt",
    "default": "Standard",
    "strictText": "Schreibt das Cargo-Projekt und <code>MIGRATION.md</code> nur, wenn alle Eingaben geeignet sind. Bei Hindernissen erscheint der Bericht auf stderr. Das Programm endet mit einem Fehlercode und schreibt keine Dateien.",
    "checked": "Mit Prüfungen",
    "checkedText": "Ergänzt den strikten Modus um Laufzeitprüfungen für unterstützte Gleichheitsverträge mit vorzeichenlosen Ganzzahlen. Sie greifen nur bei ausgeführten Aufrufen und bleiben in Release-Builds aktiv.",
    "auditLabel": "Prüfbericht",
    "auditText": "Erzeugt ausschließlich <code>MIGRATION.md</code> nach den strikten Kriterien einschließlich aller Hindernisse. Nach Abschluss der Prüfung ist der Rückgabewert <code>0</code>.",
    "start": "Installieren und ausprobieren",
    "need": "Zum Kompilieren und Testen des erzeugten Projekts brauchst du <code>cargo</code> (Rust 1.88 oder neuer).",
    "installPath": "Wird nach <code>~/.local/bin</code> installiert. Führe <code>export PATH=\"$HOME/.local/bin:$PATH\"</code> aus (und trage es in deine Shell-Konfiguration wie <code>~/.zshrc</code> oder <code>~/.bashrc</code> ein, damit es dauerhaft gilt).",
    "version": "Prüfe und starte nur vertrauenswürdigen Code. Cargo läuft offline ohne Sandbox.",
    "sourceBuild": "Aus dem Quellcode",
    "vendor": "Rust ab 1.88. Alle Abhängigkeiten liegen bei, sodass der Build offline funktioniert.",
    "archives": "Release-Archive",
    "release": "Archive für Linux x86_64 (980 KB), macOS arm64 (856 KB) und Windows x86_64 (899 KB) erscheinen mit <code>.sha256</code>-Dateien unter <a href=\"https://github.com/wnzai/unrattle/releases\">GitHub Releases</a>. Aus einem Checkout unter Linux oder macOS:",
    "windows": "Die <a href=\"https://github.com/wnzai/unrattle/blob/main/docs/installation.md\">Installationsanleitung</a> beschreibt die Windows-Installation und die SHA-256-Prüfung.",
    "corpusSummary": "Von allen 97 ausführbaren Upstream-Programmen mit <code>expected.txt</code> und <code>src/</code> konvertieren, bauen (<code>cargo</code>) und stimmen <strong>84/97</strong> bytegleich überein — 0 Build- und 0 Ausgabefehler (26/26 <code>first_programs</code>; 3.92 s für 690 Crates / 76,595 Zeilen auf Apple M5). Die übrigen 13 enthalten formale Beweise, <code>unsafe</code> oder Rattle-Sondersemantik und werden mit Datei und Zeile blockiert.",
    "measure": "Gemessen auf <code>anthropics/rattle@3237c14</code>. Mit <code>sh scripts/measure-upstream.sh</code> reproduzierbar. Siehe <a href=\"https://github.com/wnzai/unrattle#upstream-measurements\">Messungen mit Rattle</a>.",
    "corpus": "Lauffähige Upstream-Programme (97)",
    "result": "Ergebnis",
    "equal": "In Standard-Rust konvertiert, sauber gebaut und Byte für Byte identisch mit <code>expected.txt</code>",
    "denied": "Enthalten formale Beweise, <code>unsafe</code> oder Rattle-Semantik; mit Datei, Zeile und Grund gezielt blockiert (keine Dateien geschrieben)",
    "fail": "Konvertiert, aber Build fehlgeschlagen",
    "different": "Abweichende Ausgabe",
    "manual": "Grenzen und manuelle Migration",
    "proofText": "<strong>Beweise werden nicht übernommen.</strong> Für den erzeugten Rust-Code gelten Rattles formale Garantien nicht. Der Modus mit Prüfungen kontrolliert nur eine bestimmte Vertragsform und nur tatsächlich ausgeführte Aufrufe.",
    "antt": "<strong>AnTT-Dateien und komplexe Beweise müssen manuell migriert werden.</strong> Der Konverter nennt Datei, Zeile und Grund, ohne sie zu übersetzen.",
    "unsafe": "Ghost-Syntax, Verifikationsattribute wie <code>#[total]</code>, unsafe-Code, <code>&amp;pin</code>-Referenzen und nicht unterstützte numerische Rückgabecodes von <code>main</code> werden mit Lösungshinweisen gemeldet und nicht still verworfen.",
    "subset": "Nur ein Teil des Rust-Dialekts wird unterstützt. Jede eigenständige oder Crate-Wurzel-<code>.rt</code>-Datei muss <code>#![dialect(Rust)]</code> deklarieren.",
    "syntax": "Nur die Syntax wird geprüft. Baue und teste auf den Zielplattformen und prüfe Abhängigkeiten, Makros, Modulauflösung und Unterschiede in der Standardbibliothek.",
    "matrix": "Unterstützte Funktionen",
    "guide": "Migrationsleitfaden",
    "license": "UnRattle steht unter der MIT-Lizenz. Für die ursprünglichen Testdaten gilt weiterhin Apache-2.0. Unabhängiges Open-Source-Projekt; nicht mit Anthropic verbunden oder von Anthropic unterstützt.",
    "repo": "Quellcode auf GitHub"
  },
  "fr": {
    "skip": "Aller au contenu",
    "title": "Éditeur en ligne",
    "whyNav": "Atouts",
    "example": "Exemple",
    "modes": "Modes",
    "install": "Installation",
    "results": "Mesures",
    "limits": "Limites",
    "starLabel": "Star",
    "eyebrow": "v0.6.31 · Rust pur &amp; WASM · MIT",
    "heroIntro": "Convertit le code <code>#![dialect(Rust)]</code> pris en charge en projets Cargo portables (macOS, Linux, Windows, ARM64) localement en WASM ou CLI.",
    "heroLimits": "<strong>Syntaxe seule ≠ compilation ni preuves.</strong> Vérifiez via <code>cargo</code> ; preuves, <code>.antt</code>, <code>unsafe</code> et <code>&amp;pin</code> bloqués à <code>file:line</code>. <a href=\"#limits\">Limites →</a>",
    "winTitle": "programme réel du dépôt d’origine",
    "hudExact": "Syntaxe convertie",
    "winOpen": "Inspecter dans le Playground →",
    "copyCmd": "Copier",
    "cli": "Installer la CLI",
    "seeBench": "Voir les mesures",
    "getApkLink": "APK Android ↗",
    "bFirst": "<code>first_programs</code> officiels identiques octet par octet via CLI <code>cargo run</code>",
    "bUpstream": "programmes amont · <code>0</code> échec de build / <code>0</code> écart",
    "bParity": "exécutions WASM/CLI identiques à l’octet près (71 entrées)",
    "bPin": "preuves &amp; <code>unsafe</code> pointés par fichier:ligne, jamais perdus",
    "bLocal": "envoyé · 310 Ko gzip WebAssembly local",
    "whyTitle": "Pourquoi UnRattle",
    "whyLead": "<code>anthropics/rattle</code> officiel cible <code>x86_64-linux</code> avec Bazel, et les portages communautaires (tel PR #1704 pour Windows/ARM64/macOS) signalent des couches OS non prouvées. Pour le sous-ensemble <code>#![dialect(Rust)]</code>, UnRattle offre une sortie locale vers Cargo standard avec diagnostics <code>file:line</code> exacts.",
    "cmpCap": "Critère",
    "cmpRattle": "Rattle / Bazel (x86_64-linux)",
    "cmpManual": "Réécriture manuelle",
    "cmpUnrattle": "UnRattle (WASM + CLI + Android)",
    "cmpPlatform": "Plateformes cibles",
    "cmpPlatformR": "<code>x86_64-linux</code> officiel (portages communautaires non prouvés)",
    "cmpPlatformM": "Toute cible Rust",
    "cmpPlatformU": "Projets Cargo standard pour macOS, Linux, Windows et ARM64",
    "cmpTry": "Inspection sans installation",
    "cmpTryR": "Exige Bazel + environnement Rattle",
    "cmpTryM": "Aucun",
    "cmpTryU": "WebAssembly local (310 KB gzip, 0 envoi)",
    "cmpSpeed": "Débit de conversion",
    "cmpSpeedR": "Sans objet",
    "cmpSpeedM": "Heures ou jours à la main",
    "cmpSpeedU": "3.92 s pour 690 crates (76 595 lignes, CLI)",
    "cmpVerified": "Compilation CLI et sortie",
    "cmpVerifiedR": "Chaîne Rattle uniquement",
    "cmpVerifiedM": "Tests manuels requis",
    "cmpVerifiedU": "26/26 <code>first_programs</code> · 84/97 amont · 0 erreur",
    "cmpBlockers": "Preuves et code unsafe",
    "cmpBlockersR": "Vérifié dans Rattle (Linux x86_64)",
    "cmpBlockersM": "Revue manuelle faillible",
    "cmpBlockersU": "Blocages exacts <code>file:line</code> ; preuves jamais ignorées en silence",
    "cmpOffline": "Empreinte et hors ligne",
    "cmpOfflineR": "Bazel + dépôt Rattle complet + cache",
    "cmpOfflineM": "Éditeur local",
    "cmpOfflineU": "310 KB WASM · 856–980 KB CLI · 514 KB APK (hors ligne)",
    "before": "Un cas réel avant et après conversion",
    "fixture": "L’entrée provient de <code>tests/fixtures/contracts.rt</code>. Seule la première fonction de la sortie réelle du mode avec contrôles est présentée. La <a href=\"demo/\">démo hors ligne</a> contient les fichiers complets.",
    "input": "Entrée Rattle",
    "generated": "Rust généré",
    "excerpt": "Extrait du rapport",
    "refused": "Le mode strict refuse ce fichier, signale chaque contrat <code>requires</code> et <code>ensures</code> impossible à conserver et n’écrit aucun fichier.",
    "three": "Trois modes",
    "strict": "Strict",
    "default": "par défaut",
    "strictText": "Le projet Cargo et <code>MIGRATION.md</code> ne sont écrits que si toutes les entrées sont compatibles. En cas de blocage, le rapport est envoyé sur stderr et le programme renvoie un code non nul sans écrire de fichier.",
    "checked": "Avec contrôles",
    "checkedText": "Ce mode étend le mode strict en transformant les contrats d’égalité pris en charge sur les entiers non signés en assertions à l’exécution. Elles ne portent que sur les appels exécutés et restent actives en production.",
    "auditLabel": "Audit",
    "auditText": "Seul <code>MIGRATION.md</code> est produit selon les critères du mode strict, blocages compris. L’audit renvoie <code>0</code> une fois terminé.",
    "start": "Installation et prise en main",
    "need": "Pour compiler et tester le projet généré, il faut <code>cargo</code> (Rust 1.88 ou ultérieur).",
    "installPath": "Installé dans <code>~/.local/bin</code>. Exécutez <code>export PATH=\"$HOME/.local/bin:$PATH\"</code> (et ajoutez-le à votre configuration shell comme <code>~/.zshrc</code> ou <code>~/.bashrc</code> pour le conserver dans le <code>PATH</code>).",
    "version": "Vérifiez et exécutez uniquement du code de confiance. Cargo fonctionne hors ligne sans bac à sable.",
    "sourceBuild": "Depuis les sources",
    "vendor": "Rust 1.88 ou ultérieur. Les dépendances sont incluses pour permettre la compilation hors ligne.",
    "archives": "Archives des versions",
    "release": "Les archives Linux x86_64 (980 KB), macOS arm64 (856 KB) et Windows x86_64 (899 KB) sont publiées sur <a href=\"https://github.com/wnzai/unrattle/releases\">GitHub Releases</a> avec leurs fichiers <code>.sha256</code>. Sous Linux ou macOS :",
    "windows": "Consultez le <a href=\"https://github.com/wnzai/unrattle/blob/main/docs/installation.md\">guide d’installation</a> pour Windows et la vérification SHA-256.",
    "corpusSummary": "Sur les 97 programmes exécutables amont dotés de <code>expected.txt</code> et <code>src/</code>, <strong>84/97</strong> se convertissent, compilent via <code>cargo</code> et correspondent octet par octet sans erreur (26/26 <code>first_programs</code> ; 3.92 s pour 690 crates / 76 595 lignes sur Apple M5). Les 13 autres contiennent preuves formelles, <code>unsafe</code> ou sémantique Rattle et sont bloqués avec fichier et ligne.",
    "measure": "Mesuré sur <code>anthropics/rattle@3237c14</code>. Pour les reproduire, utilisez <code>sh scripts/measure-upstream.sh</code>. Voir les <a href=\"https://github.com/wnzai/unrattle#upstream-measurements\">mesures sur Rattle</a>.",
    "corpus": "Programmes exécutables amont (97)",
    "result": "Résultat",
    "equal": "Convertis en Rust standard, compilés sans erreur et identiques octet par octet à <code>expected.txt</code>",
    "denied": "Contiennent preuves formelles, <code>unsafe</code> ou sémantique propre à Rattle ; bloqués avec fichier, ligne et motif sans rien écrire",
    "fail": "Convertis mais échec de compilation",
    "different": "Produisent une sortie différente",
    "manual": "Limites et migration manuelle",
    "proofText": "<strong>Les preuves ne sont pas transférées.</strong> Le Rust généré ne bénéficie pas des garanties formelles de Rattle. Le mode avec contrôles ne vérifie qu’une forme précise de contrat et uniquement lors des appels effectués.",
    "antt": "<strong>Les fichiers AnTT et les preuves complexes nécessitent une migration manuelle.</strong> Le convertisseur indique le fichier, la ligne et le motif sans les traduire.",
    "unsafe": "La syntaxe fantôme, les attributs de vérification comme <code>#[total]</code>, le code unsafe, les références <code>&amp;pin</code> et les statuts de sortie numériques non pris en charge de <code>main</code> sont signalés avec des pistes de correction, sans être ignorés silencieusement.",
    "subset": "Seule une partie du dialecte Rust est prise en charge. Chaque fichier <code>.rt</code> autonome ou racine de crate doit déclarer <code>#![dialect(Rust)]</code>.",
    "syntax": "Seule la syntaxe est vérifiée. Compilez et testez sur les plateformes cibles, puis vérifiez les dépendances, les macros, la résolution des modules et les différences de bibliothèque standard.",
    "matrix": "Tableau de compatibilité",
    "guide": "Guide de migration",
    "license": "UnRattle est sous licence MIT. Les données de test d’origine restent sous Apache-2.0. Projet open source indépendant ; sans affiliation ni approbation d’Anthropic.",
    "repo": "Sources sur GitHub"
  }
};

let homeLangEpoch = 0;
for (const button of document.querySelectorAll('[data-copy]')) {
  button.addEventListener('click', async () => {
    const epoch = homeLangEpoch;
    if (!button.dataset.origLabel) button.dataset.origLabel = button.textContent;
    clearTimeout(Number(button.dataset.copyTimer || 0));
    let ok = true;
    try {
      await navigator.clipboard.writeText(document.getElementById(button.dataset.copy).textContent);
    } catch {
      ok = false;
    }
    if (epoch !== homeLangEpoch) return;
    button.textContent = ok ? '✓' : '×';
    button.classList.toggle('copied', ok);
    button.dataset.copyTimer = String(setTimeout(() => {
      if (epoch !== homeLangEpoch) return;
      const lang = document.documentElement.lang;
      const localized = button.dataset.text ? translations[lang]?.[button.dataset.text] : null;
      button.textContent = localized ?? (lang === 'en' ? 'Copy' : button.dataset.origLabel) ?? button.textContent;
      delete button.dataset.origLabel;
      delete button.dataset.copyTimer;
      button.classList.remove('copied');
    }, 1400));
  });
}

// Live GitHub Star count (cached in sessionStorage; silent fallback when offline)
const starFormat = (n) => (n >= 1000 ? (n / 1000).toFixed(n >= 10000 ? 0 : 1).replace(/\.0$/, '') + 'k' : String(n));
function showStars(count) {
  if (!Number.isFinite(count) || count < 0) return;
  const formatted = starFormat(count);
  for (const el of document.querySelectorAll('#gh-stars, [data-star-mirror]')) {
    el.textContent = formatted;
    el.hidden = false;
  }
}
(async () => {
  const key = 'unrattle-gh-stars';
  try {
    const cached = JSON.parse(sessionStorage.getItem(key) || 'null');
    if (cached && Date.now() - cached.t < 600000 && typeof cached.n === 'number') {
      showStars(cached.n);
      return;
    }
  } catch {}
  try {
    const res = await fetch('./playground/repository.json');
    if (!res.ok) return;
    const data = await res.json();
    if (typeof data.stargazers_count === 'number') {
      showStars(data.stargazers_count);
      try { sessionStorage.setItem(key, JSON.stringify({ n: data.stargazers_count, t: Date.now() })); } catch {}
    }
  } catch {}
})();

// Scroll-reveal entrance + rolling number counters (honors prefers-reduced-motion)
const reducedMotion = matchMedia('(prefers-reduced-motion: reduce)').matches;
if (!reducedMotion && 'IntersectionObserver' in window) {
  document.documentElement.classList.add('js-reveal');
  const revealObs = new IntersectionObserver((entries) => {
    for (const entry of entries) {
      if (!entry.isIntersecting) continue;
      entry.target.classList.add('in');
      revealObs.unobserve(entry.target);
    }
  }, { rootMargin: '0px 0px -6% 0px', threshold: 0.05 });
  for (const el of document.querySelectorAll('[data-reveal]')) {
    const rect = el.getBoundingClientRect();
    if (rect.top < innerHeight * 0.96) el.classList.add('in');
    else revealObs.observe(el);
  }

  const countObs = new IntersectionObserver((entries) => {
    for (const entry of entries) {
      if (!entry.isIntersecting) continue;
      const el = entry.target;
      countObs.unobserve(el);
      const target = Number(el.dataset.count);
      const decimals = Number(el.dataset.decimals || 0);
      const suffix = el.dataset.suffix || '';
      const finalText = el.textContent;
      if (!Number.isFinite(target)) continue;
      const start = performance.now();
      const duration = 550;
      const tick = (now) => {
        const p = Math.min(1, (now - start) / duration);
        if (p >= 1) {
          el.textContent = finalText;
          return;
        }
        const eased = 1 - Math.pow(1 - p, 3);
        const val = target * eased;
        el.textContent = (decimals ? val.toFixed(decimals) : Math.round(val)) + suffix;
        requestAnimationFrame(tick);
      };
      requestAnimationFrame(tick);
    }
  }, { threshold: 0.25 });
  for (const el of document.querySelectorAll('[data-count]')) {
    // Keep final HTML values immediately for stats already visible on initial load;
    // only animate counters that are scrolled into view.
    if (el.getBoundingClientRect().top >= innerHeight) countObs.observe(el);
  }
}

// Wide table horizontal scroll fades + sticky first-column offset
const tableWraps = [...document.querySelectorAll('.table-wrap')];
function syncTableWrap(wrap) {
  const scroller = wrap.querySelector('.table-scroll');
  const table = wrap.querySelector('table');
  if (!scroller || !table) return;
  const maxScroll = Math.max(0, scroller.scrollWidth - scroller.clientWidth);
  const canScroll = maxScroll > 1;
  const atLeft = scroller.scrollLeft <= 1;
  const atRight = scroller.scrollLeft >= maxScroll - 1;
  wrap.dataset.scrollInit = '';
  wrap.toggleAttribute('data-scroll-x', canScroll);
  wrap.toggleAttribute('data-scroll-left', canScroll && !atLeft);
  wrap.toggleAttribute('data-scroll-right', canScroll && !atRight);
  const firstCell = table.querySelector('tr > :first-child');
  wrap.style.setProperty('--sticky-w', (firstCell ? Math.round(firstCell.getBoundingClientRect().width) : 0) + 'px');
  const cap = table.querySelector('caption');
  wrap.style.setProperty('--cap-h', (cap ? Math.round(cap.getBoundingClientRect().height) : 0) + 'px');
}
function syncAllTables() {
  for (const wrap of tableWraps) syncTableWrap(wrap);
}
for (const wrap of tableWraps) {
  const scroller = wrap.querySelector('.table-scroll');
  if (!scroller) continue;
  scroller.addEventListener('scroll', () => syncTableWrap(wrap), { passive: true });
  if ('ResizeObserver' in window) {
    const ro = new ResizeObserver(() => syncTableWrap(wrap));
    ro.observe(scroller);
    const table = wrap.querySelector('table');
    if (table) ro.observe(table);
  }
}
window.addEventListener('resize', syncAllTables, { passive: true });
syncAllTables();

// The English markup also serves visitors without JavaScript.
const elements = [...document.querySelectorAll('[data-text]')];
const english = elements.map(el => el.innerHTML);
languageMenu(lang => {
  homeLangEpoch++;
  const text = translations[lang];
  for (const button of document.querySelectorAll('[data-copy]')) {
    clearTimeout(Number(button.dataset.copyTimer || 0));
    delete button.dataset.origLabel;
    delete button.dataset.copyTimer;
    button.classList.remove('copied');
  }
  document.querySelectorAll('[data-first]').forEach(el => {
    const value = FIRST[lang][el.dataset.first];
    if (el.id === 'hero-title') {
      const splitAt = value.indexOf('UnRattle');
      if (splitAt > 0) {
        const s1 = document.createElement('span');
        s1.className = 'hero-line';
        s1.textContent = value.slice(0, splitAt).trimEnd();
        const s2 = document.createElement('span');
        s2.className = 'hero-line';
        s2.textContent = value.slice(splitAt).trimStart();
        el.replaceChildren(s1, document.createTextNode(' '), s2);
        return;
      }
    }
    el.textContent = value;
  });
  elements.forEach((el, i) => {
    // Only static, bundled translations contain markup.
    el.innerHTML = text?.[el.dataset.text] ?? english[i];
  });
  for (const link of document.querySelectorAll('a[href^="playground/"]')) {
    if (link.hasAttribute('download')) continue;
    const url = new URL(link.href);
    url.searchParams.set('lang', lang);
    link.href = 'playground/' + url.search + url.hash;
  }
  const playgroundOrigin = lang === 'zh-CN' || lang === 'zh-TW' ? 'https://unrattle.pages.dev' : location.origin;
  for (const link of document.querySelectorAll('a[href^="playground/"]')) {
    if (link.hasAttribute('download')) continue;
    const url = new URL(link.href, location.href);
    url.searchParams.set('lang', lang);
    link.href = playgroundOrigin + '/playground/' + url.search + url.hash;
  }
  const note = document.getElementById('playground-note');
  if (note) {
    note.innerHTML = lang === 'zh-CN'
      ? 'Playground：<a href="https://unrattle.pages.dev/playground/">中国大陆访问更快的主入口</a> · <a href="https://unrattle.online/playground/">unrattle.online 备用</a> · <a href="https://wnzai.github.io/unrattle/playground/">GitHub Pages 备用</a>'
      : lang === 'zh-TW'
        ? 'Playground：<a href="https://unrattle.pages.dev/playground/">中國大陸訪問更快的主入口</a> · <a href="https://unrattle.online/playground/">unrattle.online 備用</a> · <a href="https://wnzai.github.io/unrattle/playground/">GitHub Pages 備用</a>'
        : 'Playground: <a href="https://unrattle.online/playground/">unrattle.online</a> · <a href="https://unrattle.pages.dev/playground/">pages.dev mirror (faster in mainland China)</a> · <a href="https://wnzai.github.io/unrattle/playground/">GitHub Pages mirror</a>';
    // Compact mirror names keep the three touch targets on one row.
    for (const link of note.querySelectorAll('a')) {
      const full = document.createElement('span');
      full.textContent = link.textContent;
      const short = document.createElement('span');
      short.textContent = link.hostname === 'wnzai.github.io' ? 'GitHub' : link.hostname.replace('unrattle.pages.dev', 'pages.dev');
      link.setAttribute('aria-label', link.textContent);
      link.replaceChildren(full, short);
    }
  }
  const hud = document.getElementById('hud-verdict');
  if (hud) hud.dataset.localized = text?.hudExact ?? 'Syntax converted';
  document.querySelector('.brand').href = './?lang=' + lang;
  document.title = 'UnRattle · ' + document.querySelector('h1').textContent;
  document.querySelector('nav').setAttribute('aria-label', 'UnRattle');
  document.querySelector('.term').setAttribute('aria-label', text?.start || 'Terminal session');
  syncAllTables();
  requestAnimationFrame(syncAllTables);
});
