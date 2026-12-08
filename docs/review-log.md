# 审查记录

> 每一轮审查的发现、主 Agent 的判断（同意 / 部分同意 / 不同意）与处理结果都必须留痕，无论是否采纳。
> 实现 Agent：`pi`（deepseek-flash）；审查 Agent：`agy`（Gemini 4 Neon medium）。

## 阶段 1 · 第 1 轮

- 实现交接：`.agent-handoff/s1-implement.md`
- 实现方自检：`npm run build` PASS；四态、键盘焦点、reduced-motion、对比度自检通过；`impeccable detect --changed` 在新增文件上 0 发现（仅命中旧 `FeixunOrbFx.css` 与 `docs/fx_reference/` 参考文件，均不在本阶段范围）。
- 主 Agent 复核：构建复跑 PASS（Windows node）。**主 Agent 无法查看图片**（模型不支持图像输入），视觉判断全部依赖审查 Agent 的截图审阅与实现方的几何自检，此限制已向用户披露。

### 审查执行记录

| 审查 | Agent | 实际模型 | 报告 | 备注 |
| --- | --- | --- | --- | --- |
| 1-A | agy | Gemini 4 Hydrogen (medium) | `.agent-handoff/s1-review-hydrogen.md` | **误配置**：按路由规范传 `--model "Gemini 4 Neon" --effort medium`，但本机 agy 1.5.14 的模型 ID 是 `gemini-4-neon-medium`，未匹配后回退到 Hydrogen。结论不作为权威，仅作交叉参考。 |
| 1-B | agy | Gemini 4 Neon (medium) | `.agent-handoff/s1-review.md` | 改用 `--model gemini-4-neon-medium` 重新独立审查，**本轮权威结论**。18 条：1 blocker / 5 major / 8 minor / 4 nit。 |

### 发现与判断（权威审查 1-B）

