# `data/character_builds/` 角色精细配置覆写 Schema

本目录存放**按角色单独覆写**的推荐配置（合鸣套装、主词条、副词条权重、共鸣链权重修正、可提供加成词条），供 Rust `scorer-core` 在加载 `data/characters.json` 后**合并覆写**，实现"全局默认 + 高频热门角色精调"的双层权重体系。

- 文件名约定：`<character_id>.json`，`character_id` 必须与 `data/characters.json` 中该角色的 `id` 字段完全一致（例如 `feixue`、`jinhsi`）。对于**双模态拆分角色**，按单一模态独立建档为 `<base_id>__<mode_id>.json`（如 `1109__frost_chafe.json`、`1109__echo_skill.json`），所有权重、套装、主词条与 Buff 仅描述该单一模态，查看与计算时严格二选一互斥生效。
- 该目录**只允许**包含角色覆写 JSON 与本说明文件；新增角色请直接新增 `<id>.json`，无需改动任何脚本。
- 所有文件必须为**合法 UTF-8 JSON**，禁止注释、禁止尾随逗号。

---

## 1. 合并与覆写语义

加载顺序与合并规则（由 `scorer-core` 实现）：

1. 读取 `data/characters.json`，得到该角色内置的 `recommended_main_stats` 与 `default_weights` 作为**基线**。
2. 若 `data/character_builds/<id>.json` 存在，则：
   - `recommended_sonata_sets`、`recommended_main_stats`：**整体替换**（不是逐 key 合并）。
   - `default_weights`：**按词条 key 逐项替换**，文件里未出现的词条沿用基线值。为保证可读性与可审计性，本目录内的文件约定**写全 13 个词条**。
   - `sequence_weight_overrides`：按命座层级取**已激活的最高层级**的覆写表，与 `default_weights` 逐 key 合并（同样只覆写出现的 key）。
   - `provided_buffs`：**整体替换**基线中的加成词条列表（本仓库以本目录内容为准，避免重复计入）。
3. 若覆写文件缺失或解析失败，必须回退到 `characters.json` 基线并输出告警，**不得**直接报错退出。

---

## 2. 字段说明

```json
{
  "id": "feixue",
  "name": "绯雪",
  "recommended_sonata_sets": ["雪落无声之愿"],
  "recommended_main_stats": {
    "4": ["crit_rate", "crit_dmg"],
    "3": ["glacio_dmg", "atk_pct"],
    "1": ["atk_pct"]
  },
  "default_weights": { "crit_rate": 1.0, "...": 0.0 },
  "sequence_weight_overrides": { "1": {}, "...": {}, "6": { "crit_dmg": 0.85, "crit_rate": 1.1 } },
  "provided_buffs": [
    {
      "source": "outro",
      "min_sequence": 0,
      "target": "team",
      "stat": "冷凝伤害加深",
      "value_pct": 20.0,
      "description": "……"
    }
  ]
}
```

| 字段 | 类型 | 必填 | 说明 |
| :--- | :--- | :--- | :--- |
| `id` | string | ✅ | 必须与文件名、`characters.json` 中的 `id` 三者一致（kebab/lowercase）。 |
| `name` | string | ✅ | 中文角色名，仅用于日志与 UI 展示。 |
| `recommended_sonata_sets` | string[] | ✅ | 推荐合鸣套装名，**必须存在于 `data/sonata_sets.json` 的 `name` 字段**。数组首项为主推方案，后续为可行替代方案（如过渡 2+2 或副 C 方案）。 |
| `recommended_main_stats` | object | ✅ | 按 COST 等级给出推荐主词条 key。见 §2.1。 |
| `default_weights` | object | ✅ | 0 命状态下 13 种副词条的权重 `W_i`，取值 `0.0–1.3`，参与 `docs/design.md §5.2` 的加权归一化打分。写全 13 个 key。 |
| `sequence_weight_overrides` | object | ✅ | key 为字符串 `"1"`–`"6"`，**必须包含全部 6 个 key**（无修正写 `{}`）。语义见 §2.2。 |
| `provided_buffs` | object[] | ✅ | 该角色可提供的自身 / 下位登场角色 / 全队加成词条，可为空数组 `[]`。语义见 §2.3。 |

### 2.1 `recommended_main_stats` 合法 key

