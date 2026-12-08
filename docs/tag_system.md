# 鸣潮声骸助手 · 效果词条与生效条件 Tag 系统规范

> **整理依据**：基于项目需求文档（[prd.md](prd.md)、[design.md](design.md)、[_schema.md](../data/character_builds/_schema.md)）及项目内全量静态数据（**65 名角色**、**125 把武器**、**37 套合鸣套装**、**319 个声骸技能**、**13 种副词条**）。
> **定位**：为 `scorer-core`（单件权重微扰 $P_{\text{base}}$、整套评估、微浮层 Buff 勾选栏、DPR/DPS 循环结算、配队协同匹配）提供统一的结构化 Tag 字典与语义模型。

---

## 一、核心设计目标与现有缺口

当前 [characters.json](../data/characters.json)、[weapons.json](../data/weapons.json) 与 [data/character_builds/](../data/character_builds/_schema.md) 中的 `provided_buffs` 仅包含 `source / min_sequence / target / stat / value_pct / description` 六个扁平字段，存在以下计算隐患：
1. **局部加成误算为全局**：如守岸人 6 链（仅变奏技能暴伤 +500%）、绯雪 6 链（仅特定共鸣回路技能暴伤 +500%）、千般渡（重击伤害暴击提升）等，若无技能作用域 Tag，会严重污染全局暴伤/暴击权重。
2. **条件与触发门槛缺失**：如“共鸣效率 ≥ 250% 触发”、“为敌人添加【光噪/风蚀/虚湮/霜渐/电磁/聚爆】效应后触发”、“仅首位装配声骸生效”、“切换角色提前结束”等无法被引擎自动判定。
3. **新机制与新乘区未结构化**：偏谐/同奏体系（震谐/集谐/骇破·偏移、谐度破坏增幅、偏谐值累积效率、同奏）、无视防御、无视/降低抗性、延奏离场伤害等尚未统一编码。

因此，一条完整的效果（Buff / 机制）应由 **6 组正交 Tag** 描述：
`[词条与乘区 Tag] + [作用对象与范围 Tag] + [模态互斥 Tag] + [触发与生效条件 Tag] + [叠加与互斥规则 Tag] + [机制/转模 Tag]`

---

## 二、词条与乘区 Tag（`StatTag` & `MultiplierZone`）

### 2.1 基础属性与面板词条（对齐 `substat_tiers.json` 与声骸主词条）

| Tag Key | 中文名称 | 所属乘区 / 用途 | 来源覆盖 |
| :--- | :--- | :--- | :--- |
| `hp_flat` / `hp_pct` | 小生命 / 生命% | 生命面板区（白值 × (1 + Σ生命%) + Σ小生命） | 副词条、1/3/4C主词条、武器、套装、共鸣链 |
| `atk_flat` / `atk_pct` | 小攻击 / 攻击% | 攻击面板区（白值 × (1 + Σ攻击%) + Σ小攻击） | 副词条、1/3/4C主词条、武器、套装、共鸣链 |
| `def_flat` / `def_pct` | 小防御 / 防御% | 防御面板区（白值 × (1 + Σ防御%) + Σ小防御） | 副词条、1/3/4C主词条、武器、套装、共鸣链 |
| `crit_rate` | 暴击率 | 双暴乘区（需计入 100% 溢出裁剪） | 副词条、4C主词条、武器、套装、共鸣链、声骸 |
| `crit_dmg` | 暴击伤害 | 双暴乘区（基础 150% + Σ暴伤） | 副词条、4C主词条、武器、套装、共鸣链 |
| `energy_regen` | 共鸣效率 | 充能循环 / 特殊转模输入（基础 100%） | 副词条、3C主词条、武器、套装、声骸 |
| `healing_bonus` | 治疗效果加成 | 治疗乘区 | 4C主词条、套装（隐世/星构/茜染）、声骸、共鸣链 |

### 2.2 伤害加成区（Additive DMG Bonus，彼此加算）

