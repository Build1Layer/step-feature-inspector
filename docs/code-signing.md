# Windows 代码签名与 SmartScreen

目标：让用户从 GitHub Releases 下载并安装时，尽量不出现“Windows 已保护你的电脑 / 未知发布者”提示。

## 结论先说

- **没有普遍可用、完全免费、能立刻消除 SmartScreen 的证书**。
- 自签名证书免费，但外部用户仍会看到风险提示，不适合公开发布。
- 对这个公开开源项目，最现实的免费路线是 **SignPath Foundation**：符合条件的 OSS 项目可免费获得由 SignPath Foundation 持有的 OV 级代码签名。
- 签名只证明“文件来自这个仓库的发布流程”。新签名身份仍可能需要积累 SmartScreen 信誉，首批用户可能仍看到提示；持续使用同一发布者身份签名后，提示会逐步减少。

## 方案对比

| 方案 | 费用 | 是否解决 SmartScreen | 备注 |
| --- | ---: | --- | --- |
| SignPath Foundation | 免费 | 按 OSS 审核；签名后逐步建立信誉 | 推荐。证书签发给 Foundation，发布者显示为 SignPath Foundation / Open Source Developer |
| Microsoft Store + MSIX | 免费自动签名 | Store 安装路径无 SmartScreen | 需要通过 Store 审核，且要改成 MSIX 分发，不是当前 GitHub exe 直装方案 |
| Azure Artifact Signing | 约 9.99 美元/月 | 签名后逐步建立信誉 | 组织仅限美国、加拿大、欧盟、英国；个人仅限美国、加拿大 |
| 商业 OV 证书 | 约 150～300 美元/年 | 签名后逐步建立信誉 | 全球可买，需要身份验证 |
| 商业 EV 证书 | 约 400 美元以上/年 | 自 2024 年起不再立即绕过 SmartScreen | 不建议只为绕过提示购买 |
| 自签名 | 免费 | 否 | 只适合测试或企业内托管信任 |

## 免费方案：申请 SignPath Foundation

### 1. 仓库需要满足的条件

依据 SignPath Foundation 条款，项目需要：

- 使用 OSI 批准的开源许可证。本仓库使用 MIT OR Apache-2.0。
- 不含恶意软件或潜在不需要程序。
- 不含专有代码；第三方组件需要 openly licensed 并有署名。
- 项目处于维护状态。
- 已经有可下载的发布版本。
- 功能有公开文档说明。
- 首页或下载页公开 **Code signing policy**；本仓库已经提供 `CODE_SIGNING_POLICY.md`。
- 所有有写权限的成员启用 MFA。
- 明确 Authors、Reviewers、Approvers 角色；每次签名由 Approver 人工批准。
- 声明隐私政策或无数据外传；本仓库的政策页已包含声明。

### 2. 申请步骤

1. 打开 `https://signpath.org/apply`。
2. 填写 GitHub 仓库：`https://github.com/Build1Layer/step-feature-inspector`。
3. 填写发布页：`https://github.com/Build1Layer/step-feature-inspector/releases`。
4. 填写代码签名政策页：`CODE_SIGNING_POLICY.md`。
5. 说明项目用途：STEP/STL 查看、候选特征提取、Excel 报告导出。
6. 说明第三方组件：`ATTRIBUTION.md`、`THIRD-PARTY-LICENSES.txt`。
7. 等待审核。SignPath Foundation 保留接受或拒绝申请的权利。

### 3. 审核通过后配置

在 SignPath 中完成：

1. 启用 `GitHub.com` Trusted Build System，并链接到项目。
2. 安装 SignPath GitHub App，只授权本仓库。
3. 创建 SignPath Project。
4. 创建 Signing Policy，例如 `release-signing`。
5. 创建 Artifact Configuration，例如 `windows-setup`，根元素必须是 zip-file，包含 `step-feature-inspector-setup.exe`。
6. 生成 API Token。
7. 在 GitHub 仓库 Settings → Secrets and variables → Actions 中添加：

   - `SIGNPATH_API_TOKEN`
   - `SIGNPATH_ORGANIZATION_ID`
   - `SIGNPATH_PROJECT_SLUG`
   - `SIGNPATH_SIGNING_POLICY_SLUG`
   - `SIGNPATH_ARTIFACT_CONFIG_SLUG`

本仓库的 `.github/workflows/release.yml` 已经从本仓库源码构建 exe（`cargo build -p step-feature-inspector --release --locked`），满足 SignPath 对可验证构建的要求。SignPath 签名步骤默认关闭，等审核与配置完成后再启用。

启用签名前需要同时满足：

1. 申请 SignPath Foundation 并通过审核；
2. 在仓库 Variables 中设置 `SIGNPATH_SOURCE_ALIGNED=true`；
3. 配置上面列出的 SignPath Secrets。

满足后，推送新的 `v*` tag 即可自动：

1. 从本仓库源码构建检查器 exe；
2. 构建带桌面快捷方式的安装器；
3. 提交给 SignPath 签名；
4. 等待 Approver 在 SignPath 面板批准；
5. 用签名后的 `step-feature-inspector-setup.exe` 替换发布包；
6. 上传到 GitHub Release。

## 当前状态

源码闭包已经迁入本仓库：原检查器的全部内部 crate、资源、`solidcore` 内核和 vendor patch 都在此仓库内，`cargo build -p step-feature-inspector --release --locked` 可以从零构建出与原版一致的 exe。发布流程已经能生成带桌面快捷方式的 Windows 安装器。安装包仍是未签名状态，用户首次运行可能看到 SmartScreen 提示。要真正接入 SignPath，需要申请 SignPath Foundation、配置 Secrets 和 `SIGNPATH_SOURCE_ALIGNED=true`。

## 关于 Microsoft Store 免费自动签名

如果把应用改成 MSIX 并提交 Microsoft Store，Store 会在认证后自动重新签名，安装路径通常没有 SmartScreen 提示。但这条路需要：

- Microsoft Store 开发者账号；
- 把当前 Win32 exe 改造成 MSIX；
- 遵守 Store 审核与桌面快捷方式限制；
- 分发入口从 GitHub Release 变为 Store。

当前项目优先保持 GitHub Release 直接下载，因此先走 SignPath Foundation。
