# OopsLauncher（Rust + GPUI 原生重构）

[OopsLauncher](https://github.com/object-1ve/OopsLauncher) 的原生重写版：去掉 Tauri / WebView / Vue 运行时，用 Rust + [GPUI](https://gpui.rs/) 直接绘制桌面界面，并复用原有数据目录与 SQLite 表结构。

## 功能

- **启动器**：自定义分类（新建 / 重命名 / 上移下移 / 删除）、启动项拖拽到分类（自定义分类间移动、开始菜单复制，保留打开次数/备注/置顶）、置顶、打开次数与最近打开、按名称 / 打开次数 / 创建时间排序，按类型 / 首字母分组
- **系统图标**：通过 Windows Shell (`IShellItemImageFactory`) 批量后台提取 `.exe`、`.lnk`、文件夹与打包应用（AppsFolder）图标，裁剪透明留白后缓存
- **开始菜单扫描**：扫描当前用户与全用户开始菜单 `.lnk`（保留快捷方式参数、按参数去重）并枚举 UWP/打包应用
- **文件添加**：拖拽文件 / 文件夹到窗口、原生文件 / 文件夹选择器；右键启动项可编辑显示名、启动参数与备注，复制 / 移动到其他分类
- **资源管理器**：本机磁盘与目录浏览、前进后退 / 上级 / 刷新、可编辑地址栏、收藏路径、列表与网格视图、列排序、新建文件 / 文件夹、F2 重命名、移到回收站、复制 / 剪切 / 粘贴、计算文件夹大小（缓存到 `folder_sizes`）
- **全局搜索**：`Tab` / `Ctrl+F` 打开，空查询显示最近打开；支持名称、文件名、备注、路径匹配，`↑↓` 选择，`Enter` 打开
- **主题与设置**：浅色 / 深色主题、强调色、图标大小、网格 / 列表布局、侧边栏宽度、窗口透明度、启动项圆角 / 间距 / 内边距 / 字号 / 行高、最近记录数量
- **系统集成**：单实例（再次启动会唤回已有窗口）、系统托盘图标（左键显示/隐藏，右键显示/退出）、登录计划任务自启动（兼容原任务名 `OopsLauncher`）、全局快捷键（显示/隐藏、复制时间、通知测试）、原生系统通知气泡、隐藏任务栏图标、关闭时隐藏到托盘、启动后隐藏（`--minimized`）
- **数据兼容**：沿用 `%APPDATA%\com.oopslauncher.app` 下的 `oopslauncher.db` / `settings.json` / `launcher_state.json`，原 Tauri 版的启动项、分类、收藏与设置可直接读取

## 运行与构建

```bash
cargo run
cargo test --lib
cargo build --release
```

可用环境变量 `OOPSLAUNCHER_DATA_DIR` 指向隔离的数据目录进行测试。

## 常用快捷键

| 快捷键 | 功能 |
| --- | --- |
| `Tab` / `Ctrl+F` | 打开全局搜索 |
| `Alt+Shift+Q` | 显示 / 隐藏主窗口（可在设置中修改） |
| `Alt+T` | 复制当前时间 `YYYY-MM-DD_HH-MM-SS` |
| `Ctrl+Alt+N` | 应用内通知测试 |
| `F2` / `Delete` | 资源管理器中重命名 / 移到回收站 |
| `Ctrl+C` / `Ctrl+X` / `Ctrl+V` | 资源管理器复制 / 剪切 / 粘贴 |
| `Alt+←` / `Alt+→` / `Alt+↑` | 资源管理器后退 / 前进 / 上一级 |

## 结构

```text
src/
  main.rs            GPUI 窗口入口
  model.rs           数据模型与设置结构
  storage.rs         SQLite / JSON 持久化与兼容迁移
  platform.rs        Windows Shell、启动、文件操作、自启动、窗口辅助
  icon.rs            Shell 系统图标提取与缓存
  hotkeys.rs         全局快捷键线程（RegisterHotKey）
  tray.rs            Windows 系统托盘图标与右键菜单线程
  single_instance.rs 单实例命名事件守卫与唤回信号
  theme.rs           浅色 / 深色主题与输入框调色板
  input/             单行文本输入控件（IME、选择、剪贴板、右键菜单、光标闪烁）
  app/
    mod.rs           应用状态、选择器、排序/分组、搜索、图标队列
    actions.rs       启动、添加、分类与文件操作
    explorer_actions.rs / explorer.rs   资源管理器逻辑与视图
    context_menu.rs / overlays.rs / dialogs.rs / settings.rs   浮层与设置
    shell.rs / titlebar.rs / sidebar.rs / library.rs   主界面布局
```

## 图标

`assets/icon.svg` 是矢量 Logo 源文件（蓝色渐变圆角底板 + 白色环形轨道 + 金色启动箭头），`assets/icon.png` 与 `assets/icon.ico` 由其渲染生成，用于窗口标题栏、关于页与 Windows 可执行文件图标。

## 与原版的差异

- 在线自动更新 / 内置安装器链路未移植：当前项目没有独立的发布仓库与更新清单，原 Tauri 版的 Release 安装包也不适用于此原生二进制。其余本地功能（含单实例、托盘、自启动、全局快捷键、开始菜单扫描、资源管理器与系统通知）已对齐。
- 主题使用原生双预设配色与强调色，不再暴露原版的逐项 CSS 颜色/连续色相滑杆；原版 `settings.json` 中的启动项圆角、间距、内边距、字号与行高仍会被读取并可在外观设置中调整。

## License

MIT