| Tag Key | 中文名称 | 说明 |
| :--- | :--- | :--- |
| `all_dmg_bonus` | 全伤害提升 / 全属性伤害加成 | 对所有属性与技能生效（如无惧浪涛之勇、苍鳞千嶂、弗洛洛4链） |
| `glacio_dmg` | 冷凝伤害加成 | 3C主词条、凝夜白霜、雪落无声之愿、辉萤军势等 |
| `fusion_dmg` | 热熔伤害加成 | 3C主词条、熔山裂谷、奔狼燎原之焰、叹息古龙等 |
| `electro_dmg` | 导电伤害加成 | 3C主词条、彻空冥雷、衔梦照世之心、朔雷之鳞等 |
| `aero_dmg` | 气动伤害加成 | 3C主词条、啸谷长风、愿戴荣光之旅、流云逝尽之空等 |
| `spectro_dmg` | 衍射伤害加成 | 3C主词条、浮星祛暗、此间永驻之光、流金溯真之式等 |
| `havoc_dmg` | 湮灭伤害加成 | 3C主词条、沉日劫明、幽夜隐匿之帷、无冠者等 |
| `basic_dmg` | 普攻伤害加成 | 副词条、流金溯真之式、碎梦亡鬼之魇、罗蕾莱等 |
| `heavy_dmg` | 重击伤害加成 | 副词条、息界同调之律、羽落空尘之歌、飞廉之猩等 |
| `skill_dmg` | 共鸣技能伤害加成 | 副词条、凌冽决断之心、时和岁稔、角等 |
| `liberation_dmg` | 共鸣解放伤害加成 | 副词条、命理崩毁之弦、浩境粼光、哀声鸷等 |
| `echo_skill_dmg` | 声骸技能伤害加成 | 失序彼岸之梦、息界同调之律、梦魇·赫卡忒、蚀脊龙等 |
| `outro_dmg` | 延奏技能伤害加成 | 不绝余音 5 件套（+60%） |
| `coordinated_dmg` | 协同攻击伤害提升 | 高天共奏之曲（+80%）、赫卡忒（+40%）、梦魇·辉萤军势（+30%）、今汐声骸等 |

### 2.3 独立乘区（加深 / 防御 / 抗性 / 倍率）

| Tag Key | 中文名称 | 乘区计算语义 | 典型来源 |
| :--- | :--- | :--- | :--- |
| `all_dmg_deepen` | 全伤害加深 | 独立加深乘区 `(1 + Σ加深)` | 维里奈/白芷/守岸人延奏、无常凶鹭 |
| `<elem>_dmg_deepen` | 属性伤害加深 | 对特定属性伤害独立加深（含 `glacio/fusion/electro/aero/spectro/havoc`） | 绯雪延奏、各属性副C延奏 |
| `<skill>_dmg_deepen` | 技能类型伤害加深 | 对 `basic/heavy/skill/liberation/echo_skill/coordinated` 独立加深 | 散华/桃祈延奏、弗洛洛、玉阙玄华、天之苍苍 |
| `<status>_dmg_deepen` | 异常效应伤害加深 | 对特定异常效应（如光噪、霜渐、电磁）伤害加深 | 菲比延奏/2链、玉阙玄华 |
| `ignore_def_pct` | 无视目标防御% | 防御区减免计算（可带 `skill_scope` / `elem_scope`） | 洛可可、坎特蕾拉、夏空、灯灯、千般渡、云琅、蜃影 |
| `def_shred_pct` | 降低目标防御% | 敌方防御削减 Debuff | 角色共鸣链 / 武器特效 |
| `ignore_res_<elem>` | 无视属性抗性% | 抗性区直接穿透 | 玉阙玄华（无视导电抗性） |
| `res_shred_<elem>` | 降低目标属性抗性% | 敌方抗性削减 Debuff（如减衍射/湮灭抗性） | 漂泊者·衍射/湮灭共鸣链、菲比延奏 |
| `skill_multiplier_pct` | 技能伤害倍率提升 | 直接乘算/加算在技能原始倍率上（非增伤区） | 忌炎、安可、白芷、菲比、莫宁、陆·赫斯、弗洛洛等共鸣链 |

### 2.4 资源、护盾与偏谐/同奏扩展词条