key 固定为 `"4"` / `"3"` / `"1"` 三个 COST 等级，value 为数组；**主词条合法性门控**（`docs/design.md §5.2`）只认这些 key，未命中即触发"主词条错误"降级标记，因此必须严格使用 `data/substat_tiers.json` → `main_stats_lv25` 中出现的 key：

- **4-C**：`crit_rate`、`crit_dmg`、`healing_bonus`、`hp_pct`、`atk_pct`、`def_pct`
- **3-C**：`glacio_dmg`、`fusion_dmg`、`electro_dmg`、`aero_dmg`、`spectro_dmg`、`havoc_dmg`、`energy_regen`、`hp_pct`、`atk_pct`、`def_pct`
- **1-C**：`hp_pct`、`atk_pct`、`def_pct`

### 2.2 `sequence_weight_overrides` 语义

- 含义：**达到该命座（含及以上）时**对副词条权重的覆写。例如 `"3": {"atk_pct": 0.6}` 表示 3 命及以上都把攻击%权重记为 0.6。
- 生效规则：取**当前命座 ≤ 拥有的最高层级**这一档的覆写表（不逐层累加），因此高层级写"最终态"即可。
- 设计动机：命座自带的暴击/暴伤/攻击/增伤会稀释对应副词条的边际收益，需要在此**下调**该项权重；反之，命座强化了某类技能倍率时**上调**对应伤害类型权重。
- 参考取值示例：
  - 自身提供大量暴伤（如 `crit_dmg +40%` 甚至技能内 `+500%`）→ `crit_dmg` 下调至 `0.85–0.9`，`crit_rate` 上调至 `1.05–1.1`。
  - 自身提供攻击% → `atk_pct` 从 `0.7` 下调到 `0.6–0.65`。
  - 命座解锁某伤害类型倍率提升 → 对应 `basic_dmg` / `heavy_dmg` / `skill_dmg` / `liberation_dmg` 上调 `0.05–0.15`。
  - 治疗/辅助角色权重上限较低（`energy_regen`、`hp_pct`/`atk_pct` 为主，双暴仅 `0.1–0.2`）。

### 2.3 `provided_buffs` 字段

| 字段 | 类型 | 说明 |
| :--- | :--- | :--- |
| `source` | string | 来源：`outro`（延奏，0 命自带）、`sequence_1`…`sequence_6`、`combat_style`、`inherent`。 |
| `min_sequence` | number | **最低解锁命座**：`0` 表示 0 命自带（延奏/战斗风格/固有技能），`1`–`6` 表示对应共鸣链解锁。评分与配装推荐只统计 `min_sequence <= 当前命座` 的条目。 |
| `target` | string | 生效对象，枚举：`self`（自身）、`next_character`（下一位登场角色/延奏接收者）、`team`（全队）。 |
| `stat` | string | 加成词条。优先使用与 `data/characters.json` 一致的中文词条名（如 `冷凝伤害加深`、`共鸣解放伤害加深`、`气动伤害加深`），或统一 key：`all_dmg_bonus`（伤害提升）、`all_dmg_deepen`（伤害加深/易伤）、`atk_pct`、`hp_pct`、`crit_rate`、`crit_dmg`、`basic_dmg`、`heavy_dmg`、`skill_dmg`、`liberation_dmg`、`energy_regen`、`healing_bonus`、`spectro_dmg` 等属性伤害 key。 |
| `value_pct` | number | 加成数值（百分比按 `%` 记，如 `20.0` 表示 20%）。无法量化的定性效果（如"牵引范围 +50%"）不要写入本数组，改在 `description` 中说明或直接省略。 |
| `description` | string | 原文效果摘要。**若加成仅作用于特定技能/特定条件（例如"仅预求我身·见心/归刃的暴伤 +500%"、"仅对拥有【解离】的目标 +12.5% 暴击"），必须在此显式标注**，避免下游当作全局常驻加成误算。 |

> 约定：`provided_buffs` 只收录**能换算成词条/伤害乘区**的效果。纯生存、位移、牵引、破盾、免疫打断等定性效果不写入（可在 `description` 里附带说明）。

---

## 3. 校验方式

```bash
# 1) 全目录 JSON 语法校验
python3 -c "import json, glob; [json.load(open(f)) for f in glob.glob('data/character_builds/*.json')]; print('ALL JSON VALID')"
```

