---
slug: "cli"
title: "CLI 参考"
description: "Bluefox CLI 完整指南：涵盖命令、块地址、输出格式、配置及退出码。"
section: "参考"
order: 2
---

`bluefox` 是 Bluefox 的命令行工具。它可以新建 Word (`.docx`) 文件，读取和编辑已有文件，把文件转换为 PDF 或 PNG，并逐页比较两个文件。它还可以检查文件结构、在浏览器中提供本地预览，`bluefox mcp` 则把它作为面向编程代理的 MCP 服务器运行。相同的输入总会得到相同的输出，因此可以用于脚本和 CI。

本页列出所有命令并附有示例，接着说明块地址和输出格式，最后列出退出码。块地址是 `p12` 或 `t2/r4/c1` 这样的名称，指向文档中的一个段落、表格、行或单元格。

## 命令

| 命令 | 用途 |
| --- | --- |
| `bluefox new <file>` | 创建有效的空白 `.docx` 文档（`--page letter` 或 `a4`） |
| `bluefox read <file>` | 输出段落和表格及其块地址（`--at <addr>`） |
| `bluefox edit <file>` | 精准应用 JSON 编辑列表，同时完整保留未修改的文档包 XML |
| `bluefox convert <file>` | 将页面导出为 PDF（`--to pdf`）或 PNG（`--to png --dpi 144 --pages 1-3`） |
| `bluefox diff <a> <b>` | 渲染两个文件并报告发生变化的精确页面区域 |
| `bluefox check <file>` | 校验 OOXML 架构、引用关系及文档包完整性 |
| `bluefox config` | 显示当前生效的排版、打印机、时区与字体设置 |
| `bluefox serve` | 为磁盘上的文档启动本地 Bluefox Docs 浏览器预览服务 |
| `bluefox mcp` | 通过 stdio 将 `bluefox` 命令暴露为 Model Context Protocol 工具 |
| `bluefox skill` | 输出或安装面向 AI 编程代理的 Bluefox 技能指南 |
| `bluefox update` | 检查或安装最新发布的 CLI 版本 |

## 常用示例

```sh
# 将整个文档转换为 PDF
bluefox convert report.docx --to pdf --outdir out

# 将第 2 至第 4 页渲染为 144 DPI 的 PNG 图像
bluefox convert report.docx --to png --pages 2-4 --dpi 144 --outdir out

# 仅以 JSON 格式检查第二个表格
bluefox read report.docx --at t2 --format json

# 对两个版本进行视觉对比，若任意页面存在差异则以退出码 1 退出
bluefox diff v1.docx v2.docx --outdir diff-out

# 在单次运行中覆盖某项排版配置值
bluefox convert report.docx --to pdf --set printer.dots_per_inch=1200
```

## 块地址

文档正文中的每个段落、表格、行和单元格都拥有从 1 开始计数的地址：

```text
p12                  正文中的第 12 个段落
t2                   正文中的第 2 个表格
t2/r4/c1             第 2 个表格中第 4 行第 1 列的单元格
t2/r4/c1/p1          该单元格内的第 1 个段落
t2/r4/c1/t1/r1/c1/p1 单元格内嵌套表格中的段落
```

语法定义：

```text
block = "p" N | "t" N ["/r" N ["/c" N ["/" block]]]
```

所有参数标志（例如 `--pages 1-3`）及输出结果中的页码同样从 1 开始计数。

## 输出格式（`--format`）

数据始终写入 `stdout`；提示、警告和错误信息则输出至 `stderr`。

| 模式 | 行为 |
| --- | --- |
| `human` | 人类易读的文本行；在交互式终端中默认启用 |
| `agent` | 带表头行、不截断的制表符分隔值；当检测到代理环境变量（如 `CLAUDECODE`、`CODEX_SANDBOX`、`CURSOR_AGENT`、`GEMINI_CLI`、`AI_AGENT` 等）时自动选用 |
| `json` | 在 `stdout` 输出单个 JSON 值，在 `stderr` 输出 JSON 行格式的警告/错误 |
| `quiet` | 仅输出地址或写入的文件路径，每行一条，不显示警告 |

## 退出码

| 退出码 | 含义 |
| --- | --- |
| `0` | 执行成功 |
| `1` | `diff` 发现有变更、新增或删除的页面，或 `check` 报告了错误 |
| `2` | CLI 用法、参数标志、页码范围或地址无效 |
| `3` | 无法读取输入文件 |
| `4` | 输入不是有效的 `.docx` 文档包或无法完成排版 |
| `5` | 在未内置开源字体的构建中未找到任何字体 |
| `6` | 无法读取 `--fonts` 指定的文件夹 |
| `7` | 输出文件已存在且未传入 `--overwrite` |
| `8` | 无法写入输出文件或文件夹 |
| `9` | `--pages` 引用的页码超出了文档总页数 |
| `10` | `--at` 指定的块地址在文档中不存在 |
| `11` | PDF 或 PNG 渲染失败 |
| `12` | 排版配置文件或字体环境加载失败 |
| `13` | 编辑列表不是有效的 JSON 或包含无效操作 |
| `14` | 编辑无法应用，或生成的文档无法打开 |
| `15` | 超出安全限制（例如 `--dpi` 大于 600） |
| `16` | 请求的路径超出 `--allow` 允许的文件夹范围 |
| `17` | 网络请求或版本下载失败 |