| Tag Key | 中文名称 | 用途说明 |
| :--- | :--- | :--- |
| `resonance_energy_restore` | 共鸣能量回复（固定值） | 缓解充能需求，等价降低 `target_er`（如秧秧、莫特斐、无常凶鹭） |
| `concerto_energy_restore` | 协奏能量回复（固定值） | 缩短循环轴长，提升队伍 DPS（如星序协响、栖霞饮露、安魂、维里奈） |
| `off_tune_buildup_eff` | 偏谐值累积效率% | 影响偏谐/干涉条累积速度（如星构寻辉之环按此转全队攻击、莫宁） |
| `tune_break_amp` | 谐度破坏增幅（点数） | 剪心辑梦之影（+20点）、逆光跃彩之约（每点+0.3%攻击）、陆·赫斯（每10点提加深） |
| `shield_bonus` | 护盾量提升 / 获得护盾 | 触发护盾类套装与武器（桃祈、渊武、鉴心、冥途夜行之灯、荣斗铸锋之冠） |
| `dmg_taken_reduction` | 受到伤害降低% | 生存向词条（部分声骸技能/共鸣链） |

---

## 三、伤害类型与异常/偏谐机制 Tag

### 3.1 角色定位与伤害构成 Tag（`CombatRole` & `DamageType`）

- **倍率基准 (`scaling_stat`)**：`atk`（攻击倍率）、`hp`（生命倍率）、`def`（防御倍率）
- **核心伤害类型 (`damage_type`)**：`basic_dmg`、`heavy_dmg`、`skill_dmg`、`liberation_dmg`、`echo_skill_dmg`、`outro_dmg`、`intro_dmg`、`coordinated_dmg`（标签叠加，如“协同攻击且视为共鸣技能伤害”）
- **辅助/机制标签 (`combat_styles`)**：`主力输出`、`快速协奏`、`生存治疗`、`护盾`、`牵引`、`抗打断`、`凝滞`、`共鸣解放充能`、`协同攻击`、`共振摧毁`

### 3.2 六大属性异常效应 Tag（`ElementalStatus`）

| Tag Key | 中文名称 | 关联属性 | 典型关联套装 / 武器 / 角色 |
| :--- | :--- | :--- | :--- |
| `spectro_frazzle` | 光噪效应 | 衍射 | 此间永驻之光、和光回唱、菲比 |
| `aero_erosion` | 风蚀效应 | 气动 | 愿戴荣光之旅、流云逝尽之空、漂泊者·气动、卡提希娅 |
| `havoc_bane` | 虚湮效应 | 湮灭 | 命理崩毁之弦、羽落空尘之歌、天之苍苍、利维亚坦 |
| `electro_flare` | 电磁效应 | 导电 | 衔梦照世之心、镜影流电之瞬、玉阙玄华 |
| `fusion_burst` | 聚爆效应 | 热熔 | 斑驳粉饰之沫、长路启航之星 |
| `glacio_chafe` | 霜渐效应 | 冷凝 | 雪落无声之愿、羽落空尘之歌、存帧、栖霞饮露、绯雪 |

### 3.3 偏谐与同奏机制 Tag（`TuneAndUnisonStatus`）

- **偏移状态**：`shake_tune_shift`（震谐·偏移）、`cluster_tune_shift`（集谐·偏移）、`shatter_tune_shift`（骇破·偏移）
- **响应与标记**：`shake_tune_resp`（震谐响应）、`cluster_tune_resp`（集谐响应）、`shatter_tune_resp`（骇破响应）、`interference_mark`（干涉标记，莫宁/陆·赫斯）
- **同奏状态**：`unison`（同奏）、`respond_unison`（响应同奏）

---

## 四、作用对象与作用域 Tag（`TargetScope`）

为防止 Buff 错加对象或局部暴伤污染全局面板，必须拆分为 **受众对象** 与 **技能/槽位限定** 两个正交维度：

### 4.1 受众对象（`target`）

