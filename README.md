# WuWa Echo Helper —— 鸣潮声骸一键打分（纯屏幕识别）

基于 **纯外部屏幕识别（ROI 裁剪 + OCR + 字典纠错）** 的鸣潮（Wuthering Waves）声骸即时打分引擎。零内存读取、零 DLL 注入、零键鼠模拟：只截屏、只算数。

- 识别当前角色、声骸名称、COST、等级、合鸣套装、主词条与 1–5 条副词条精确数值
- 依据角色权重表做加权归一化打分（0–100）、单条档位标尺、未满级止损与期望提示
- 数据全部外置为可人工编辑的 JSON，支持按角色精细覆写，不必重新编译

设计细节见 [`docs/design.md`](docs/design.md)，产品需求见 [`docs/prd.md`](docs/prd.md)，需求拆分与演进路线见 [`docs/roadmap.md`](docs/roadmap.md)，数据来源与抓取方案见 [`docs/data_sources.md`](docs/data_sources.md)。

---

## 1. 目录结构

```text
wuwa-echo-helper/
├── Cargo.toml                  # 单包 Rust 配置（lib + CLI + GPUI 桌面端）
├── src/
│   ├── lib.rs                  # 核心库入口
│   ├── main.rs                 # CLI 工具（wuwa-echo-scorer）：识别、动态打分、入库、跨角色推荐
│   ├── bin/wuwa-echo-ui.rs     # GPUI 双窗口桌面端入口（Dashboard + HUD 微浮层）
│   ├── types.rs                # 公共数据结构
│   ├── db.rs                   # 加载 data/*.json 并合并 data/character_builds/*.json 覆写
│   ├── assets.rs               # 本地 WebP 图片资源索引（支持前缀剥离与模糊容错）
│   ├── ocr/                    # ROI+SVTR 主方案 / DBNet 兜底 / 共鸣链金光探针 / 武器页识别
│   ├── scorer/                 # 单声骸静态权重评分 + Lv.10 技能段队伍战力计算 + 跨角色推荐
│   ├── storage/                # SQLite 本地档案库（槽位强绑定覆写、fingerprint、状态机与回放调试）
│   ├── export/                 # 纯 Rust 离线 1280x760 练度长图 PNG 渲染器
│   └── ui/                     # 纯 Rust GPUI 界面（HUD 微浮层 + 角色练度 / 声骸背包 / 配队总评 / 同步记录）
├── assets/                     # 全量游戏图片资源（由 scripts/fetch_assets.py 拉取）
│   ├── characters/             #   avatar/（方形头像）、avatar_circle/（圆形头像）、portrait/（立绘）
│   ├── weapons/                #   icon/（武器图标）、art/（武器大图）
│   ├── echoes/icon/            #   声骸头像
│   ├── elements/               #   属性图标
│   └── manifest.json           #   资源索引清单
├── config/
│   └── roi_presets.toml        # 声骸详情/背包/强化页比例 ROI 裁剪配置
├── data/                       # 仓库内维护的结构化文件数据库（Rust 运行时直接加载）
│   ├── characters.json         # 65 名角色（含伤害占比、目标效率、转模规则、延奏与共鸣链）
│   ├── weapons.json            # 125 把武器
│   ├── echoes.json             # 319 个声骸
│   ├── sonata_sets.json        # 37 套合鸣套装
│   ├── substat_tiers.json      # 13 种副词条离散档位+概率、1C/3C/4C 满级主词条
│   ├── character_builds/       # 热门角色精细覆写（见 §3）
│   └── raw/                    # 抓取阶段落盘的原始快照
├── docs/                       # PRD、设计文档、Roadmap、数据源与 Markdown 参考资料
├── models/ppocrv4/             # PP-OCRv4 ONNX 模型与字典
├── scripts/
│   ├── fetch_wuwa_data.py      # 从 encore.moe API 拉取全量游戏数据
│   ├── build_db.py             # 生成 data/*.json 结构化数据库
│   └── fetch_assets.py         # 并发拉取全量角色/武器/声骸/属性图片资源到 assets/
├── tests/                      # 本地测试截图与说明
├── .gitignore
└── README.md
```

---

