# 鸣潮全量游戏数据来源与自动化抓取指南

本文档整理了鸣潮（Wuthering Waves）角色、武器、声骸与合鸣套装的**结构化数据来源**、**接口端点说明**以及**自动化抓取与更新方案**，配套提供的 `fetch_wuwa_data.py` 可直接在 macOS / Windows 终端零依赖一键抓取并生成 Markdown 文档与插件用 JSON。

## 1. 推荐数据来源对比

鸣潮版本迭代快（每约 6 周新增角色、武器与声骸，当前正式服已更新至 3.8 版本），不建议手工维护静态表，推荐使用以下可编程获取的结构化数据源：

| 数据源 | 类型 | 覆盖内容 | 中文支持 | 推荐用途 |
| :--- | :--- | :--- | :--- | :--- |
| **[encore.moe API v2](https://api-v2.encore.moe/_docs/scalar)** | 在线 REST JSON API（OpenAPI 3.1.0） | 角色（基础数值、技能倍率、共鸣链）、武器（属性、精炼效果）、声骸（Cost、技能、合鸣套装）、怪物、深塔等 | 原生 `zh-Hans` / `zh-Hant` | **主力抓取源**：结构干净，一次脚本即可拉取全量中文详情并生成文档。 |
| **[Arikatsu/WutheringWaves_Data](https://github.com/Arikatsu/WutheringWaves_Data)** | GitHub 开源解包数据仓库 | `BinData/` 原始客户端数值表、`Textmaps/` 多语言文本映射、等级经验曲线（已同步至 3.8.0） | 支持（需按 Key 关联 Textmap） | **离线权威校验源**：适合做本地数值成长曲线校验、构建无网络依赖的数据流水线。 |
| **[库街区 鸣潮 WIKI](https://wiki.kurobbs.com)** | 官方中文 Wiki（`api.kurobbs.com`） | 官方译名、角色头像/立绘、属性图标、声骸与武器图鉴 | 原生简体中文 | **图像与译名校准源**：用于下载角色/声骸图标以供 Rust 插件做头像模板匹配（参考 [wuwa-inventory-vision](https://github.com/oguessyky/wuwa-inventory-vision/blob/main/CREDITS.md) 的拉取思路）。 |
| **[Wuthering Waves Wiki - Echo/Stats](https://wutheringwaves.fandom.com/wiki/Echo/Stats)** | 社区百科 + 韩国官方公示概率 | 声骸 1C/3C/4C 满级主词条、13 种副词条精确离散档位与各档位出现概率 | 英文（数值通用） | **词条档位与概率基准**：用于补齐 API 中未展开的调谐离散档位白名单。 |

## 2. 主力数据源（encore.moe API v2）端点说明

基础地址：`https://api-v2.encore.moe/api`（完整交互文档见 [Scalar OpenAPI 页面](https://api-v2.encore.moe/_docs/scalar)），简体中文语言参数为 `zh-Hans`。

| 业务模块 | 列表接口 | 详情接口 | 主要抓取字段 |
| :--- | :--- | :--- | :--- |
| **路由清单** | `GET /api/` | `GET /api/zh-Hans` | 可用语言与全部路由列表 |
| **角色（Resonators）** | `GET /api/zh-Hans/character` | `GET /api/zh-Hans/character/{id}` | 角色名、属性、武器类型/战斗风格、基础生命/攻击/防御、各技能（普攻/共鸣技能/共鸣回路/共鸣解放/变奏/延奏）倍率表、6 阶共鸣链（命座）效果 |
| **武器（Weapons）** | `GET /api/zh-Hans/weapon` | `GET /api/zh-Hans/weapon/{id}` | 武器名、星级、类型、基础攻击力、副词条属性、1–5 阶谐振（精炼）被动效果 |
| **声骸（Echoes）** | `GET /api/zh-Hans/echo` | `GET /api/zh-Hans/echo/{id}` | 声骸名、Cost（1/3/4）、声骸技能描述与倍率、所属合鸣套装（Sonata）及 2 件套/5 件套效果 |

## 3. 自动化抓取流程与工程实践

### 3.1 抓取架构（两阶段落盘设计）

为了避免每次调整 Markdown 排版或 JSON 字段映射都要重新请求接口，配套脚本 `fetch_wuwa_data.py` 采用**“原始 JSON 缓存 + 离线清洗渲染”**两阶段流程：

1. **阶段一（并发拉取与本地缓存）**：先请求 `character`、`weapon`、`echo` 三个列表端点提取全部 ID，再以低并发（默认 6 线程 + 指数退避重试）拉取每个 ID 的详情 JSON，原样保存至 `output/raw_data/`。已缓存的文件默认跳过，版本更新时加 `--refresh` 参数即可全量刷新。
2. **阶段二（自适应解析与多格式导出）**：读取本地原始 JSON，提取角色、武器、声骸的关键字段，自动拼入已验证的声骸主副词条离散档位表，一次性输出：
   - `output/docs/characters.md`：全角色资料文档（含基础数值、技能数值与共鸣链效果）
   - `output/docs/weapons.md`：全武器资料文档（含基础属性与精炼效果）
   - `output/docs/echoes.md`：全声骸与合鸣套装资料文档（含 Cost、词条档位、基础属性与套装效果）
   - `output/data/wuwa_plugin_dataset.json`：供 Rust 插件 `scorer-core` 直接加载的精简结构化数据

### 3.2 在 macOS 上一键运行步骤

`fetch_wuwa_data.py` 仅使用 Python 3 标准库（`urllib`、`json`、`concurrent.futures`、`pathlib`），**无需安装任何第三方依赖**。

```bash
# 1. 首次运行：拉取全量最新简体中文数据并生成全部 Markdown 与 JSON 文档
python3 fetch_wuwa_data.py

# 2. 仅重新渲染文档（使用本地已缓存的 raw_data，秒级完成，不发网络请求）
python3 fetch_wuwa_data.py --offline

# 3. 鸣潮大版本更新后：强制重新拉取全部最新数据
python3 fetch_wuwa_data.py --refresh
```

### 3.3 使用 GitHub 解包仓库作为备选离线源

如果未来在线 API 临时不可用或限流，可直接克隆 `Arikatsu/WutheringWaves_Data` 进行离线解析：

```bash
git clone --depth 1 https://github.com/Arikatsu/WutheringWaves_Data.git
```

核心映射关系：
- `BinData/` 中的角色表（RoleInfo）、武器表（WeaponConf）、声骸表（PhantomItem / MonsterInfo）与合鸣套装表（PhantomFetter）保存数值与 ID；
- `Textmaps/zh-Hans/`（或中文 Textmap JSON）保存对应的文本字符串，通过配置表中的文本 Key 进行关联拼接即可离线还原全部中文文档。

## 4. 礼貌抓取与版本同步建议

- **控制请求速率**：对第三方社区 API 建议保持并发数不超过 6–8，并启用本地缓存，避免短时间高频刷接口触发 Cloudflare/Nginx 限流。
- **字段容错**：游戏大版本更新可能新增战斗机制或调整接口键名，因此务必保留 `raw_data/` 原始缓存；若某个字段未命中预设键名，脚本会自动以可读格式兜底输出原始键值，方便快速适配。
- **与 Rust 插件联动**：每次鸣潮版本更新后，在 Mac 上执行一次 `python3 fetch_wuwa_data.py --refresh`，即可把新角色名、新声骸名和新套装同步到 `wuwa_plugin_dataset.json`，供 Rust 插件的 OCR 字典与评分引擎直接使用。