| Tag Key | 含义 | 计算引擎处理方式 |
| :--- | :--- | :--- |
| `self` | 仅自身生效 | 计入自身 $P_{\text{base}}$ 与面板 |
| `next_character` | 下一位登场角色（延奏接收者） | 仅在配队轴中传给下一位角色 |
| `active_character` | 队伍中当前登场角色 | 仅对当前站场角色生效 |
| `team` | 附近队伍中所有角色（含自身） | 全队共享，计入自身与队友 |
| `team_excluding_self` | 队伍中除自身以外的角色（如绯雪延奏） | **不可**计入自身面板，仅传给队友 |
| `enemy` | 施加于敌人的 Debuff（减防/减抗/受击易伤） | 视作全队共享乘区（在目标范围内时） |

### 4.2 作用范围限定（`effect_scope`）

| 维度 | Tag Key / 结构 | 典型案例 |
| :--- | :--- | :--- |
| **模态限定** `mode_scope` | `all` / `[mode_id, ...]` | 洛瑟菈（`frost_chafe` vs `echo_skill`）、爱弥斯（`shake_tune` vs `fusion_burst`）、琳奈/莫宁（`shake_tune` vs `cluster_tune`） |
| **技能范围** `skill_scope` | `global`（全局）/ `basic_dmg` / `heavy_dmg` / `skill_dmg` / `liberation_dmg` / `echo_skill_dmg` / `specific_skill_id` | 守岸人6链（仅变奏暴伤+500%）、绯雪6链（仅特定回路暴伤+500%）、听唤语义之愿（仅声骸技能暴击+20%）、千般渡（仅重击暴击+24%） |
| **属性范围** `elem_scope` | `all` / `glacio` / `fusion` / `electro` / `aero` / `spectro` / `havoc` | 云琅（仅气动伤害无视防御） |
| **声骸槽位** `slot_scope` | `any_slot` / `primary_slot_only` | 罗蕾莱、异构武装、赫卡忒、梦魇系列、角鳄等 66 个声骸的“在首位装配时”词条 |
| **角色限定** `char_scope` | `any` / `character_ids: [...]` | 无妄者（漂泊者·湮灭）、芙露德莉斯（卡提希娅/漂泊者·气动）、辛吉勒姆（爱弥斯）、梦魇亚当·重锤（露西/丽贝卡） |

---

## 五、双模态角色拆分与单模态互斥规范（`ModeScope`）

部分角色存在**共鸣模态**（双模态）切换机制，不同模态会直接改变角色的**核心伤害类型、异常/偏谐体系、自身与团队 Buff、技能倍率转化乃至推荐套装与配队**。根据产品规范，双模态角色在本地档案、Tag 归类与后续所有计算/展示中**必须拆分为独立实体，且每次只能选择一种模态查看与计算**。

### 5.1 拆分与单模态隔离原则
1. **独立建档 ID**：采用 `<base_id>__<mode_id>`（或独立档案 `id` + `base_character_id` + `mode_id`）标识每个模态，例如：
   - **洛瑟菈（`1109`）**：拆分为 `1109__frost_chafe`（共鸣模态·霜渐：普攻伤害核心、霜渐效应、降冷凝抗性）与 `1109__echo_skill`（共鸣模态·声骸：声骸技能伤害核心、全队声骸加成、延奏声骸加深）。
   - **爱弥斯（`1210`）**：拆分为 `1210__shake_tune`（共鸣模态·震谐：震谐·偏移/震谐伤害）与 `1210__fusion_burst`（共鸣模态·聚爆：聚爆效应）。
   - **琳奈（`lynae`）/ 莫宁（`mornye`）等偏谐双模态**：按 `shake_tune`（震谐响应）与 `cluster_tune`（集谐响应）拆分为互斥模态。
   - **区分说明**：多属性漂泊者（衍射/湮灭/气动/导电）在底层已是独立 `id`；而菲比（赦罪主C / 告解辅C）属于局内战斗状态切换，若需分开评估也可按同构多构筑（Build Profile）处理，但需与库街区同步的“共鸣模态”字段区分来源。
