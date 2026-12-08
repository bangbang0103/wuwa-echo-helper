# WuWa Echo Helper 鸣潮声骸助手

面向《鸣潮》玩家的轻量级桌面端声骸评分与练度管理助手，基于 **Tauri v2 + React + Rust** 构建。全程零内存读取、零 DLL 注入、零渲染 Hook、零键鼠模拟。

- **双轨数据架构**：首次启动通过库街区官方手机号短信验证码小窗口同步全账号角色、共鸣链、武器、已装备声骸、双模态状态与游戏内头像；日常刷本与强化由外部视觉识别捕获声骸详情卡片与未装备背包声骸。
- **三端形态**：桌面悬浮球（游戏内头像与新声骸入库通知）、游戏内微浮层（单件即时评分、8/4 格档位标尺、Buff 勾选与止损提示）、主面板（角色墙与二级战力计算、配队战力、声骸背包与一键清理、历史消息）。
- **外置数据配置**：角色权重、推荐配队与循环模型外置在 `data/` 下，支持按角色精细覆写，无需重新编译。

文档导航：

- 产品需求与页面形态：[docs/prd.md](docs/prd.md)
- 库街区认证与同步规范：[docs/kurobbs_sync.md](docs/kurobbs_sync.md)
- 视觉设计规范：[docs/visual-design.md](docs/visual-design.md)
- 技术架构与评分设计：[docs/design.md](docs/design.md)
- 交付路线图：[docs/roadmap.md](docs/roadmap.md)
- 游戏数据源与抓取指南：[docs/data_sources.md](docs/data_sources.md)
- 悬浮球动效参考：[docs/fx_reference/](docs/fx_reference/)

---

## 1. 目录结构

```text
wuwa-echo-helper/
├── package.json                # React、Vite 与 Tauri CLI 命令
├── index.html                  # 前端 HTML 入口
├── vite.config.ts              # Vite 开发服务器与构建配置
├── tsconfig.json               # TypeScript 配置
├── src/                        # React 前端
│   ├── main.tsx                # Dashboard、HUD、悬浮球窗口入口
│   ├── windows/                # 三类窗口组件
│   ├── pages/                   # 主面板视图
│   ├── components/             # 共用组件与动效
│   ├── api.ts                  # Tauri 命令调用
│   └── types.ts                # 前端数据类型
├── src-tauri/                  # Tauri v2 与 Rust 后端
│   ├── Cargo.toml              # 单包 Rust 配置
│   ├── build.rs                # Tauri 构建脚本
│   ├── tauri.conf.json         # 应用、前端与打包配置
│   ├── capabilities/           # 窗口权限配置
│   ├── icons/                  # 应用与托盘图标
│   └── src/
│       ├── lib.rs              # 核心库入口
│       ├── main.rs             # 无参数启动 Tauri，带参数运行 CLI
│       ├── capture/            # Win32 截屏与输入触发
│       ├── kurobbs/            # 库街区同步与凭证管理
│       ├── ocr/                # ROI、SVTR 与 DBNet 识别
│       ├── scorer/             # 声骸评分与队伍战力计算
│       ├── storage/            # SQLite 本地档案
│       ├── sync/               # 浏览同步状态机
│       ├── export/             # 离线练度长图渲染
│       └── ui/                 # Tauri 命令、窗口与共享状态
├── assets/                     # 游戏图片资源
├── config/roi_presets.toml     # 比例 ROI 裁剪配置
├── data/                       # 结构化游戏数据与本地档案
├── docs/                       # 产品、设计与研究文档
├── models/ppocrv4/             # PP-OCRv4 模型与字典
├── scripts/                    # 数据脚本与目录检查
└── tests/                      # 测试截图与说明
```

---

## 2. 识别流水线：纯 ROI + SVTR 主方案，DBNet 兜底

游戏内声骸面板是**固定布局**，因此主路径完全不需要"先检测再识别"的通用文本框检测器：

### 2.1 主方案（快路径，默认）—— 纯 ROI + SVTR

```text
截图 → 界面判定 → 比例化 ROI 裁剪 → 归一化/灰度（HDR 自适应） → SVTR 直接识别 → 字典与档位纠错 → 打分
```

1. **界面判定**：依据少量稳定文本锚点（`共鸣效率`、`声骸`、`合鸣` 等）与画面比例判断当前处于"角色声骸页"还是"背包页"。
2. **比例化 ROI**：按客户区宽高比例切出声骸名、COST、等级、主词条、副主词条、5 行副词条与套装名子图（不依赖自动识别游戏内当前角色，目标角色由主面板全局顶栏或 CLI `--character` 指定）。禁止写死像素坐标，21:9 / 32:9 超宽屏与裁边卡片同样成立。
3. **SVTR 直接识别**：ROI 已是单行文本，直接按 48px 高缩放后送 PP-OCRv4 SVTR 识别，**跳过 DBNet 检测**，按长宽比排序做 mini-batch 批推理以摊薄 GEMM 开销。
4. **纠错**：识别结果进入 `parser.rs`——是否含 `%` 决定百分比/固定值，数值吸附到 `substat_tiers.json` 的离散档位白名单，名称与 `echoes.json` / `sonata_sets.json` / `characters.json` 做模糊匹配纠错。