| # | 严重度 | 问题 | 判断 | 理由 | 处理 |
| --- | --- | --- | --- | --- | --- |
| 1 | blocker | 失败态/加载态拦截全部路由，「查看历史消息」与侧栏导航实际失效 | 同意 | loading 页自己提供了「查看历史消息」动作，但点击后内容区被锁死，属功能缺陷 | 修复：历史消息页在加载/失败态可进入；其余页面显示各自的加载/空/错误状态 |
| 2 | major | ScoreArc 弧线起笔与主数字 88.4 几何重叠，960 宽更明显 | 同意 | 评分弧是首屏签名元素，压字是可见缺陷；1-A 也独立指出该组件在 960 下横向压缩 | 修复：调整弧线几何或读数定位；去掉 `preserveAspectRatio="none"`；补 `Number.isFinite`；分数改用统一格式化 |
| 3 | major | 总览与 loading 页把含未装备声骸的 `backpack.length` 标为「装备声骸」 | 同意 | 数据口径与标签不符；1-A 独立指出同一问题 | 修复：统计已装备件数；背包总量如需展示用独立标签 |
| 4 | major | 「查看止损建议」用了次要按钮，违反 FIRST VIEWPORT 与 §8.2 | 同意（附条件） | 契约指定它为主要操作，主要按钮须荧黄实底；但无待处理项时不应出现主要按钮 | 修复：`pendingCount > 0` 时 primary，否则 secondary；整屏只保留这一个主要按钮 |
| 5 | major | Avatar 失败态不随 src 重置，切换角色后永久停留在占位 | 同意 | 同一 `Portrait` 已实现重置，`Avatar` 遗漏，属真实缺陷 | 修复：src 变化重置 failed 或 `key={src}` |
| 6 | major | 顶栏下拉：选中后焦点跌到 body、Tab 移出不关闭、展开时 Tooltip 叠压菜单 | 同意 | 键盘可达性与遮挡都是实际可用性问题；1-A 也指出 Tooltip 叠压 | 修复：选中回焦触发器、焦点移出关闭、展开时抑制 Tooltip |
| 7 | minor | 禁用态下拉的子元素颜色被覆盖，看起来仍可点击 | 同意 | §8.2 要求禁用态同时降低明度与交互反馈 | 修复：disabled 时 label / name / chevron 一并降到 `--text-muted` |
| 8 | minor | 960 宽下结论副文案在 `/` 处断行，且与 StatTile 内容重复 | 同意 | 重复信息 + 异常断行，压缩下方数据区；1-A 也指出结论行折行 | 修复：移除重复片段或分段 nowrap |
| 9 | minor | ProgressStage 激活节点使用无限呼吸光动画 | 同意 | `docs/visual-design.md` §10 明确禁止无限呼吸光 | 修复：改静态荧黄实心菱形 + 局部描边，阶段切换只播一次 |
| 10 | minor | Tooltip 无视口边界钳制，右侧提示可能被裁切 | 同意 | 顶栏最右两项必然贴边 | 修复：水平钳制或贴右边缘时右对齐 |
| 11 | minor | AppShell / NavRail / TopBar 放在 L3 `components/patterns/`，且 NavRail 硬编码页面 | 部分同意 | 层级确实与 `component-hierarchy.md` §5.1 不符；但把 NavRail 改成页面无关的 `items` prop 与「L4 外壳」定位冲突 | 采纳层级归位（移到 `src/pages/shell/`），**不采纳** items prop 化 |
| 12 | minor | ElementBadge 图标缺 onError 回退 | 同意 | 素材缺失时会出现破损图标，违反「缺素材用中性占位」 | 修复：失败时回退到 `.element-badge__mark` |
| 13 | minor | 个人战力排序逻辑重复三份，平局规则不一致 | 同意 | 三处可能选出不同默认角色 | 修复：抽统一比较函数到 `src/types.ts` 并复用 |
| 14 | minor | `--fs-micro` 为 11px，低于 §6.1 的 12px 下限 | 同意 | 规范明确最小辅助字号 | 修复：panel 密度下改为 12px |
| 15 | nit | `::selection`、keyframes、`--material-portrait` 残留原始色值 | 同意 | §13 要求组件只消费语义变量 | 修复：抽 `:root` 语义变量；`--material-portrait` 末端改用 `var(--surface-base)` |
| 16 | nit | 多处数字绕过 L1 `Num`；`_silent` 死参数；`handleRetry` 竞态 | 同意 | 重试竞态是真缺陷（1-A 也指出）；`Num` 统一符合层级约定 | 修复：扩展 `Num` 接受格式化字符串并统一复用；删死参数；`handleRetry` 改为 await 后再 load |
| 17 | nit | 空档案预览态顶栏仍显示「12 分钟前同步」 | 同意 | 与主内容区「本地档案为空」矛盾，会误导状态验收 | 修复：empty 场景 `kuroLastSyncAt` 设为 null |
| 18 | nit | 1180×760 左栏立绘上方约 360×300 空旷，左右重心失衡 | 部分同意 | 构图以锁定草图为准，空旷感源于草图的底部对齐；只能做垂直重心微调，不得改动左右分栏与主角 | 修复：读数组在立绘高度内垂直居中或收窄立绘高度比例；改后两个尺寸重新自检 |

### 交叉参考（审查 1-A，Hydrogen）

| 1-A 条目 | 与 1-B 对应 | 判断 |
| --- | --- | --- |
| 失败/加载态锁死导航（major） | #1 | 同意（已由 #1 覆盖） |
| 装备声骸计数口径（major） | #3 | 同意（已由 #3 覆盖） |
| 主要按钮层级（minor） | #4 | 同意（已由 #4 覆盖） |
| `handleRetry` 竞态（minor） | #16 | 同意（已由 #16 覆盖） |
| 下拉展开时 Tooltip 叠压（minor） | #6 | 同意（已由 #6 覆盖） |
| 结论副文案折行压缩数据区（minor） | #8 | 同意（已由 #8 覆盖） |
| ScoreArc 横向压缩 / NaN 兜底 / 格式化（nit） | #2、#16 | 同意（已并入 #2 与 #16） |