2. **全链路单模态互斥**：
   - 角色墙、二级战力页、声骸微浮层选角、Buff 勾选栏、配队战力、声骸适配推荐等**所有后续界面与计算入口，均只能针对选定的单一模态进行**。
   - **严禁跨模态混算**：计算某模态的 $P_{\text{base}}$、副词条权重、DPR/DPS 与队友增益时，另一模态的伤害类型转换、专属 Buff、延奏效果与套装推荐**全部强制过滤**（`mode_scope` 不匹配即不生效）。
   - 同一支 3 人配队中，同一 `base_character_id` 的两个模态**互斥不可同时上场**。

### 5.2 模态专属 Tag 字段
- `base_character_id`: 原始角色 ID（用于关联库街区账号拥有的角色实体、共鸣链等级、武器与头像，以及同角色不同模态的配队互斥校验）。
- `mode_id`: 当前模态唯一标识（如 `frost_chafe` / `echo_skill` / `shake_tune` / `cluster_tune` / `fusion_burst`）。
- `mode_label`: 模态展示名（如 `共鸣模态·霜渐`、`共鸣模态·声骸`）。
- `mode_scope`（挂在技能分段、Buff、推荐套装与权重覆写上）: 标明该条目仅在指定 `mode_id` 下生效；公共部分标为 `"all"`。

---

## 六、触发与生效条件 Tag（`ConditionTag`）

将所有角色、武器、套装、声骸技能中的自然语言条件归纳为 **5 大类标准条件原语**：

### 6.1 面板与状态门槛（`StateCondition`）
- `always`：无条件常驻（如武器副属性、2件套效果、首位声骸常驻属性）
- `er_gte(threshold_pct)`：共鸣效率达到阈值（如无惧浪涛之勇 `er >= 250%`）
- `resonance_energy_zero`：共鸣能量为 0（如失序彼岸之梦 3 件套）
- `hp_below_pct(pct)`：目标或自身生命低于百分比（如维里奈治疗低血量角色）
- `while_shielded`：自身处于护盾保护期间（如桃祈共鸣链）
- `has_custom_stack(name, min_stacks)`：持有指定角色专属资源/层数（如白芷 4 点【念意】、绯雪 2/3 层【雪锈】、赫奕流明【灼羽】）

### 6.2 技能施放与伤害命中（`ActionCondition`）
- `on_intro`：施放变奏技能登场时（啸谷长风、浮星祛暗、伪作的神王、苍鳞千嶂）
- `on_outro`：施放延奏技能时（轻云出月、幽夜隐匿之帷、逆光跃彩之约、无常凶鹭）
- `on_skill` / `on_skill_hit`：施放或命中共鸣技能时（熔山裂谷、彻空冥雷、凌冽决断之心、千古洑流）
- `on_liberation`：施放共鸣解放时（奔狼燎原之焰、凌冽决断之心、诸方玄枢、不灭航路）
- `on_echo_skill` / `on_echo_hit`：施放或命中声骸技能时（息界同调之律、听唤语义之愿、弗洛洛4链）
- `on_basic` / `on_heavy`：使用或命中普攻/重击时（沉日劫明、凝夜白霜、流金溯真之式、焚羽猎魔之影）
- `on_coordinated_crit`：协同攻击命中且暴击时（高天共奏之曲）
- `on_concerto_consume(lt_100?)`：消耗协奏能量时（裁春、沉冥 `< 100` 点）

### 6.3 辅助与生存事件（`SupportCondition`）
- `on_heal`：为友方/队伍提供治疗时（隐世回光、星构寻辉之环、茜染怀想之花、星序协响、安魂）
- `on_gain_shield`：获得护盾时（冥途夜行之灯、荣斗铸锋之冠、千般渡）

### 6.4 异常效应与偏谐/同奏事件（`StatusCondition`）
- `on_apply_status(status_tag)`：为敌人添加指定异常或偏移（此间永驻之光、流云逝尽之空、命理崩毁之弦、碎梦亡鬼之魇、清邪荡煞之心、镜影流电之瞬、长路启航之星等）
- `on_hit_enemy_with_status(status_tag, min_stacks)`：攻击存在指定异常（及最低层数）的敌人（愿戴荣光之旅、此间永驻之光 `>= 10` 层、和光回唱、无妄者/利维亚坦/梦魇哀声鸷）
- `on_unison` / `on_respond_unison`：自身获得同奏或响应同奏（茜染怀想之花、衔梦照世之心、沉冥、玉阙玄华、安魂）

