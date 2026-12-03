# STEP查看及特征提取器

一个独立的桌面工具：打开单个 STEP/STL 文件或批量扫描文件夹，在 3D 视图中查看模型，识别孔、凸台、圆角、倒角、球面与自由曲面候选特征，并导出汇总/明细 Excel 报告。

## 下载 Windows 版

打开[最新发布页](https://github.com/Build1Layer/step-feature-inspector/releases/latest)，优先下载 `step-feature-inspector-setup.exe`。安装器会把程序安装到当前用户目录，默认创建桌面快捷方式和开始菜单入口，并提供卸载入口。

也可以下载 `step-feature-inspector-windows-x86_64.zip`，解压后运行 `step-feature-inspector.exe`。

发布包中也提供带版本号的同名压缩包，方便固定版本使用。Windows SmartScreen 与代码签名说明见 [`docs/code-signing.md`](docs/code-signing.md)；仓库的公开签名政策见 [`CODE_SIGNING_POLICY.md`](CODE_SIGNING_POLICY.md)。

## 功能

- STEP（`.step` / `.stp`）与 STL（`.stl`）文件查看；拖拽打开、文件夹递归发现。
- 基于精确 B-rep 曲面的候选特征识别：孔、凸台、圆角、倒角、球面；自由曲面作为弱信号单独报告。
- 孔型启发式推断（通孔、盲孔、沉孔、未知），保守处理无法确定的情况。
- 批量分析、失败隔离、按特征总数排序的汇总表与逐特征明细表。
- 轻量轨道相机视口：左键旋转、右键平移、滚轮缩放；实体/X 光两种显示方式。
- 特征统计柱状图与饼图，支持“全部模型 / 当前选中模型”两种统计范围。

所有识别结果都是**候选**：规则是保守启发式，用于产品开发排期参考，不声明零件的实际加工方式。

## 构建与运行

需要 Rust 1.95 或更新版本（仓库固定工具链为 1.99.1）。

```sh
cargo build --release -p step-feature-inspector
cargo run --release -p step-feature-inspector
```

Windows 下可执行文件位于 `target/release/step-feature-inspector.exe`。

运行测试：

```sh
cargo test --workspace
```

## 使用

1. 点击“打开文件”或“打开文件夹”，也可以直接把 STEP/STL 文件拖到窗口。
2. 左侧列表选择文件，中间视图显示模型，右侧显示该文件的特征统计。
3. 点击“识别特征”批量分析所有已发现文件。
4. 点击“分析图表”查看柱状图和饼图。
5. 点击“导出 Excel”选择保存位置，生成两张工作表：
   - **汇总**：每个文件一行，按特征总数降序，含各类型数量、警告数与错误。
   - **明细**：每个特征分组一行，含实体、类型、尺寸、深度、出现次数、面编号、孔型与置信度。

STL 没有解析曲面，只能查看，不会参与特征识别；其分析结果会标记为失败并写入报告。

## 特征识别规则

| 类型 | 规则 |
|---|---|
| 孔（bore） | 圆柱面且内壁朝向材料内部；导入器在接缝处拆开的壁会合并；覆盖不足 90% 圆周的带不算孔。 |
| 凸台 | 圆柱面且外壁朝向材料外部。 |
| 圆角 | 环面，或圆柱面上覆盖不足 90% 圆周的圆带。 |
| 倒角 | 半角不超过 60° 的锥面（过陡的锥面忽略）。 |
| 球面 | 从精确曲面中补充的解析球面。 |
| 自由曲面 | B-rep 中无解析曲面的面（放样、扫掠、导入曲面片），按实体分组，只作弱信号。 |

孔型是孔的属性而非独立特征，不额外计入特征总数。特征总数 = 孔 + 凸台 + 圆角 + 倒角 + 球面。

## 架构

```text
apps/desktop        桌面入口（eframe / egui）
crates/view         界面外壳、轻量视口、图表
crates/report       Excel 汇总与明细导出
crates/model        文件发现、文档模型、批量分析调度
crates/features     精确曲面特征分类与孔型推断
crates/brep         STEP / STL 加载、B-rep 与显示网格
vendor/*            B-rep 基础栈（从上游 MIT OR Apache-2.0 代码抽离）
```

模块边界与数据流见 [docs/architecture.md](docs/architecture.md)，详细使用说明见 [docs/usage.md](docs/usage.md)。

项目不依赖命令注册表、MCP、装配、钣金、完整 CAD 编辑器 UI 或 OCCT。

## 许可证与署名

本项目采用 MIT OR Apache-2.0 双许可证（`LICENSE-MIT`、`LICENSE-APACHE`）。

B-rep 基础栈抽离自上游 CAD 项目的几何内核代码，遵循其 MIT OR Apache-2.0 许可；`solidcore` 是 NVIDIA SMLib 的纯 Rust 移植，采用 Apache-2.0 许可。上游名称仅保留在法律与署名文件中，见 `NOTICE`、`ATTRIBUTION.md` 与 `THIRD-PARTY-LICENSES.txt`。代码、文档和界面中不含上游产品命名。

本项目与任何商业 CAD 厂商无关。