```bash
# 2) 轻量结构与引用一致性校验（key 合法、套装名存在、命座 1-6 齐全、词条权重覆盖完整）
python3 - <<'PY'
import json, glob, os
chars = {c['id']: c for c in json.load(open('data/characters.json'))['characters']}
sets  = {s['name'] for s in json.load(open('data/sonata_sets.json'))['sonata_sets']}
tiers = json.load(open('data/substat_tiers.json'))
sub_keys = {s['key'] for s in tiers['substats']}
main_keys = {k for cost in tiers['main_stats_lv25'].values() for k in
             [o['key'] for o in cost['primary_options']]}
ok = True
for f in sorted(glob.glob('data/character_builds/*.json')):
    stem = os.path.splitext(os.path.basename(f))[0]
    d = json.load(open(f))
    assert d['id'] == stem, (f, d['id'])
    assert d['id'] in chars, f
    assert set(d['default_weights']) == sub_keys, (f, set(d['default_weights']) ^ sub_keys)
    assert set(d['sequence_weight_overrides']) == {str(i) for i in range(1, 7)}, f
    for name in d['recommended_sonata_sets']:
        assert name in sets, (f, name)
    for cost, keys in d['recommended_main_stats'].items():
        assert cost in {'1', '3', '4'}, (f, cost)
        for k in keys:
            assert k in main_keys, (f, cost, k)
    for tier, ov in d['sequence_weight_overrides'].items():
        assert set(ov) <= sub_keys, (f, tier)
    for b in d['provided_buffs']:
        assert {'source', 'min_sequence', 'target', 'stat', 'value_pct', 'description'} <= set(b), f
        assert b['target'] in {'self', 'next_character', 'team'}, (f, b)
        assert 0 <= b['min_sequence'] <= 6, (f, b)
print('ALL BUILD FILES CONSISTENT:', len(glob.glob('data/character_builds/*.json')))
PY
```

---

## 4. 新增 / 维护角色覆写流程

1. 在 `data/characters.json` 中找到目标角色，复制其 `id`。
2. 参考其 `recommended_main_stats`、`default_weights`、`provided_buffs` 与 6 条 `sequences` 描述作为起点。
3. 新建 `data/character_builds/<id>.json`，按本 Schema 写全字段，重点校正：
   - 套装是否与当前版本主流配装一致（对照 `data/sonata_sets.json` 的 2 件/5 件效果）。
   - 主输出类型（普攻 / 重击 / 共鸣技能 / 共鸣解放）对应的伤害词条权重是否反映真实输出占比。
   - 命座带来的暴击/暴伤/攻击/增伤是否已在 `sequence_weight_overrides` 中反向稀释。
4. 运行 §3 的两段校验脚本，必须全部通过。
5. 同步更新本文档中的"已覆写角色清单"（见 §5）。

---

## 5. 已覆写角色清单

| 文件 | 角色 | 属性 | 定位 / 主输出 | 主推套装 |
| :--- | :--- | :--- | :--- | :--- |
| `feixue.json` | 绯雪 | 冷凝 | 主 C / 共鸣解放 / 霜渐 | 雪落无声之愿 |
| `jinhsi.json` | 今汐 | 衍射 | 主 C / 共鸣技能 | 浮星祛暗 |
| `changli.json` | 长离 | 热熔 | 主 C / 共鸣技能 | 熔山裂谷 |
| `camellya.json` | 椿 | 湮灭 | 主 C / 普攻 | 沉日劫明 |
| `carlotta.json` | 珂莱塔 | 冷凝 | 主 C / 共鸣技能 | 凌冽决断之心 |
| `shorekeeper.json` | 守岸人 | 衍射 | 治疗辅助 / 生命 | 隐世回光 |
| `cartethyia.json` | 卡提希娅 | 气动 | 主 C / 生命 / 风蚀 | 流云逝尽之空 |
| `verina.json` | 维里奈 | 衍射 | 治疗辅助 / 攻击 | 隐世回光 |

> 打分公式、权重取值范围与未满级止损逻辑的完整定义见 [`docs/design.md`](../../docs/design.md) §5；数据结构与数据来源见 [`docs/data_sources.md`](../../docs/data_sources.md)。