优点：单帧只需 8–12 次小图推理，耗时可压到数十毫秒，且不受背景特效干扰。

### 2.2 兜底方案（慢路径，仅在主方案不可信时启用）—— 全图 DBNet 检测

触发条件（任一命中）：

- ROI 锚点全部缺失（UI 改版、分辨率/缩放未知、窗口未对齐）；
- 主方案识别置信度低于阈值，或副词条行数/主词条明显不合理；
- 截图为"卡片式"裁剪图（只有声骸卡片，没有完整屏幕布局）。

此时退化为 **全图 DBNet 检测 → 文本框 → 批量 SVTR 识别 → 语义布局归组**：

```text
截图 → DBNet(limit_side_len=736, thresh=0.30, box_thresh=0.50, unclip=1.6) 
     → 文本框批量 SVTR → 行分组（按 cy 距离 + 行高容差） 
     → 锚点/角色/套装/主词条/副词条语义归类 → 纠错 → 打分
```

`layout.rs` 的语义归组不依赖坐标常量，只依赖**文本框之间的相对几何与文本语义**，因此同一套逻辑可同时覆盖 16:9 / 21:9 / 32:9 与任意分辨率。`DetectionResponse` 会同时返回 `timing`（decode/det/rec/layout）、`anchors` 与 `correctionLogs`，便于定位是"检测漏框"还是"解析错位"。

> `src-tauri/src/ocr/engine.rs` 已同时实现 **纯 ROI + SVTR 主路径** 与 **DBNet 懒加载兜底路径**：默认 `--mode auto` 优先走纯 ROI + SVTR，若 ROI 未命中或解析不足则自动回退 DBNet + SVTR；也可通过 `--mode roi` 强制纯 ROI（完全不加载 DBNet 模型）或 `--mode dbnet` 强制全图兜底。

---

## 3. 数据库维护方式

### 3.1 数据分层

| 层 | 文件 | 维护方式 |
| :--- | :--- | :--- |
| 原始抓取缓存 | `data/raw/wuwa_plugin_dataset.json` | 由 `scripts/fetch_wuwa_data.py` 刷新，不手改 |
| 结构化数据库 | `data/characters.json`、`weapons.json`、`echoes.json`、`sonata_sets.json`、`substat_tiers.json` | 由 `scripts/build_db.py` 生成；**允许人工小修**（改完请同时反馈到脚本的 infer 规则） |
| 版本化词条白名单 | `data/substat_tiers.json` | 官方公示概率/档位变化时手改，直接影响 OCR 纠错与档位标尺 |
| 角色精细覆写 | `data/character_builds/<id>.json` | **手写维护**，Schema 见 `data/character_builds/_schema.md` |

### 3.2 刷新上游数据（需要网络）

```bash
# 全量抓取角色 / 武器 / 声骸详情并渲染 docs/reference 与汇总 JSON
python3 scripts/fetch_wuwa_data.py --refresh --out-dir output

# 仅用本地缓存重新渲染（离线，安全）
python3 scripts/fetch_wuwa_data.py --offline --out-dir output
```

### 3.3 重建结构化数据库

```bash
python3 scripts/build_db.py     # 读取 data/raw + docs/reference，重写 data/*.json
```

> `build_db.py` 只写"全局默认值"层，**不会**覆盖 `data/character_builds/` 下的人工覆写文件。

### 3.4 角色覆写（本仓库打分精度的主要来源）

`data/character_builds/<id>.json` 覆写四个维度：推荐合鸣套装、推荐主词条、13 条副词条权重、按命座的权重修正，以及该角色可提供的自身/下位/全队加成词条。

- 合并语义：`recommended_sonata_sets` / `recommended_main_stats` / `provided_buffs` **整体替换**；`default_weights` **逐 key 替换**；`sequence_weight_overrides` 取"已激活的最高命座档"再合并。
- 命座修正的意义：命座自带暴击/暴伤/攻击/增伤会稀释对应副词条的边际收益。例如满命绯雪获得技能内 `+500%` 暴伤，则 `crit_dmg` 权重应从 `1.0` 下调到 `0.85` 左右，同时略微上调 `crit_rate`。
- 已覆写角色：绯雪、今汐、长离、椿、珂莱塔、守岸人、卡提希娅、维里奈（完整清单与字段说明见 `_schema.md`）。
- 校验：

```bash
python3 -c "import json, glob; [json.load(open(f)) for f in glob.glob('data/character_builds/*.json')]; print('ALL JSON VALID')"
```

### 3.5 打分公式（实现基准）

