# 鸣潮声骸助手 · 需求拆分与纯 Rust 技术实施方案 (Roadmap)

本文档基于 [PRD 需求文档](prd.md) 与 [UI 设计参考模板](ui_reference/)，完成功能需求拆解、纯 Rust 原生 UI 选型、Cargo Workspace 模块划分与分阶段交付计划。

---

## 1. 纯 Rust 原生 UI 选型（零 WebView）：GPUI

为满足 PRD 中**极低内存占用、无焦点鼠标穿透 HUD、双窗口（微浮层 + 主面板）**要求，放弃 Tauri/Electron 等 WebView 方案，已确定采用 **`gpui`**（Zed 的 GPU 加速纯 Rust UI 框架）：

- **Tailwind 风格布局映射**：GPUI 的 Flexbox / Grid 链式样式 API 可与 `docs/ui_reference/` 中的 Stitch Tailwind HTML 模板几乎 1:1 映射还原；
- **原生 GPU 渲染与低内存**：告别 WebView 常驻开销，支持自定义绘制 8 格/4 格档位进度条、暗色卡片、评级徽章；
- **视觉规范对齐**：直接复用 `docs/ui_reference/` 模板的深色色板（底色 `#0E131C` / 卡片 `#171C25` / 冰蓝主色 `#8ED5FF` / 鎏金 `#E4C372` / 档位色：7–8档金 `#E4C372`、5–6档紫 `#A78BFA`、4档青 `#38BDF8`、1–3档灰 `#64748B`）；
- **离线长图导出**：使用纯 Rust `tiny-skia` + `ab_glyph` + `image` 离屏渲染高分辨率 PNG 练度卡，不依赖任何浏览器引擎。

---

## 2. 统一 `src/` 目录结构

```text
wuwa-echo-helper/
├── Cargo.toml                      # 单包根配置（lib: wuwa_echo_helper + bin: wuwa-echo-scorer）
├── config/
│   └── roi_presets.toml            # 声骸详情/背包/强化页比例 ROI 预设
├── data/                           # 仓库内维护的静态游戏数据库（已落地）
│   ├── characters.json             # 65 角色基础属性、缩放属性、伤害占比、目标效率、转模规则、延奏/共鸣链
│   ├── weapons.json                # 125 武器属性、精炼被动与加成词条
│   ├── echoes.json                 # 319 声骸 Cost 与合鸣套装
│   ├── sonata_sets.json            # 37 套合鸣效果
│   ├── substat_tiers.json          # 13 种副词条档位/概率 + 1C/3C/4C 主词条
│   └── character_builds/           # 单角色精细权重、伤害占比、转模与 Buff 覆写
├── docs/                           # PRD / 设计 / 路线图 / 数据源 / 5 个 Stitch 参考页
├── models/ppocrv4/                 # PP-OCRv4 ONNX 模型与字典
├── scripts/                        # 数据抓取与建库脚本
├── src/
│   ├── lib.rs                      # 库入口
│   ├── main.rs                     # CLI / 应用主入口
│   ├── types.rs                    # 公共数据结构
│   ├── db.rs                       # 静态游戏数据库加载
│   ├── ocr/                        # ROI+SVTR 主方案 / DBNet 兜底 / 共鸣链金光探针 / 武器页识别
│   ├── scorer/                     # 动态权重引擎（P_base微扰+ER缺口+转模）+ A/B对比 + 跨角色防误融推荐
│   ├── storage/                    # SQLite 本地档案库（角色/共鸣链/武器/声骸槽位强绑定覆写与生命周期）
│   └── ui/                         # GPUI 双窗口前端（HUD 微浮层 + 托盘呼出 Dashboard 4 视图）
└── tests/                          # 实拍测试集（12 张全覆盖截图）
```

---

## 3. 按模块的需求拆分

### 模块 A：动态权重与评分引擎（`scorer-core` 升级）
对应 PRD §5、§6：
1. **数据 Schema 补齐**：为角色补齐 `damage_type_ratio`（伤害类型占比向量，如 `skill: 0.60, lib: 0.25, basic: 0.15`）、`target_er`（目标共鸣效率）与可选 `conversion_rules`（特殊转模规则，如效率转攻击/暴击）。
2. **固定基准面板 $P_{\text{base}}$ 拼装**：
   - `角色 Lv.90 白值 + 固有技能 + 共鸣链 + 自身武器 + 合鸣套装 + 勾选队友/武器 Buff + 标准主词条底座`；
   - 单件打分严格不读取其他 4 件声骸副词条，保证单件分数稳定不漂移。
3. **乘区微扰权重推导**：向 $P_{\text{base}}$ 注入 1 条满档副词条 $i$，计算 $\Delta_i = (D_i - D_0)/D_0$ 并归一化最高项为 `1.0`；共鸣效率按 `ER 缺口` 线性封顶加权。
4. **整套评估与衍生算法**：
   - 5 件汇总实战面板（含暴击溢出预警、总效率达标状态）；
   - **新旧声骸 A/B 替换对比**（同 Cost 槽位替换后的总分变化 + 真实伤害期望增减 `%`）；
   - **背包“防误融”跨角色匹配**（遍历已配置角色权重，输出 Top-3 最适配角色及预估分）。

### 模块 B：本地 SQLite 档案与声骸生命周期（`scorer-storage`）
对应 PRD §4 与 `dashboard_sync_history.html`：
1. **表结构设计**：
   - `characters_profile`：`character_id`, `sequence (0..6)`, `weapon_id`, `weapon_level`, `weapon_rank (1..5)`, `updated_at`
   - `echoes_inventory`：`fingerprint (PK)`, `echo_name`, `cost`, `level`, `sonata_set`, `main_stat_json`, `substats_json`, `status (equipped/pinned/cached/stale)`, `equipped_character_id`, `slot_index (1..5)`, `first_seen_at`, `last_seen_at`
   - `teams`：`team_id`, `name`, `slot1_char_id`, `slot2_char_id`, `slot3_char_id`, `is_template`
   - `sync_events`：最近无感同步日志（供 Dashboard「最近无感同步记录」页展示）
