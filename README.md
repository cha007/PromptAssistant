# PromptAssistant（Tauri + Rust）

一个常驻置顶的桌面提示词助手。默认收起成一条可拖动的小长条，鼠标悬停即展开成左右分栏菜单；模板以普通 Markdown 文件保存在本地，可直接用任何编辑器修改。

## 功能

- **横版菜单条**：默认只显示一条横向菜单条，含「模式 / 专家 / 技能 / 截图」四个入口和设置按钮，空白处可拖动窗口
- **宽度可保存**：直接拖动窗口边缘调整宽度即可，宽度会自动保存到本地设置，重启后保持
- **悬浮弹出**：只有鼠标悬浮到某个菜单项时，才在该入口下方弹出模板列表面板；移出窗口后自动收起，点击菜单项也可固定弹出
- **一键复制**：点击模板即复制到剪贴板；`Ctrl+Enter` 复制并自动粘贴到当前输入框
- **拖动排序**：拖动列表项左侧头像可上下调整顺序，顺序保存到模板目录的 `.order.json`
- **快速修改**：列表项悬停出现 ✎，点击进入编辑视图，可改标题、分类、标签和正文，`Ctrl+S` 保存
- **设置**：点击顶栏 ✦ 星星（或 `Ctrl+,`）打开；可切换主题色（预设色板 + 自定义取色）和窗口透明度，设置保存在本地配置文件中
- **拖动**：收起小长条的空白区域和展开后的标题栏都可以拖动窗口
- **全局热键**：显示 / 隐藏窗口（优先 `Alt+Shift+A`，被占用时依次尝试 `Alt+Shift+T` 等，界面会显示实际生效的热键）；托盘图标可唤回、截图、打开模板目录、退出
- **截图**：横版菜单「截图」入口与托盘菜单「截图（复制到剪贴板）」均隐藏面板后模拟按下 `Ctrl+Shift+A`，触发你系统里已绑定该热键的截图工具（如微信 / 钉钉 / Snipaste 等，需在系统中自行绑定），图片进剪贴板后可直接粘贴给 AI。原「历史」入口及复制历史功能已移除
- **置顶**：📌 按钮可切换置顶状态
- 模板存为 Markdown（带 frontmatter），目录：`templates/`

## 分组与模板分类的对应关系

左侧菜单是展示用分组，对应 `templates/` 下的分类文件夹：

| 菜单 | 对应分类 |
| --- | --- |
| 模式 | 效率工具、写作润色 |
| 专家 | 角色设定 |
| 技能 | 编程开发 |

如需改映射，编辑 `ui/app.js` 顶部的 `GROUPS` 常量即可。

## 运行

需要 Rust 工具链和 WebView2（Windows 10/11 一般已自带）。

```bat
run.bat
```

或手动：

```bat
cd src-tauri
cargo run
```

首次运行会下载并编译依赖，约需几分钟。

## 打包

一键编译并输出到 `dist/` 目录（含 exe、templates、README）：

```bat
build.bat
```

或手动：

```bat
cd src-tauri
cargo build --release
```

生成的 exe 在 `src-tauri/target/release/PromptAssistant.exe`。发布时把项目根目录的 `templates/` 文件夹复制到 exe 同级目录，程序会优先读取 exe 旁边的模板目录。若需要安装包，可安装 Tauri CLI 后执行 `cargo tauri build`。

设置文件保存在系统应用配置目录（`%APPDATA%\com.local.promptassistant\settings.json`）。

## 模板文件格式

`templates/` 下任意层级的 `.md` 文件都会被读取，例如：

```markdown
---
title: 中文表达润色
category: 写作润色
tags: [润色, 写作, 中文]
description: 在不改变原意的前提下让中文更清晰有力
updated: 2026-11-28
---

请润色下面的文字……
```

- `category` 省略时使用所在文件夹名
- `tags`、`description` 可省略
- 正文中的 `{{变量名}}` 只是普通文本，选中模板编辑时替换即可

## 快捷键（窗口内）

| 快捷键 | 作用 |
| --- | --- |
| `Ctrl+K` | 聚焦搜索框 |
| `Ctrl+,` | 打开 / 关闭设置 |
| `Ctrl+Enter` | 复制当前模板并粘贴到输入框 |
| `Ctrl+S` | 保存编辑 |
| `Esc` | 返回列表 / 收起窗口 |

## 目录结构

```
templates/          模板 Markdown 文件（可自由增删分类文件夹），.order.json 保存拖动排序结果
ui/                 前端界面（index.html / styles.css / app.js）
src-tauri/src/      Rust 后端（main.rs 命令、托盘、热键、设置；templates.rs 解析）
src-tauri/icons/    应用图标（由 scripts/make-icon.js 生成）
scripts/make-icon.js 图标生成脚本
```
