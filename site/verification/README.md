# word_frequency 首访实测

从 `5b3154e`（origin/main）测起。无头 Chrome 159，截图为相同宽度、820px 高、1×、浅色。Playground 的改前图通过原入口手选同一官方示例，改后图从首页点击运行，直接显示结果。

| 页面 | 360 × 820 | 1280 × 820 |
| --- | --- | --- |
| 首页 | [改前](before-home-360.png) · [改后](after-home-360.png) | [改前](before-home-1280.png) · [改后](after-home-1280.png) |
| Playground | [改前](before-playground-360.png) · [改后](after-playground-360.png) | [改前](before-playground-1280.png) · [改后](after-playground-1280.png) |

[16/32px 图标对比](icon-16-32.png)中，金属纹理在 16px 难辨。网站和 Playground 用仓库已有的扁平标记，延续原有轮廓。

- 360px 用 Chrome 触控输入打开首页示例并切换 Rattle、Rust、迁移报告和 Cargo 清单。1280px 用鼠标打开同一流程，并列显示源码和输出。两个宽度都验证了键盘 Tab、减少动态效果和页面无横向溢出，并分别覆盖亮色、暗色。
- 两个宽度都拦截了实际 WASM 请求，确认失败后仍能查看源码、下载随站点提供的示例 Cargo ZIP，以及在保留编辑的情况下重试成功。八种语言都通过示例转换和拒绝报告检查。
- Service Worker 接管后断开 Chrome 网络并重新载入。1280px 用 Chrome 文件拖放协议将含官方源码的真实 ZIP 拖入页面，离线转换并下载 Cargo ZIP。首次在线下载、断网拖放导出和缓存中的备用 ZIP 均用 `cargo run --offline --quiet` 验证，stdout 与官方夹具的 `expected.txt` 逐字节一致。
- 示例转换在浏览器完成。运行生成的 Rust 需要本机 Cargo。首次打开 Playground 需要加载资源，缓存就绪后可离线使用。缓存更新会等旧 Playground 标签页关闭，以保留手头编辑。此次测试覆盖浏览器，未在手机实机或独立 Android APK 上实测。

操作展示参考了 [mu](https://usemu.dev/) 的真实流程，设备入口参考了 [skyphone](https://github.com/qybaihe/skyphone)。网站沿用 UnRattle 的品牌和仓库素材。