### 6.5 站场位置与切换约束（`FieldCondition`）
- `while_on_field`：仅在场/作为登场角色时生效或叠层（不绝余音、琼枝冰绡第一段）
- `while_off_field`：仅不在场/后台时生效（掣傀之手额外攻击、琼枝冰绡第二段、弗洛洛指挥状态）
- `expire_on_switch`：切换至其他角色时效果提前结束（散华/桃祈延奏、裁春、逆光跃彩之约、千般渡、沉冥）

---

## 七、叠加、时间、互斥与转模规则 Tag

### 7.1 叠加与互斥（`StackingAndMutex`）
- `max_stacks`: 最大可叠加层数（如 2 / 3 / 4 / 5 / 6 / 14 / 15 层）
- `trigger_cd_sec`: 触发冷却时间（如 `0.1s` / `0.5s` / `1.0s` / `1.5s` / `20s`）
- `duration_sec`: 持续时间（秒）；`0` 或 `null` 表示常驻
- `mutex_group`: 同名不可叠加组（如“同名效果之间不可叠加”的团队攻击套/武器，或“同名效果之间取最高值”，如隐世回光、茜染怀想之花、星构寻辉之环、剪心辑梦之影、星序协响、玉阙玄华等）
- `unique_echo_name_stack`: 同名声骸仅计 1 次叠层（息界同调之律 3 件套）

### 7.2 转模规则（`ConversionRule`）
用于 `scorer-core` 动态推导副词条边际权重（如守岸人、布兰特、星构寻辉之环、羽落空尘之歌、逆光跃彩之约、莫宁、陆·赫斯）：
```json
{
  "from_stat": "energy_regen | off_tune_buildup_eff | tune_break_amp",
  "to_stat": "crit_rate | crit_dmg | atk_flat | atk_pct | all_dmg_deepen",
  "target": "self | team | next_character",
  "threshold": 100.0,
  "cap": 250.0,
  "ratio_per_unit": 0.2,
  "unit": "1_pct | 1_point | 10_points"
}
```

---

## 八、推荐的统一结构化 JSON Schema（供后续计算直接使用）

```json
{
  "effect_id": "feixue_s6_skill_crit_dmg",
  "source": "sequence_6",
  "min_sequence": 6,
  "stat": "crit_dmg",
  "value_pct": 500.0,
  "target": "self",
  "effect_scope": {
    "mode_scope": "all",
    "skill_scope": ["预求我身·见心", "预求我身·归刃"],
    "elem_scope": "all",
    "slot_scope": "any_slot",
    "char_scope": ["feixue"]
  },
  "conditions": [
    { "type": "always" }
  ],
  "stacking": {
    "max_stacks": 1,
    "duration_sec": null,
    "trigger_cd_sec": 0,
    "mutex_group": null
  },
  "scorer_hint": {
    "include_in_p_base": false,
    "include_in_dpr": true,
    "ui_toggleable": false,
    "reason": "仅作用于特定共鸣回路技能倍率，不计入全局暴伤底座"
  }
}
```

### 在 `scorer-core` 中的计算映射原则
1. **单件权重微扰（$P_{\text{base}}$）**：
   - 仅纳入 `effect_scope.skill_scope == "global"` 且 `target in ["self", "team", "active_character"]` 的效果；
   - `skill_scope` 限定到具体技能的效果（如守岸人/绯雪 6 链）**不进全局 $P_{\text{base}}$**，仅在 **DPR/DPS 循环计算** 中按对应技能分段乘算，并通过 `sequence_weight_overrides` 微调暴伤边际权重；
   - `team_excluding_self`（如绯雪延奏）不计入自身面板，仅在配队计算时传给队友。