### 本轮结论

**需要修改。** 分发 `pi`（deepseek-flash）执行第 1 轮修复（1 blocker + 5 major + 8 minor + 4 nit，其中 #11 与 #18 按上述限定处理）。修复后重新构建、重新截图，并由 `agy`（Gemini 4 Neon medium）复审。

### 实现方自报遗留项（不作为本轮修复，记入后续阶段）

- 培养角色选择存 `localStorage`，后端无对应命令；HUD 实时同步需要补 Rust 命令（涉及后端，需人工确认）。
- 后端缺少结构化 `shell.syncError`，失败态目前靠 `statusBanner` 关键字推断；建议阶段 2 补结构化字段（涉及后端，需人工确认）。
- 「重新授权 / 重试同步」仍调用旧命令，`kuro-login` 窗口未接入（阶段 5）。
- 冷启动引导 `OnboardingGate` 未实现（阶段 5）。
- `theme.css` 保留旧变量兼容桥，供未重写的 tabs / HUD / 悬浮球使用；对应阶段重写时删除。

## 阶段 1 · 第 2 轮（修复 + 复审）

- 修复交接：`.agent-handoff/s1-fix.md`（第 1 轮 18 条全部处理，含逐条自检数据）
- 主 Agent 复核：`npm run build` PASS；`impeccable detect --changed` 仍只有两条历史发现（旧 `src/components/FeixunOrbFx.css` 与 `docs/fx_reference/` 参考文件，均不在本阶段范围），本阶段新增文件 0 发现。
- 复审：`agy`（Gemini 4 Neon medium）→ `.agent-handoff/s1-review-r2.md`

### 复审结论

上一轮 18 条逐条核验**全部「已修复」**，无回归；0 blocker / 0 major / 0 minor；新增 4 条 nit。回归检查覆盖双路径隔离、四态可见性、键盘焦点、reduced-motion、未实现页占位与 craft-floor Refuse 清单，均无新违例。

### 新增发现与判断

| # | 严重度 | 问题 | 判断 | 理由 | 处理 |
| --- | --- | --- | --- | --- | --- |
| 1 | nit | `DashboardApp` 改用 `.page-placeholder` 后，`.page-error` 成为死样式 | 同意 | 死代码应清理，避免后续误用 | 修 |
| 2 | nit | 禁用态下拉 `:disabled:hover` 把边框从 55% 提回 100%，悬停时轻微变亮 | 同意 | `docs/visual-design.md` §8.2 要求禁用态不保留交互反馈 | 修 |
| 3 | nit | 同步失败时「重新授权」图标两处不一致（`LogIn` / `RefreshCw`） | 同意 | 同一动作应使用同一图标 | 修 |
| 4 | nit | 960×620 下同步元信息折行后行尾残留孤立分隔符 `·` | 同意 | 排版细节，且 960 是最小窗口尺寸 | 修 |

### 本轮结论

**需要修改**（4 条 nit 全部采纳：均为单处改动级别，其中 #2 涉及规范符合性）。分发 `pi`（deepseek-flash）执行第 2 轮修复；修复后由 `agy`（Gemini 4 Neon medium）做定向核验（仅核验这 4 条 + 回归），通过后阶段 1 收口。

## 阶段 1 · 第 3 轮（定向核验）

- 修复交接：`.agent-handoff/s1-fix2.md`（4 条 nit 全部处理）
- 主 Agent 复核：`npm run build` PASS；重拍 `r3` 截图（ready 1180×760 / 960×620、sync-failure 1180×760）。
- 核验：`agy`（Gemini 4 Neon medium）→ `.agent-handoff/s1-review-r3.md`

### 核验结论

