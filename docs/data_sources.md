# 鸣潮全量游戏数据来源与自动化抓取指南

本文档整理《鸣潮》角色、武器、声骸与合鸣套装的结构化数据来源、接口端点及本地更新命令。配套脚本为 `scripts/fetch_wuwa_data.py` 与 `scripts/build_db.py`。

## 1. 推荐数据来源对比

鸣潮版本迭代较快，建议通过可编程数据源自动更新，不手工维护基础数值表：

| 数据源 | 类型 | 覆盖内容 | 中文支持 | 推荐用途 |
| :--- | :--- | :--- | :--- | :--- |
| [encore.moe API v2](https://api-v2.encore.moe/_docs/scalar) | 在线 REST JSON API（OpenAPI 3.1.0） | 角色（基础数值、技能倍率、共鸣链）、武器（属性、谐振效果）、声骸（Cost、技能、合鸣套装） | 原生 `zh-Hans` / `zh-Hant` | 主力抓取源，一键拉取全量中文详情并生成参考文档与原始缓存。 |
| [Arikatsu/WutheringWaves_Data](https://github.com/Arikatsu/WutheringWaves_Data) | GitHub 开源解包仓库 | `BinData/` 原始客户端数值表、`Textmaps/` 多语言映射、等级成长曲线 | 需按 Key 关联 Textmap | 离线校验源，适合本地核对成长曲线或在 API 不可用时兜底。 |
| [库街区 鸣潮 WIKI](https://wiki.kurobbs.com) | 官方中文 Wiki | 官方译名、角色头像与立绘、属性图标、声骸与武器图鉴 | 原生简体中文 | 图像资源与官方译名校准源（配套脚本 `scripts/fetch_assets.py`）。 |
| [Wuthering Waves Wiki - Echo/Stats](https://wutheringwaves.fandom.com/wiki/Echo/Stats) | 社区百科与韩国官方公示概率 | 1C / 3C / 4C 满级主词条、13 种副词条精确离散档位与概率分布 | 英文（数值通用） | 词条档位白名单基准，维护于 `data/substat_tiers.json`。 |

## 2. 主力数据源（encore.moe API v2）端点

基础地址为 `https://api-v2.encore.moe/api`，简体中文语言参数为 `zh-Hans`：

| 业务模块 | 列表接口 | 详情接口 | 主要抓取字段 |
| :--- | :--- | :--- | :--- |
| 路由清单 | `GET /api/` | `GET /api/zh-Hans` | 可用语言与全部路由列表 |
| 角色 | `GET /api/zh-Hans/character` | `GET /api/zh-Hans/character/{id}` | 角色名、属性、武器类型、基础白值、技能倍率表、6 阶共鸣链 |
| 武器 | `GET /api/zh-Hans/weapon` | `GET /api/zh-Hans/weapon/{id}` | 武器名、星级、类型、基础攻击、副词条属性、1–5 阶谐振效果 |
| 声骸 | `GET /api/zh-Hans/echo` | `GET /api/zh-Hans/echo/{id}` | 声骸名、Cost（1/3/4）、声骸技能、所属合鸣套装及套装效果 |

## 3. 自动化抓取与重建本地数据库

`scripts/fetch_wuwa_data.py` 仅依赖 Python 3 标准库，采用“原始 JSON 缓存 + 离线渲染”两阶段流程。刷新上游数据后，运行 `scripts/build_db.py` 生成应用读取的结构化 JSON（不会覆盖 `data/character_builds/` 下的人工覆写文件）：

```bash
# 1. 拉取全量最新简体中文数据并渲染参考文档与汇总 JSON
python3 scripts/fetch_wuwa_data.py --refresh --out-dir output

# 2. 仅使用本地缓存重新渲染（离线，不发网络请求）
python3 scripts/fetch_wuwa_data.py --offline --out-dir output

# 3. 从 data/raw/wuwa_plugin_dataset.json 与 docs/reference/ 重建 data/*.json
python3 scripts/build_db.py
```

## 4. 离线备选源与抓取注意事项

- **备选离线源**：在线 API 限流或不可用时，可浅克隆 `https://github.com/Arikatsu/WutheringWaves_Data.git`，通过 `BinData/` 中的角色、武器、声骸与套装表按文本 Key 关联 `Textmaps/zh-Hans/` 还原中文数据。
- **控制速率**：保持低并发（建议不超过 6–8 线程）并保留原始 JSON 缓存，避免高频请求触发限流。
- **版本更新联动**：每次游戏大版本更新后刷新上游数据并重建 `data/*.json`，OCR 字典、评分引擎与静态图鉴即可同步纳入新角色、新声骸与新套装。