2. **套装与 3+2 散搭校验**：
   - 依据套装的 `conditions`（如是否需要 `spectro_frazzle` / `aero_erosion` / `echo_skill_dmg` / `shield` / `heal`）与目标角色的 `combat_styles` / 队友提供的标签做交集匹配，从而准确判断套装对当前角色是否真正生效。
3. **微浮层折叠式 Buff 勾选栏**：
   - `always` 类效果默认自动激活；
   - 依赖队友或特定实战状态的效果（如 `next_character` 延奏、`on_apply_status`、`on_unison`、`on_heal`、`on_gain_shield`、`expire_on_switch`）暴露为可勾选的实战开关，支持一键重算。

---

## 九、属性面板与伤害计算公式（社区共识基准）

> 以下公式结合《鸣潮》社区实测共识与本项目的 `StatTag` 体系整理，供 `scorer-core` 在构建基准面板 $P_{\text{base}}$、计算乘区微扰权重 $W_i$ 及单人/配队循环 DPR/DPS 时直接实现。

### 9.1 角色属性面板计算公式

游戏内角色属性由 **白值（基础属性）** 与 **黄值（外部加成）** 构成，百分比词条仅放大白值：

$$\begin{aligned}
\text{面板攻击} &= (\text{角色基础攻击} + \text{武器基础攻击}) \times (1 + \Sigma \text{atk\_pct}) + \Sigma \text{atk\_flat} + \text{转模攻击} \\
\text{面板生命} &= \text{角色基础生命} \times (1 + \Sigma \text{hp\_pct}) + \Sigma \text{hp\_flat} \\
\text{面板防御} &= \text{角色基础防御} \times (1 + \Sigma \text{def\_pct}) + \Sigma \text{def\_flat} \\
\text{面板暴击率} &= \min\big(100\%,\; 5\% + \Sigma \text{crit\_rate} + \text{转模暴击}\big) \\
\text{面板暴击伤害} &= 150\% + \Sigma \text{crit\_dmg} + \text{转模暴伤} \\
\text{面板共鸣效率} &= 100\% + \Sigma \text{energy\_regen}
\end{aligned}$$

> 说明：
> - 角色基础暴击率为 `5%`，基础暴击伤害为 `150%`（即暴击时造成 `1.5x` 伤害），基础共鸣效率为 `100%`。
> - `crit_rate` 计算暴击期望时上限封顶于 `100%`；局部技能暴击（带 `skill_scope`）在对应技能结算时先与全局暴击相加再做 `100%` 裁剪，**不计入全局面板**。

---

### 9.2 常规直伤计算公式（7 大独立乘区）

对于角色的常规技能直伤，最终期望伤害为 7 个独立乘区的连乘：

$$\text{期望伤害} = \text{属性基数} \times \text{技能倍率区} \times \text{伤害加成区} \times \text{伤害加深区} \times \text{暴击期望区} \times \text{防御乘区} \times \text{抗性乘区}$$

#### 1. 属性基数区（`BaseStat`）
按技能的 `scaling_stat` Tag 取对应实战面板值（`面板攻击` / `面板生命` / `面板防御`）。

#### 2. 技能倍率区（`MultiplierZone`）
$$\text{有效倍率} = \text{技能基础倍率} \times (1 + \Sigma \text{skill\_multiplier\_pct})$$
> 注：部分共鸣链写明“伤害倍率提升 X%”（如忌炎、安可、莫宁等）作用于本乘区，与“伤害加成区”独立乘算；少数明确写“额外增加 X% 攻击的倍率”则为加算。

#### 3. 伤害加成区（`DamageBonusZone`，同区加算）
$$\text{伤害加成区} = 1 + \Sigma \text{all\_dmg\_bonus} + \Sigma \text{对应属性\_dmg} + \Sigma \text{对应技能类型\_dmg}$$
- 若某段伤害同时具备多个类型标签（如“协同攻击且视为共鸣技能伤害”或“声骸技能伤害”），则所有命中的 `skill_dmg` / `coordinated_dmg` / `echo_skill_dmg` 加成**彼此加算**。