| # | 上轮条目 | 结论 | 证据 |
| --- | --- | --- | --- |
| 1 | 死样式 `.page-error` | 已修复 | `theme.css:1877-1881` 已删；全仓库 `page-error` 引用为 0 |
| 2 | 禁用态悬停边框变亮 | 已修复 | `:disabled:hover` 与 `:disabled` 同为 55% `--line-subtle`，特异度 `(0,3,0)` 高于 `:hover` `(0,2,0)` |
| 3 | 「重新授权」图标不一致 | 已修复 | `DashboardApp.tsx:348-354` 与 `LoadingSurface.tsx:123` 同为 `LogIn` |
| 4 | 960 宽行尾孤立 `·` | 已修复 | 1180 单行；960 折行后第 1 行以 `8 件装备声骸` 结尾，无孤立分隔符 |

新增发现：无。回归检查：首屏构图、主要按钮层级、四态可见性、键盘焦点、reduced-motion、对比度、双路径隔离均无回归。

### 判断

- 4 条全部采纳并已修复，**无不同意项**。
- 修复方案让分隔符跟随下一分组，960 折行后第 2 行以 `·` 开头：核验认为在最小窗口尺寸下语义连贯、可接受；我同意收口，若后续追求行首无符号可改为纯 `column-gap` 分组（记录为可选优化，不返工）。
- 核验备注：`r3/ready/1180x760.png` 中「最强声骸 TOP 5」第 2–5 行缩略图截屏瞬间未解码完成（`loading="lazy"` 截屏时机），960 截图中同 5 张正常，非代码回归；**记录为已知现象**，后续阶段如需稳定截图可考虑首屏图片改为 eager。

### 阶段 1 收口结论

**通过。** 三轮审查闭环：第 1 轮 18 条（1 blocker / 5 major / 8 minor / 4 nit）全部修复，第 2 轮 4 条 nit 全部修复，第 3 轮核验无回归、无新增。可进入阶段 2。

### 阶段 1 累计处理统计

| 轮次 | 发现数 | 采纳 | 部分采纳 | 不采纳 |
| --- | --- | --- | --- | --- |
| 1-B（Neon 权威） | 18 | 16 | 2（#11 层级归位不采纳 items prop 化；#18 仅允许垂直重心微调） | 0 |
| 1-A（Hydrogen 交叉参考） | 7 | 7（全部已被 1-B 覆盖） | 0 | 0 |
| 2（新增 nit） | 4 | 4 | 0 | 0 |
| 3（核验） | 0 | — | — | — |

## 阶段 2 · 第 1 轮

- 结构选择：二级页锁定「槽位环 + 拆解主视图」（决策页三选一，草图 `.impeccable/mocks/decision/power-slot.html`；seed reference `seed:1f43b43516a853d9`）。同轮把 `tmp-reference/resonance-components-export.html` 的三个组件按规范适配入库（`docs/component-hierarchy.md` §12）。
- 实现交接：`.agent-handoff/s2-implement.md`（A 组件库 / B 角色墙 / C 二级页 / D 导出预览 / E 后端两处，全部报完成）
- 主 Agent 复核：`npm run build` PASS；`cargo check --manifest-path src-tauri/Cargo.toml` PASS；截图由实现方写入 `.impeccable/review/s2/`（9 张）。
- 审查：`agy`（Gemini 4 Neon medium）→ `.agent-handoff/s2-review.md`，13 条：1 blocker / 4 major / 7 minor / 2 nit。总体判断：暂不可进入阶段 3。

### 发现与判断