## 2. 识别流水线：纯 ROI + SVTR 主方案，DBNet 兜底

游戏内声骸面板是**固定布局**，因此主路径完全不需要"先检测再识别"的通用文本框检测器：

### 2.1 主方案（快路径，默认）—— 纯 ROI + SVTR

```text
截图 → 界面判定 → 比例化 ROI 裁剪 → 归一化/灰度（HDR 自适应） → SVTR 直接识别 → 字典与档位纠错 → 打分
```

1. **界面判定**：依据少量稳定文本锚点（`共鸣效率`、`声骸`、`合鸣` 等）与画面比例判断当前处于"角色声骸页"还是"背包页"。
2. **比例化 ROI**：按客户区宽高比例切出角色名、声骸名、COST、等级、主词条、副主词条、5 行副词条、套装名子图。**禁止写死像素坐标**，21:9 / 32:9 超宽屏与裁边卡片同样成立。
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

> `src/ocr/engine.rs` 已同时实现 **纯 ROI + SVTR 主路径** 与 **DBNet 懒加载兜底路径**：默认 `--mode auto` 优先走纯 ROI + SVTR，若 ROI 未命中或解析不足则自动回退 DBNet + SVTR；也可通过 `--mode roi` 强制纯 ROI（完全不加载 DBNet 模型）或 `--mode dbnet` 强制全图兜底。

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

对每条已解锁副词条 `i`：`单条得分 = W_i × 实际值_i / Max_i`，5 条累加后除以"该角色理论最高 5 项权重之和"再 ×100 得 0–100 分。主词条不命中推荐集合时先触发降级门控并限制评级上限。完整推导、档位概率与止损期望见 `docs/design.md` §5–§6。

---

## 4. Rust CLI 运行与测试

### 4.1 依赖与构建

`ort` 使用 `load-dynamic` 按平台自动查找 ONNX Runtime 动态库（优先级：`ORT_DYLIB_PATH` → `models/ppocrv4/` 对应平台库 → 系统路径）：
- **macOS (Apple Silicon / Intel)**：推荐 `brew install onnxruntime`（已验证 1.32.0 在 Apple Silicon 上 SVTR 识别完全正常；注意避免使用 `ort-sys 2.0.0-rc.15` 静态预编译包）
- **Windows**：将 `onnxruntime.dll` 放到 `models/ppocrv4/` 或可执行文件同级目录
- **Linux**：自动加载 `models/ppocrv4/libonnxruntime.so`

```bash
cargo build --release
```

### 4.2 单图识别与一键打分

```bash
# 默认模式（ROI + SVTR 主方案，不足自动回退 DBNet），输出人类可读中文评分报告
cargo run --release --bin wuwa-echo-scorer -- tests/fixtures/your_shot.png

# 指定角色与命座（例如绯雪 6 命），并强制纯 ROI + SVTR 模式 + 导出 ROI 裁剪调试图
cargo run --release --bin wuwa-echo-scorer -- \
  --mode roi --character feixue --sequence 6 --debug-crops debug_crops \
  tests/fixtures/your_shot.png

# 输出完整 JSON（含识别框、纠错日志、耗时拆解、各词条档位得分、角色加成词条）
cargo run --release --bin wuwa-echo-scorer -- --json tests/fixtures/your_shot.png
```

### 4.3 常驻模式（供后续悬浮窗 / 前端调用）

```bash
./target/release/wuwa-echo-scorer --serve-stdio
# stderr 打印就绪信号，stdout 为纯 JSON-Lines
# 请求示例：{"imagePath": "/abs/path/shot.png", "character": "feixue", "sequence": 0}
```

### 4.4 参数一览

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

### 4.5 单元测试

```bash
cargo test
```

---

## 5. 合规与边界

- 只读画面 + 独立顶置无焦点悬浮窗，不读游戏内存、不注入、不 Hook 图形 API、不模拟键鼠（详见 `docs/design.md` §2.2）。
- 建议游戏运行在**无边框窗口化**模式；独占全屏会导致 WGC/DXGI 截屏黑屏或悬浮窗无法置顶。
- 第三方辅助工具在服务条款层面仍有理论风险，本项目仅做画面分析与数值计算，不提供任何自动化操作。
