# 同类项目提示词整理与可添加清单

整理自之前调研的 GitHub 同类项目。这些项目大多把提示词当作**用户数据**，仓库本身只附带少量示例或"编写规范"，所以下面按三类整理：可直接改写成模板的**示例提示词**、可借鉴的**提示词模式/规则**、以及**功能特性**（已实现/待评估）。

> 来源均为开源项目，提示词文本只作参考与改写，不逐字复制；如需商用请注意各自许可证（prompt-buddy 为 AGPL-3.0，promptclip 为 AGPL-3.0，prompt-library 为 MIT）。

## 1. 可直接改写成模板的示例提示词

来源：`R4YGULAR/prompt-buddy` 的 `src/App.tsx` 中 `DEFAULT_PROMPTS`（6 条，英文）。下面给出中文改写版，适合放进我们的「技能 / 编程开发」分组。

| 建议文件名 | 标题 | 提示词（中文改写） | 建议分类 |
| --- | --- | --- | --- |
| `Debug根因分析.md` | Debug 根因分析 | 列出这个 Bug 最可能的 5～7 个根因，按可能性排序；针对最可能的 1～2 个给出修复尝试，并加上适当的日志。不要客套，直接给可执行步骤。 | 编程开发 |
| `代码逐段讲解.md` | 代码逐段讲解 | 详细解释这段代码：它的目的、运行流程、潜在边界情况，以及可以改进的地方。按"概述 → 流程 → 边界 → 改进"输出。 | 编程开发 |
| `重构为可维护代码.md` | 重构为可维护代码 | 重构这段代码，使其更易读、易维护、性能更好。遵循最佳实践，并逐条说明你改了什么、为什么改。 | 编程开发 |
| `补全单元测试.md` | 补全单元测试 | 为这段代码编写完整的单元测试，覆盖正常场景、边界值和异常场景，使用合适的测试模式，并说明每个用例的意图。 | 编程开发 |
| `性能瓶颈分析.md` | 性能瓶颈分析 | 分析这段代码的性能瓶颈，给出具体的优化建议和示例代码，并说明每项优化可能带来的可读性取舍。 | 编程开发 |
| `补充错误处理.md` | 补充错误处理 | 给这段代码加上完整的错误处理：包括异常捕获、日志输出和对用户友好的错误信息，不改变原有业务逻辑。 | 编程开发 |

> 我们现有模板里已有「Bug 定位分析 / 代码审查助手 / 单元测试生成」，新增时建议优先补 **代码逐段讲解、重构为可维护代码、性能瓶颈分析、补充错误处理** 这 4 条，避免重复。

## 2. 可借鉴的提示词模式 / 规则

来源：`Lesterhr/ai-promptbook-v2` 的 `Guidelines/llm_prompt_mode_triggers.md`。它指出**措辞会隐式切换编码模型的行为模式**，可整理成一组「模式触发词」模板：

| 建议模板 | 触发词（英文原文 → 中文） | 行为倾向 |
| --- | --- | --- |
| 最小改动模式 | `Fix with minimal changes` / `Minimal diff only` / `Preserve API` → 只修 Bug、最小 diff、保留接口 | 保守修改，优先语法正确 |
| 重构 / 架构模式 | `Refactor` / `Improve architecture` / `Make this production-ready` → 重构、改进架构、生产可用 | 结构改动更大，警惕过度设计 |
| 约束驱动模式 | `Must` / `Do not change X` / `Constraints:` → 必须、不得改动 X、约束条件 | 严格合规，降低创造性 |
| 快速方案模式 | `Quick solution` / `Avoid overengineering` → 快速方案、避免过度设计 | 直接、容忍捷径 |
| 教学解释模式 | `Explain` / `Step by step` / `I am new to X` → 解释、逐步、我是新手 | 详细、概念化 |
| 性能优化模式 | `Optimize` / `Performance critical` / `Reduce allocations` → 优化、性能关键、减少分配 | 算法级改动，可能牺牲可读性 |
| 企业安全模式 | `Robust` / `Defensive coding` / `Handle edge cases` → 健壮、防御式编码、处理边界 | 额外校验与守卫 |

文档里还给出一个专家级通用模板，很适合作为一条模板：

```
[目标]。约束：[规则]。优先：[倾向]。避免：[反模式]。
```

例如：`修复这个 Bug 且只做最小改动。约束：保留现有 API，不重构。优先：语法正确、日志充分。避免：架构调整。`

**建议**：在「模式」分组下新增 3～4 条（最小改动、重构、约束驱动、企业安全），其余作为文档保留即可。

## 3. 占位符语法（我们已实现，可扩展）

来源：`wbgcoding/Prompt-Saver` `docs/help.md`、`samzong/prompts` README。

| 语法 | 含义 | 我们当前状态 |
| --- | --- | --- |
| `{?Name}` | 复制时弹窗填写 | 已支持等价的 `{{变量}}` / `{?变量}` |
| `{?Name=默认值}` | 带默认值 | 未支持（可在填充弹窗中预填） |
| `{?Name\|A, B}` | 下拉选项 | 未支持 |
| `{?@date}` / `{?@time}` / `{?@clipboard}` | 自动填充日期/时间/剪贴板 | 未支持 |

**建议**：优先加「默认值 + 下拉选项」，投入产出比最高；自动填充可后续再做。

## 4. 功能特性对照（已实现 / 待评估）

| 特性 | 来源项目 | 我们状态 |
| --- | --- | --- |
| 悬停展开 / 一键复制 / 自动粘贴 | Prompt-Saver、prompt-buddy、samzong/prompts | 已实现 |
| 模糊搜索与智能排序 | samzong/prompts、Prompt-Saver | 已实现模糊匹配，排序未做（可按使用次数排） |
| 每模板独立全局热键 | Prompt-Saver | 已实现 |
| 占位符填充 | Prompt-Saver、samzong/prompts | 已实现（无默认值/下拉） |
| 剪贴板历史 | Prompt-Saver | 已实现（本地 50 条） |
| Markdown 文件夹同步 | Prompt-Saver | 我们本身就是 Markdown 目录，天然具备 |
| 使用次数 / 最近使用排序 | samzong/prompts、Prompt-Saver | 未实现，可在历史统计基础上加 |
| AI 生成 / 增强提示词 | prompt-buddy PRO | 需接外部模型，暂不建议 |
| 截图 / 录屏 / OCR | Prompt-Saver | 超出当前定位，不建议 |

## 5. 推荐添加优先级

1. **高**：补 4 条编程类模板（代码讲解、重构、性能、错误处理）——用户需求最直接
2. **高**：补 3～4 条「模式」模板（最小改动、重构、约束驱动、企业安全）——来自 ai-promptbook-v2 的规则整理
3. **中**：占位符默认值与下拉选项
4. **中**：按使用次数排序（基于已有的剪贴板历史）
5. **低**：AI 生成/增强、截图录屏等重型功能——不建议加入

---

原始出处：

- `https://github.com/R4YGULAR/prompt-buddy` — `src/App.tsx` 中 `DEFAULT_PROMPTS`
- `https://github.com/Lesterhr/ai-promptbook-v2` — `Guidelines/llm_prompt_mode_triggers.md`
- `https://github.com/wbgcoding/Prompt-Saver` — `docs/help.md`
- `https://github.com/samzong/prompts` — README「Smart Variable System / Use Cases」