2. **槽位强绑定覆写**：按 `(equipped_character_id, slot_index)` 唯一绑定，换装自动覆写并将旧声骸降级为 `cached`；空槽清空。
3. **防幽灵数据策略**：
   - 默认轻量模式：背包浏览阅后即焚，仅装备或点击“收藏（pinned）”才落库；
   - 可选仓库模式：超过 N 天（默认 14 天）未见的 `cached` 声骸自动标 `stale`，主面板支持单条删除与一键清空。

### 模块 C：三层漏斗截屏与无感录入状态机（`scorer-capture`）
对应 PRD §2、§4.1：
1. **跨平台 Trait 抽象**：`FrameSource` + `TriggerSource`，macOS 端用本地目录/模拟事件驱动测试，Windows 端接入真机实现。
2. **第一层（零开销休眠）**：监测前台窗口句柄（`GetForegroundWindow`），非《鸣潮》前台时完全挂起。
3. **第二层（只读输入触发 + 防抖）**：只读监听鼠标左键弹起、滚轮与 `C`/`B`/`Esc`，不拦截不修改；`120–180ms` 防抖等待 UI 动画结束。
4. **第三层（轻重分离）**：`< 2ms` 局部锚点 dHash / 颜色探针判重与判页；仅当页面有效且内容变化时调用 `scorer-core`（纯 ROI + SVTR）。
5. **多页面静默识别扩展**：新增共鸣链页（节点高亮计数 0–6 链）、武器页（武器名+等级+谐振 1–5 阶）、声骸 1–5 槽位索引识别。

### 模块 D：纯 Rust 双窗口 UI（`scorer-ui`，基于 `egui`/`eframe`）
对应 PRD §3、§6 与 5 个 Stitch 参考模板：
1. **窗口 1：游戏内微浮层 HUD**（参考 [hud_overlay.html](ui_reference/hud_overlay.html)）
   - 默认无边框透明置顶 + 鼠标穿透；按住 `Alt` 或热键 `Alt + ~` 边框微亮、临时解锁交互；
   - 顶部摘要栏（百分制总分、评级、主词条门控、未满级止损期望、角色录入进度 `3/5`）；
   - 词条档位可视化区（8 格/4 格进度条 + 稀有度着色 + 单条得分）；
   - 折叠式实战 Buff 栏（勾选角色/共鸣链/武器/套装/队友 Buff 实时重算）；
   - 底部上下文栏（背包跨角色最适配推荐 / 同 Cost 替换收益预览）。
2. **窗口 2：托盘呼出式主面板 Dashboard**（热键 `Alt + M` 或系统托盘）
   - **角色练度墙与长图导出**（参考 [dashboard_roster_and_export.html](ui_reference/dashboard_roster_and_export.html)）：已建档角色卡片墙、选中角色 5 槽位声骸面板、总分与暴击/效率预警、离线长图 PNG 导出；
   - **队伍列表总览**（参考 [dashboard_teams_overview.html](ui_reference/dashboard_teams_overview.html)）：自定义 3 人配队与主流版本模板；
   - **队伍配置与声骸总评**（参考 [dashboard_team_detail.html](ui_reference/dashboard_team_detail.html)）：3 人详情、全队词条加成/来源/生效对象勾选与总评；
   - **最近无感同步记录**（参考 [dashboard_sync_history.html](ui_reference/dashboard_sync_history.html)）：最近识别记录、收藏/清理未装备缓存。

---

## 4. 分阶段开发里程碑

| 阶段 | 目标与交付物 | 状态 / 可在 macOS 完成度 |
| :--- | :--- | :--- |
| **M0** | 仓库目录规范化、全量文件数据库、纯 ROI + SVTR 主方案（~180ms）+ DBNet 兜底、实拍图验证通过 | 已完成 (100%) |
| **M1** | `src/scorer/` 动态权重（$P_{\text{base}}$ 微扰 + ER 缺口 + 转模 + A/B 对比 + 跨角色推荐）+ `src/storage/` SQLite 建档与生命周期 + 背包/武器/共鸣链页纯 ROI 识别 | 已完成 (100%) |
| **M2** | `src/ui/` GPUI 双窗口初版（HUD 微浮层 + Dashboard 4 大视图，已接入真实 OCR 与动态权重重算） | 已完成初版 (100%) |
| **M3：全量图片资源与无感同步状态机** | 拉取全量**角色立绘/头像、武器图/图标、声骸头像**落盘 `assets/` 并生成索引；完善跨页面无感同步状态机（角色/共鸣链/武器/声骸 1–5 槽位自动绑定） | 进行中 (100%) |
| **M4：离线长图导出与 GPUI 深度优化** | 基于 `tiny-skia` + `ab_glyph` 离屏渲染高颜值练度长图 PNG；结合 `assets/` 真实角色/武器/声骸图全面打磨 GPUI 视觉与交互细节 | 待开发 (100%) |
| **M5：Windows 三层漏斗 + 序列截图回放 Debug + 真机验证** | 实现 Windows WGC/DXGI 截屏、前台焦点感知、只读输入防抖、dHash 锚点探针、托盘与全局热键；新增 **序列截图回放 Debug 功能**（传入一组有序截图，逐帧验证页面判定、状态机转移与 SQLite 写入/覆写是否正确）；GitHub Actions `.exe` 自动打包与 Windows 真机最终验证 | 待开发（回放 Debug 可在 macOS 验证，真机联调在 Windows 收尾） |
