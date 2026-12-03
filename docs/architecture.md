# 架构

## 边界

本仓库是一个独立的桌面工具，不是某个 CAD 应用的插件或子模块。上游 monorepo 只作为代码来源参考，不被修改或依赖。

```text
apps/desktop  ->  crates/view  ->  crates/model  ->  crates/brep  ->  vendor/brep-*  ->  vendor/solidcore
                        |              |
                        +-> crates/report <- crates/features <----+
```

- `apps/desktop`：只负责 eframe 启动与窗口标题。
- `crates/view`：egui 界面、轻量三角网格视口、统计图表；不接触命令注册表。
- `crates/model`：文件发现、单文件文档、批量分析调度（有界并行，最多 8 个 worker）。
- `crates/features`：候选特征分类、球面/自由曲面补充、孔型推断；只调用 `brep` 的公开 API。
- `crates/report`：`rust_xlsxwriter` 生成两张工作表。
- `crates/brep`：STEP/STL 加载，输出 `LoadedBody`（精确 B-rep + 一次生成的显示网格）。
- `vendor/brep-*`、`vendor/solidcore`：从上游 MIT OR Apache-2.0 几何栈抽离的 B-rep 基础。

依赖方向单向向下。上层 crate 不得直接引用 `vendor/*` 的内部类型；需要时通过 `inspector-brep` 重导出。

## 数据流

1. `discover` 递归扫描路径，深度上限 8、文件数上限 2000，按扩展名过滤并去重。
2. 选中文件时 `Document::open` 调用 `load_step` 或 `load_stl`，得到带显示网格的实体。
3. “识别特征”时每批最多 8 个并发任务；每个任务完成导入、分类、丢弃 B-rep，只保留 `Analysis`。
4. `Analysis` 同时驱动右侧面板、图表弹窗和 Excel 导出。
5. 单个文件失败被记录为 `FileStatus::Failed`，不中断批处理。

## 刻意排除

- 完整 CAD 命令注册表与引擎会话。
- MCP 服务、代理聊天、装配、钣金、草图约束。
- 完整 CAD 编辑器 UI、面板宿主、网页端、OCCT 实验。
- 演示视频、大截图、测试语料库。

## 命名

产品中文名为“STEP查看及特征提取器”，技术标识为 `step-feature-inspector`。除 `NOTICE`、`ATTRIBUTION.md`、`THIRD-PARTY-LICENSES.txt` 与许可证文本外，仓库中不得出现上游产品名称；CI 会审计这一点。