| # | 严重度 | 问题 | 判断 | 理由 | 处理 |
| --- | --- | --- | --- | --- | --- |
| 1 | blocker | 二级页中列 `TierTrack` 宽度坍缩为 0px，档位格完全不可见 | 同意 | 档位轨是拆解列的核心元素，缺失即首屏失真 | 修：`.tier-track` 明确 `display:flex; width:100%`，并给单格保底高度与空格底色；两尺寸截图实证 |
| 2 | major | 960 下左列槽位过窄（150px）致声骸名截断、`4-COST · +25` 折行；环内与环外 COST/等级重复；`SlotRing` 未接收声骸缩略图 | 部分同意 | 挤压与重复是实缺陷；环内图标与锁定草图一致，但与当时层级文档「环内含 COST、等级」冲突——以草图为准并修订文档 | 修：去重复文案、`nowrap`、960 断点放宽左列或缩小环；`SlotRing` 增加可选 `echoIconUrl`（缺图回退 COST/等级）；同步修订 `docs/component-hierarchy.md` 中 `SlotRing` 一行 |
| 3 | major | 副词条表 ARIA 不完整（3 列缺 `role="cell"`）且相邻两列表头同名「档位」 | 同意 | 语义缺失 + 表头歧义 | 修：5 列补齐 `role="cell"`；第 3 列表头改为「档位轨」并左对齐 |
| 4 | major | `ExportPreviewDialog` 焦点 `useEffect` 依赖不稳定的 `onClose`，父组件重渲染会把焦点拉回弹层根 | 同意 | 真实 Tauri 环境下会打断操作 | 修：`useRef` 持有最新回调，effect 只在挂载/卸载执行 |
| 5 | major | 后端 `syncError` 三处遗漏（单角色刷新未记录/清理、导入凭证成功未清旧错误）+ `at` 为 Unix 秒字符串与前端 ISO-8601 不一致 | 同意 | 契约不一致会直接导致前端解析失败 | 修：补齐两处分支；`at` 统一为 RFC3339 / ISO-8601 |
| 6 | minor | `ResonanceMeter` 5 段充能条过窄，退化为小方块，与共鸣链菱形节点区分不明显 | 同意 | 层级文档要求两者形状可区分 | 修：最小宽度提高到约 56–64px 或单段 `min-width: 8px` |
| 7 | minor | 二级页 `useEffect` 依赖 `slots` 数组引用，同角色数据刷新会重置选中槽位与 Buff 勾选 | 同意 | 真实环境会打断正在进行的拆解与试算 | 修：仅在 `characterId` 变化或选中槽位失效时重置 |
| 8 | minor | 切换培养角色后未推送 `hud-updated`；前端乐观更新失败未回滚 | 同意 | 「切换后实时同步至微浮层」是既定要求；失败回滚是基本健壮性 | 修：后端在有检测时重算并推送 `hud-updated`；前端失败回滚或 `load()` 校准 |
| 9 | minor | `HoverPreview` 硬编码像素（320 / 8 / 210）、可能并存两个浮层、`0` 键全局响应 | 同意 | 硬编码像素违反「组件内部一律用变量」 | 修：参照 `Tooltip` 测量实际尺寸并读 CSS 变量；过滤输入控件按键；同一列表只显示一个浮层 |
| 10 | minor | 角色墙摘要条「进入战力计算」为次要按钮（整屏无主要操作）；960 下「培养中」标签挤压武器名 | 同意 | 每个操作区只保留一个主要按钮；960 是最小窗口尺寸 | 修：该按钮升为 primary；960 断点调整标签位置或卡片列宽 |
| 11 | minor | 导出预览手写立绘容器，未复用 L2 `Portrait` | 同意 | 层级文档规定 `Portrait` 用于导出卡片 | 修：改用 `<Portrait />`，统一缺图与失败回退 |
| 12 | nit | 暴击溢出阈值两页不一致（`> 100` 与 `>= 100`） | 同意 | 恰好 100% 时两页结论矛盾 | 修：统一为 `> 100` |
| 13 | nit | `src/types.ts:20` 注释仍描述已删除的关键字推断；交接文档与 `OverviewPage` 元信息口径有小偏差 | 部分同意 | 注释必须与实现一致；交接文档偏差只记录不改代码 | 修：更新注释；交接文档偏差记入本表，不作为代码改动 |

### 本轮结论

**需要修改。** 13 条中 11 条完全采纳、2 条部分采纳（#2 环内内容以锁定草图为准并修订层级文档；#13 只改注释，不改代码）。分发 `pi`（deepseek-flash）执行阶段 2 第 1 轮修复；修复后重新构建（前端 + `cargo check`）、重拍截图，并由 `agy`（Gemini 4 Neon medium）复审。