#### 4. 伤害加深区（`DeepenZone`，独立乘区）
$$\text{伤害加深区} = 1 + \Sigma \text{all\_dmg\_deepen} + \Sigma \text{对应属性\_dmg\_deepen} + \Sigma \text{对应技能类型\_dmg\_deepen}$$
- 伤害加深（含延奏加深、易伤）**独立于伤害加成区**，与增伤区呈**乘算**关系；同一技能命中的多个加深来源内部彼此加算。

#### 5. 暴击期望区（`CritZone`）
$$\begin{aligned}
\text{EffCritRate} &= \text{clamp}\big(5\% + \Sigma \text{全局 crit\_rate} + \Sigma \text{局部 crit\_rate},\; 0\%,\; 100\%\big) \\
\text{EffCritDmg} &= 150\% + \Sigma \text{全局 crit\_dmg} + \Sigma \text{局部 crit\_dmg} \\
\text{暴击期望区} &= 1 + \text{EffCritRate} \times (\text{EffCritDmg} - 1)
\end{aligned}$$

#### 6. 防御乘区（`DefenseZone`）
社区公认怪物防御力近似随等级线性成长：$\text{EnemyDEF} = 792 + 8 \times \text{Lv}_{\text{敌}}$。计入减防（`def_shred_pct`）与无视防御（`ignore_def_pct`）后：

$$\text{DefMult} = \frac{800 + 8 \times \text{Lv}_{\text{攻}}}{(800 + 8 \times \text{Lv}_{\text{攻}}) + \text{EnemyDEF} \times (1 - \Sigma \text{def\_shred\_pct}) \times (1 - \Sigma \text{ignore\_def\_pct})}$$

> 常见基准：90 级角色打 90 级标准敌人（无减防/无视防御）时，$\text{DefMult} \approx 0.50$（即防御减免约一半伤害）。

#### 7. 抗性乘区（`ResistanceZone`，三段分段函数）
令目标最终有效抗性为：
$$\text{TotalRES} = \text{BaseRES}_{\text{敌}} - \Sigma \text{res\_shred\_<elem>} - \Sigma \text{ignore\_res\_<elem>}$$
按社区实测分段函数计算：
$$\text{ResMult} = \begin{cases} 1 - \dfrac{\text{TotalRES}}{2}, & \text{TotalRES} \le 0 \quad (\text{负抗性收益减半}) \\[8pt] 1 - \text{TotalRES}, & 0 < \text{TotalRES} < 80\% \quad (\text{常规正抗性}) \\[8pt] \dfrac{1}{1 + 5 \times \text{TotalRES}}, & \text{TotalRES} \ge 80\% \quad (\text{高抗性衰减}) \end{cases}$$

> 常见敌人基础抗性基准：大世界常规怪非同属 `10%` / 同属 `40%`；逆境深塔/高难 Boss 非同属 `20%`（常用默认评测基准） / 同属 `60%`。

---

### 9.3 异常效应伤害公式（光噪 / 风蚀 / 虚湮 / 聚爆 / 电磁 / 霜渐）

异常效应（DOT/特殊结算）走**等级模组**路线，**完全不吃角色的攻击/生命/防御面板、常规伤害加成区与双暴区**：

$$\text{异常效应伤害} = \text{等级基础系数}(\text{Lv}_{\text{施加者}}) \times \text{层数倍率}(\text{Stacks}) \times (1 + \Sigma \text{对应异常\_dmg\_deepen}) \times \text{DefMult} \times \text{ResMult}$$

> 计算提示：对于依赖异常效应输出或辅助的角色（如菲比告解、漂泊者·气动、洛瑟菈霜渐模态），副词条中双暴与攻击对效应本身无直接加成，评估配装时需区分**直伤占比**与**效应占比**。

---

### 9.4 治疗量与护盾量公式

$$\begin{aligned}
\text{治疗量} &= (\text{基数属性} \times \text{治疗倍率} + \text{固定治疗量}) \times (1 + \Sigma \text{healing\_bonus}) \\
\text{护盾量} &= (\text{基数属性} \times \text{护盾倍率} + \text{固定护盾量}) \times (1 + \Sigma \text{shield\_bonus})
\end{aligned}$$