对每条已解锁副词条 `i`：`单条得分 = W_i × 实际值_i / Max_i`，5 条累加后除以该角色理论最高 5 项权重之和再乘 100 得 0–100 分。主词条不命中推荐集合时先触发降级门控并限制评级上限。完整推导、档位概率与止损期望见 [docs/design.md](docs/design.md) 第 4–5 节。

---

## 4. Rust CLI 运行与测试

### 4.1 依赖与构建

`ort` 使用 `load-dynamic` 按平台自动查找 ONNX Runtime 动态库（优先级：`ORT_DYLIB_PATH` → `models/ppocrv4/` 对应平台库 → 系统路径）：
- **macOS (Apple Silicon / Intel)**：推荐 `brew install onnxruntime`（已验证 1.32.0 在 Apple Silicon 上 SVTR 识别完全正常；注意避免使用 `ort-sys 2.0.0-rc.15` 静态预编译包）
- **Windows**：将 `onnxruntime.dll` 放到 `models/ppocrv4/` 或可执行文件同级目录
- **Linux**：自动加载 `models/ppocrv4/libonnxruntime.so`

```bash
# 安装前端与 Tauri CLI 依赖
npm ci

# 启动 Tauri 开发版
npm run tauri dev

# 构建前端、Release 可执行文件与安装包
npm run tauri build

# 仅构建 Rust Release 可执行文件
cargo build --release --manifest-path src-tauri/Cargo.toml
```

### 4.2 单图识别与一键打分

```bash
# 默认模式（ROI + SVTR 主方案，不足自动回退 DBNet），输出人类可读中文评分报告
cargo run --release --manifest-path src-tauri/Cargo.toml --bin wuwa-echo-helper -- tests/fixtures/your_shot.png

# 指定角色与命座（例如绯雪 6 命），并强制纯 ROI + SVTR 模式 + 导出 ROI 裁剪调试图
cargo run --release --manifest-path src-tauri/Cargo.toml --bin wuwa-echo-helper -- \
  --mode roi --character feixue --sequence 6 --debug-crops debug_crops \
  tests/fixtures/your_shot.png

# 输出完整 JSON（含识别框、纠错日志、耗时拆解、各词条档位得分、角色加成词条）
cargo run --release --manifest-path src-tauri/Cargo.toml --bin wuwa-echo-helper -- --json tests/fixtures/your_shot.png
```

### 4.3 常驻模式（供后续悬浮窗 / 前端调用）

```bash
./src-tauri/target/release/wuwa-echo-helper --serve-stdio
# stderr 打印就绪信号，stdout 为纯 JSON-Lines
# 请求示例：{"imagePath": "/abs/path/shot.png", "character": "feixue", "sequence": 0}
```

### 4.4 桌面端启动与序列回放调试

```bash
# 1. 启动 Tauri 桌面端（主面板、HUD 微浮层与悬浮球；首次启动通过库街区官方短信登录小窗口同步）
npm run tauri dev

# 2. 序列截图回放调试（开启 dHash 锚点去重）
cargo run --release --manifest-path src-tauri/Cargo.toml -- --replay tests/test_png --replay-dhash
```

### 4.5 参数一览

| 参数 | 说明 |
| :--- | :--- |
| `--models <dir>` | PP-OCRv4 模型目录，默认 `models/ppocrv4` |
| `--data <dir>` | 文件数据库目录，默认 `data` |
| `--roi <path>` | 比例 ROI 配置文件，默认 `config/roi_presets.toml` |
| `--mode <auto\|roi\|dbnet>` | 流水线模式，默认 `auto`（ROI+SVTR 优先，失败自动回退 DBNet） |
| `--character <name\|id>` | 手动指定评分角色（支持中文名或英文 ID，如 `绯雪` / `feixue`） |
| `--sequence <0..6>` | 角色共鸣链/命座等级（默认 `0`），自动应用对应命座词条权重与加成词条 |
| `--debug-crops <dir>` | 导出每个 ROI 的实际裁剪 PNG，用于肉眼校准 `config/roi_presets.toml` |
| `--json` | 以 JSON 格式输出完整识别与打分结果 |
| `--serve-stdio` | JSON-Lines 常驻模式（stdin 请求 / stdout 响应） |

### 4.6 单元测试

```bash
cargo test --manifest-path src-tauri/Cargo.toml
python scripts/check_tauri_layout.py
```

---

## 5. 合规与边界

- 只读画面 + 独立顶置无焦点悬浮窗 + 独立 HTTPS 库街区请求，不读游戏内存、不注入、不 Hook 图形 API、不模拟键鼠（详见 [docs/design.md](docs/design.md) 第 1 节）。
- 建议游戏运行在**无边框窗口化**模式；独占全屏会导致 WGC/DXGI 截屏黑屏或悬浮窗无法置顶。
- 第三方辅助工具在服务条款层面仍有理论风险，本项目仅做画面分析与数值计算，不提供任何自动化操作。