## 阶段 2 · 第 2 轮（修复 + 复审）

- 修复交接：`.agent-handoff/s2-fix.md`（13 条全部处理）
- 主 Agent 复核：`npm run build` PASS；`cargo check --manifest-path src-tauri/Cargo.toml` PASS；截图重拍至 `.impeccable/review/s2-r2/`（9 张）。
- 复审：`agy`（Gemini 4 Neon medium）→ `.agent-handoff/s2-review-r2.md`

### 复审结论

上一轮 13 条逐条核验**全部「已修复」**，无回归；0 blocker / 0 major / 0 minor；新增 2 条 nit。回归检查覆盖阶段 1 总览页、loading 页、四态路由、双路径隔离与 craft-floor Refuse 底线，均无新违例。

### 新增发现与判断

| # | 严重度 | 问题 | 判断 | 理由 | 处理 |
| --- | --- | --- | --- | --- | --- |
| 1 | nit | 角色墙「◆ 培养中」移到评分区下方后，首行 4 张卡片整体高于第二行，同排非培养角色卡片底部留白 | 同意 | 角色墙是主网格，同排卡片高度不一致是可见的不整齐 | 修：统一卡片底栏高度，或把标签改为行内并排 |
| 2 | nit | `HoverPreview.hide()` 的延迟关闭回调未清理模块级 `activePreview` 引用 | 同意 | 无功能副作用（`closeNow` 幂等），但会短暂保留已关闭实例引用 | 修：定时器回调内按实例 id 清空引用 |

### 本轮结论

**需要修改**（2 条 nit 全部采纳）。分发 `pi`（deepseek-flash）执行阶段 2 第 2 轮修复；修复后由 `agy`（Gemini 4 Neon medium）做定向核验（仅这 2 条 + 回归），通过后阶段 2 收口。

## 阶段 2 · 第 3 轮（定向核验）

- 修复交接：`.agent-handoff/s2-fix2.md`（2 条 nit 全部处理）
- 主 Agent 复核：`npm run build` PASS；角色墙截图重拍至 `.impeccable/review/s2-r3/`。
- 核验：`agy`（Gemini 4 Neon medium）→ `.agent-handoff/s2-review-r3.md`

### 核验结论

| # | 上轮条目 | 结论 | 证据 |
| --- | --- | --- | --- |
| 1 | 角色墙同排卡片底部留白不一致 | 已修复 | 「培养中」并入评分区行内；两个尺寸下两排 8 张卡片高度一致、底部齐平，960 下无截断 |
| 2 | `HoverPreview.hide()` 未清空 `activePreview` | 已修复 | `HoverPreview.tsx:90-97` 按实例 id 清空引用 |

新增发现：无。回归：角色墙信息完整性、键盘焦点、二级页与导出预览均无回归。

### 阶段 2 收口结论

**通过。** 三轮审查闭环：第 1 轮 13 条（1 blocker / 4 major / 7 minor / 2 nit）全部修复，第 2 轮 2 条 nit 全部修复，第 3 轮核验无回归、无新增。可进入阶段 3。

### 阶段 2 累计处理统计

| 轮次 | 发现数 | 采纳 | 部分采纳 | 不采纳 |
| --- | --- | --- | --- | --- |
| 1（Neon 权威） | 13 | 11 | 2（#2 环内内容以锁定草图为准并修订层级文档；#13 只改注释不改代码） | 0 |
| 2（复审新增 nit） | 2 | 2 | 0 | 0 |
| 3（核验） | 0 | — | — | — |

### 阶段 2 实现方自报遗留项（未作为本轮修复，需产品决策）

- **循环伤害与 Buff 加成是前端归一化估算**（12 段 × 100% 攻击 / 24 秒），界面已注明；真实循环模型与技能倍率需要 AI 静态知识库或后端支持（对应 roadmap 阶段 3 第 6 项）。
- **主词条合法性目前是启发式判断**（按元素与词条文本），后端 DTO 未提供合法性位；生命周期角色不参与判断。
- **槽位等级靠背包同名匹配**，已装备声骸不在背包列表时显示「等级未知」。
- **导出设置页当前只是信息展示**，Rust 导出命令尚不接受这些选项。
- **导出预览是 1280×760 容器比例**，不是把 1280px 内容等比缩放的真实画布；Rust 离线渲染仍是最终输出。
- 旧 HUD / 悬浮球 / `src/tabs` 仍依赖 `theme.css` 兼容变量桥，对应阶段重写时删除。
- 开发预览仍有 `/favicon.ico` 404（`index.html` 未在允许修改范围）。

## 阶段 3 · 第 1 轮

- 范围：阶段 3 只做前端，分三次派发——3-a（配队战力 / 声骸背包 / 历史消息）、3-b（HUD / 悬浮球）、3-c（冷启动引导 / 旧实现清理 / 后端待办汇总）。全程未改动 `src-tauri/**`。
- 结构决定：悬浮球外圈金线的规范冲突（PRD §3.1 要求慢速旋转 vs `visual-design.md` §10 禁止循环动效）已裁定并写入 `docs/component-hierarchy.md` §10；Pop 贴边规则与 `TODO(backend)` 标记约定同样入档。
- 主 Agent 复核：`npm run build` PASS；`src/tabs`、旧组件、旧变量兼容桥、旧 Token 相关封装均已删除且 0 残留引用；全仓库 `TODO(backend)` 标记 22 处。
- 审查：`agy`（Gemini 4 Neon medium）→ `.agent-handoff/s3-review.md`，10 条：1 blocker / 5 major / 3 minor / 1 nit。总体判断：暂不可进入阶段 4。

### 发现与判断

| # | 严重度 | 问题 | 判断 | 理由 | 处理 |
| --- | --- | --- | --- | --- | --- |
| 1 | blocker | 冷启动引导触犯 craft-floor 硬禁令：标题上方 eyebrow、状态行单侧彩色竖条、单页两个 `<h1>` | 同意 | eyebrow 与单侧色条都是 craft-floor 明确禁止项，双 h1 破坏语义层级 | 修：删 eyebrow 与其样式、去掉 `border-left` 竖条、标题改 `<h2>` |
| 2 | major | 历史页「最近识别结果」声骸头像被宽泛选择器拉扁成椭圆 | 同意 | 真实视觉缺陷，圆形头像比例被破坏 | 修：改用显式文字容器类名 |
| 3 | major | 背包「主词条」表头右对齐而单元格左对齐，表头悬空 | 同意 | §8.6 规定文本左对齐、数字右对齐 | 修：第 3 列表头与内容统一左对齐 |
| 4 | major | 配队页 1180 下双列使 3 名成员挤压（武器名截断、链数换行）；`gradeForAverageScore` 输出 `SSS / SS / S / A / B` 与规范 `ACE / S+ / S / A / B` 不一致 | 同意 | 挤压是可见缺陷；评级体系与层级文档 §3 不一致属口径错误 | 修：放宽卡片最小宽度或改单列；评级映射统一为 `ACE / S+ / S / A / B` |
| 5 | major | HUD `Alt` 临时解锁缺 `blur` 复位，`Alt + Tab` 后永久卡在解锁态 | 同意 | 会持续拦截点击，真实可用性缺陷 | 修：补 `window blur` 复位与清理 |
| 6 | major | 历史页无错文案仍用警告色；时间流条目未按 `syncError.kind` 分流，一律标为登录态失效 | 同意 | 健康状态标黄是语义错误；错误分类错误会误导用户 | 修：无错用中性色；按 `kind` 映射分类（仅 `auth_expired` 归登录失效） |
| 7 | minor | 冷启动引导期间 `NavRail` 外观可点击但点击静默返回 | 同意 | 误导用户以为界面卡死 | 修：引导期间禁用导航并应用禁用态样式 |
| 8 | minor | `ConfirmDialog` 清理列表 `key={item}` 在同名同套装条目下重复 | 同意 | React key 冲突 | 修：改为 `key={`${index}-${item}`}` |
| 9 | minor | `HudApp` 冗余 `useMemo`；`hud-detected` 预览样例数据自相矛盾（`+25` 且 5/5 条却显示未满级 3 孔） | 同意 | 预览数据自相矛盾会让状态验收失真 | 修：删冗余；样例改为语义自洽（未满级或满级二选一） |
| 10 | nit | 阶段 3 新增样式 5 处硬编码像素；`OrbApp` 同步状态点缺 `role="status"` | 同意 | 与「组件内部不写死像素」和状态语义约定一致 | 修：收敛到 `:root` 变量；补 `role="status"` |

### 本轮结论

**需要修改。** 10 条全部采纳（无不同意项）。分发 `pi`（deepseek-flash）执行阶段 3 第 1 轮修复；修复后重新构建、重拍截图，并由 `agy`（Gemini 4 Neon medium）复审。

### 阶段 3 实现方自报遗留项（归入阶段 4 Rust 统一处理）

- 全部 `TODO(backend)` 标记（共 22 处）进入阶段 4 输入清单：配队持久化与推荐模板、清理记录与撤销窗口持久化、跨角色适配与替换收益的权威计算、历史消息已读与 3 个月清理、`kuro-login` 窗口、HUD 窗口穿透与热键、HUD 模式与孔位数据下发、悬浮球窗口扩为 320×200、真实工作区矩形、循环伤害模型、主词条合法性位、声骸收藏/缓存/过期字段。

## 阶段 3 · 第 2 轮（修复 + 复审）

- 修复交接：`.agent-handoff/s3-fix.md`（10 条全部处理）
- 主 Agent 复核：`npm run build` PASS；截图重拍至 `.impeccable/review/s3-r2/`（17 张）。
- 复审：`agy`（Gemini 4 Neon medium）→ `.agent-handoff/s3-review-r2.md`

### 复审结论

上一轮 10 条逐条核验**全部「已修复」**（1 blocker / 5 major / 3 minor / 1 nit）；新增发现 0；回归检查 0。复审同时执行 `npx tsc --noEmit`（0 错误）并确认旧实现符号（`FeixunOrbFx`、`TierPips`、`ChainRing`、`onboarding-gate__eyebrow`、`SSS`）全仓清零。

### 判断

10 条全部采纳并已修复，**无不同意项**；本轮无新增发现，无需再开修复轮。

### 阶段 3 收口结论

**通过。** 前端（阶段 1–3）全部收口：主面板五个一级页面 + 二级战力页 + 导出预览 + 冷启动引导 + loading 页 + HUD + 悬浮球（含 Pop），旧实现与兼容桥彻底清理，剩余后端能力缺口以 22 处 `TODO(backend)` 标记。

### 阶段 3 累计处理统计

| 轮次 | 发现数 | 采纳 | 部分采纳 | 不采纳 |
| --- | --- | --- | --- | --- |
| 1（Neon 权威） | 10 | 10 | 0 | 0 |
| 2（复审） | 0 | — | — | — |

## 全阶段汇总（阶段 1–3）

| 阶段 | 审查轮次 | 发现 | 采纳 | 部分采纳 | 不采纳 |
| --- | --- | --- | --- | --- | --- |
| 阶段 1 | 3 | 18 + 4 | 20 | 2 | 0 |
| 阶段 2 | 3 | 13 + 2 | 13 | 2 | 0 |
| 阶段 3 | 2 | 10 | 10 | 0 | 0 |
| 合计 | 8 | 47 | 43 | 4 | 0 |

说明：阶段 1 第 1 轮另有一份因模型 ID 误配而产生的 Hydrogen 交叉参考审查（7 条，全部被 Neon 权威轮覆盖），已单独记录在阶段 1 段落中，不计入上表。
