#!/usr/bin/env python3
"""
鸣潮（Wuthering Waves）全量角色、武器、声骸数据一键抓取与文档生成脚本
- 数据来源: encore.moe API v2 (https://api-v2.encore.moe/api)
- 零第三方依赖: 仅使用 Python 3 标准库，可在 macOS / Windows / Linux 直接运行
"""

from __future__ import annotations

import argparse
import concurrent.futures
import html
import json
import re
import sys
import time
import urllib.error
import urllib.request
from pathlib import Path
from typing import Any

BASE_URL = "https://api-v2.encore.moe/api"
USER_AGENT = "Mozilla/5.0 (compatible; Google-Agent; +https://developers.google.com/crawling/docs/crawlers-fetchers/google-agent)"

RARITY_TO_COST: dict[int, tuple[int, str]] = {
    0: (1, "轻波级"),
    1: (3, "巨浪级"),
    2: (4, "怒涛级"),
    3: (4, "海啸级"),
}

# 经核验的鸣潮声骸主副词条离散档位与概率基准（来源: Wuthering Waves Wiki & 韩国官方公示）
ECHO_SUBSTAT_TIERS: list[dict[str, Any]] = [
    {
        "name": "暴击率",
        "tiers": ["6.3%", "6.9%", "7.5%", "8.1%", "8.7%", "9.3%", "9.9%", "10.5%"],
        "probs": "23.33%×3 / 8.00%×3 / 3.00%×2",
    },
    {
        "name": "暴击伤害",
        "tiers": ["12.6%", "13.8%", "15.0%", "16.2%", "17.4%", "18.6%", "19.8%", "21.0%"],
        "probs": "23.33%×3 / 8.00%×3 / 3.00%×2",
    },
    {
        "name": "攻击%",
        "tiers": ["6.4%", "7.1%", "7.9%", "8.6%", "9.4%", "10.1%", "10.9%", "11.6%"],
        "probs": "6.80% / 7.77% / 20.39% / 24.27% / 17.48% / 14.56% / 5.83% / 2.91%",
    },
    {
        "name": "生命%",
        "tiers": ["6.4%", "7.1%", "7.9%", "8.6%", "9.4%", "10.1%", "10.9%", "11.6%"],
        "probs": "同攻击%",
    },
    {
        "name": "防御%",
        "tiers": ["8.1%", "9.0%", "10.0%", "10.9%", "11.8%", "12.8%", "13.8%", "14.7%"],
        "probs": "同攻击%",
    },
    {
        "name": "共鸣效率",
        "tiers": ["6.8%", "7.6%", "8.4%", "9.2%", "10.0%", "10.8%", "11.6%", "12.4%"],
        "probs": "同攻击%",
    },
    {
        "name": "普攻伤害加成",
        "tiers": ["6.4%", "7.1%", "7.9%", "8.6%", "9.4%", "10.1%", "10.9%", "11.6%"],
        "probs": "同攻击%",
    },
    {
        "name": "重击伤害加成",
        "tiers": ["6.4%", "7.1%", "7.9%", "8.6%", "9.4%", "10.1%", "10.9%", "11.6%"],
        "probs": "同攻击%",
    },
    {
        "name": "共鸣技能伤害加成",
        "tiers": ["6.4%", "7.1%", "7.9%", "8.6%", "9.4%", "10.1%", "10.9%", "11.6%"],
        "probs": "同攻击%",
    },
    {
        "name": "共鸣解放伤害加成",
        "tiers": ["6.4%", "7.1%", "7.9%", "8.6%", "9.4%", "10.1%", "10.9%", "11.6%"],
        "probs": "同攻击%",
    },
    {
        "name": "小生命（HP）",
        "tiers": ["320", "360", "390", "430", "470", "510", "540", "580"],
        "probs": "同攻击%",
    },
    {
        "name": "小攻击（ATK）",
        "tiers": ["30", "40", "50", "60"],
        "probs": "6.80% / 52.43% / 37.86% / 2.91%",
    },
    {
        "name": "小防御（DEF）",
        "tiers": ["40", "50", "60", "70"],
        "probs": "14.56% / 44.66% / 32.04% / 8.74%",
    },
]

ECHO_MAINSTAT_TABLE: list[tuple[str, str, str]] = [
    ("1-COST（轻波级）", "生命 456 → 2280", "生命% 22.8% / 攻击% 18.0% / 防御% 18.0%"),
    (
        "3-COST（巨浪级）",
        "攻击 20 → 100",
        "冷凝/热熔/导电/气动/衍射/湮灭伤害加成 30.0% / 共鸣效率 32.0% / 生命% 30.0% / 攻击% 30.0% / 防御% 38.0%",
    ),
    (
        "4-COST（怒涛/海啸级）",
        "攻击 30 → 150",
        "暴击率 22.0% / 暴击伤害 44.0% / 治疗效果加成 26.0% / 生命% 33.0% / 攻击% 33.0% / 防御% 41.5%",
    ),
]


def http_get_json(url: str, retries: int = 3, timeout: int = 20) -> Any:
    headers = {"User-Agent": USER_AGENT, "Accept": "application/json"}
    last_err: Exception | None = None
    for attempt in range(1, retries + 1):
        try:
            req = urllib.request.Request(url, headers=headers)
            with urllib.request.urlopen(req, timeout=timeout) as resp:
                return json.loads(resp.read().decode("utf-8"))
        except (urllib.error.URLError, TimeoutError, json.JSONDecodeError) as exc:
            last_err = exc
            if attempt < retries:
                time.sleep(0.5 * attempt)
    raise RuntimeError(f"请求失败 ({url}): {last_err}")


def clean_text(text: Any) -> str:
    if text is None:
        return ""
    if isinstance(text, dict):
        text = text.get("Content") or text.get("Name") or text.get("Title") or ""
    s = html.unescape(str(text))
    s = re.sub(r"<br\s*/?>", "\n", s, flags=re.IGNORECASE)
    s = re.sub(r"<[^>]+>", "", s)
    s = s.replace("\r\n", "\n").replace("\r", "\n")
    s = re.sub(r"[ \t]+\n", "\n", s)
    return re.sub(r"\n{3,}", "\n\n", s).strip()


def md_cell(text: Any) -> str:
    return clean_text(text).replace("\n", " ").replace("|", "\\|")


def fmt_num(val: Any) -> str:
    if isinstance(val, float):
        return f"{val:.2f}".rstrip("0").rstrip(".")
    return str(val)


def fetch_category(
    lang: str,
    endpoint: str,
    list_key: str,
    cache_dir: Path,
    refresh: bool,
    offline: bool,
    workers: int,
) -> list[dict[str, Any]]:
    cache_dir.mkdir(parents=True, exist_ok=True)
    index_file = cache_dir / "_index.json"

    if offline:
        raw_index = json.loads(index_file.read_text(encoding="utf-8"))
    elif index_file.exists() and not refresh:
        raw_index = json.loads(index_file.read_text(encoding="utf-8"))
    else:
        print(f"[抓取索引] {BASE_URL}/{lang}/{endpoint}", flush=True)
        raw_index = http_get_json(f"{BASE_URL}/{lang}/{endpoint}")
        index_file.write_text(json.dumps(raw_index, ensure_ascii=False, indent=2), encoding="utf-8")

    items = raw_index.get(list_key, []) if isinstance(raw_index, dict) else raw_index
    ids = [str(item["Id"]) for item in items if isinstance(item, dict) and "Id" in item]
    print(f"  -> 发现 {len(ids)} 条 {endpoint} 记录", flush=True)

    def fetch_one(item_id: str) -> dict[str, Any] | None:
        detail_file = cache_dir / f"{item_id}.json"
        if detail_file.exists() and (offline or not refresh):
            return json.loads(detail_file.read_text(encoding="utf-8"))
        if offline:
            return None
        try:
            data = http_get_json(f"{BASE_URL}/{lang}/{endpoint}/{item_id}")
            detail_file.write_text(json.dumps(data, ensure_ascii=False, indent=2), encoding="utf-8")
            return data
        except Exception as exc:
            print(f"  [警告] {endpoint}/{item_id} 拉取失败: {exc}", file=sys.stderr, flush=True)
            return None

    results: list[dict[str, Any]] = []
    with concurrent.futures.ThreadPoolExecutor(max_workers=workers) as pool:
        for detail in pool.map(fetch_one, ids):
            if isinstance(detail, dict):
                results.append(detail)

    print(f"  -> 成功加载 {len(results)}/{len(ids)} 条 {endpoint} 详情", flush=True)
    return results


def render_characters_md(characters: list[dict[str, Any]]) -> str:
    chars = sorted(
        characters,
        key=lambda c: (-(c.get("QualityId") or 0), int(c.get("Id") or 0)),
    )
    lines = [
        "# 鸣潮全角色资料库（含技能原文与逐段伤害类型）",
        "",
        f"共收录 **{len(chars)}** 名共鸣者（数据来源：[encore.moe API v2](https://api-v2.encore.moe/_docs/scalar) `zh-Hans`）。",
        "",
        "## 一、全角色总览表",
        "",
        "| ID | 角色名称 | 星级 | 属性 | 武器类型 | 战斗风格 | Lv.90 生命 / 攻击 / 防御 |",
        "| :--- | :--- | :--- | :--- | :--- | :--- | :--- |",
    ]

    for ch in chars:
        cid = ch.get("Id", "-")
        name = clean_text(ch.get("Name")) or "未知角色"
        rarity = ch.get("QualityId", "-")
        element = ch.get("ElementName") or "-"
        wtype = ch.get("WeaponTypeName") or "-"
        tags = [clean_text(t.get("TagName")) for t in (ch.get("Tags") or []) if isinstance(t, dict)]
        tag_str = " / ".join(t for t in tags if t) or "-"

        prop_90 = {}
        for p in ch.get("Properties") or []:
            gv = p.get("GrowthValues") or []
            if gv:
                prop_90[p.get("Name", "")] = fmt_num(gv[-1].get("value", "-"))
        stat_90 = f"{prop_90.get('生命', '-')} / {prop_90.get('攻击', '-')} / {prop_90.get('防御', '-')}"
        lines.append(
            f"| `{cid}` | **{md_cell(name)}** | {rarity}★ | {md_cell(element)} | {md_cell(wtype)} | {md_cell(tag_str)} | {stat_90} |"
        )

    lines.extend(["", "## 二、各角色完整档案（基础数值、技能原文、逐段伤害类型与共鸣链）", ""])

    for ch in chars:
        cid = ch.get("Id", "-")
        name = clean_text(ch.get("Name")) or "未知角色"
        rarity = ch.get("QualityId", "-")
        element = ch.get("ElementName") or "-"
        wtype = ch.get("WeaponTypeName") or "-"
        tags = ch.get("Tags") or []

        lines.append(f"### {name}（{rarity}★ · {element} · {wtype} · ID `{cid}`）")
        lines.append("")
        if tags:
            tag_desc = "；".join(
                f"**{clean_text(t.get('TagName'))}**（{clean_text(t.get('TagDesc'))}）"
                for t in tags
                if isinstance(t, dict) and t.get("TagName")
            )
            lines.append(f"- **战斗风格**：{tag_desc}")

        # 基础数值表（Lv.1 与 Lv.90）
        props = ch.get("Properties") or []
        if props:
            lines.extend(
                [
                    "",
                    "#### 基础数值",
                    "",
                    "| 属性 | Lv.1 | Lv.90（满级） |",
                    "| :--- | :--- | :--- |",
                ]
            )
            for p in props:
                pname = p.get("Name", "-")
                gv = p.get("GrowthValues") or []
                v1 = fmt_num(gv[0].get("value", "-")) if gv else fmt_num(p.get("BaseValue", "-"))
                v90 = fmt_num(gv[-1].get("value", "-")) if gv else "-"
                lines.append(f"| {md_cell(pname)} | {v1} | {v90} |")

        # 技能原文、招式数值倍率与逐段伤害类型
        skills = ch.get("Skills") or []
        if skills:
            lines.extend(["", "#### 技能说明、招式倍率与逐段伤害类型", ""])
            for sk in skills:
                sk_type = clean_text(sk.get("SkillType"))
                sk_name = clean_text(sk.get("SkillName"))
                sk_desc = clean_text(sk.get("SkillDescribe"))
                attrs = sk.get("SkillAttributes") or []
                dmg_list = sk.get("DamageList") or []

                lines.append(f"##### {sk_type} · {sk_name}")
                lines.append("")
                if sk_desc:
                    lines.append("**技能描述原文**：")
                    lines.append("")
                    lines.append(sk_desc)
                    lines.append("")

                if attrs:
                    lines.append("**招式数值倍率表**：")
                    lines.append("")
                    lines.append("| 招式 / 数值项 | Lv.1 | Lv.6 | Lv.10 |")
                    lines.append("| :--- | :--- | :--- | :--- |")
                    for at in attrs:
                        aname = md_cell(at.get("attributeName", "-"))
                        vals = at.get("values") or []
                        v1 = md_cell(vals[0]) if len(vals) >= 1 else "-"
                        v6 = md_cell(vals[5]) if len(vals) >= 6 else (md_cell(vals[-1]) if vals else "-")
                        v10 = md_cell(vals[9]) if len(vals) >= 10 else (md_cell(vals[-1]) if vals else "-")
                        lines.append(f"| {aname} | {v1} | {v6} | {v10} |")
                    lines.append("")

                if dmg_list:
                    lines.append("**逐段伤害类型与结算属性（DamageList）**：")
                    lines.append("")
                    lines.append("| 段号 | 伤害ID | 伤害类型 | 子类型 / 性质 | 结算属性 | Lv.1 倍率 | Lv.10 倍率 |")
                    lines.append("| :--- | :--- | :--- | :--- | :--- | :--- | :--- |")
                    for dm in dmg_list:
                        entry_no = dm.get("EntryNumber", "-")
                        dm_id = dm.get("Id", "-")
                        dm_type = md_cell(dm.get("Type") or "-")
                        sub_type = md_cell(dm.get("SubType") or "")
                        dmg_kind = md_cell(dm.get("DmgType") or "-")
                        kind_cell = f"{dmg_kind} / {sub_type}" if sub_type else dmg_kind
                        prop_name = md_cell(dm.get("PropertyName") or "-")
                        rates = dm.get("RateLv") or []
                        r1 = md_cell(rates[0]) if len(rates) >= 1 else "-"
                        r10 = md_cell(rates[9]) if len(rates) >= 10 else (md_cell(rates[-1]) if rates else "-")
                        lines.append(
                            f"| {entry_no} | `{dm_id}` | {dm_type} | {kind_cell} | {prop_name} | {r1} | {r10} |"
                        )
                    lines.append("")

        # 共鸣链（命座）
        chains = ch.get("ResonantChain") or []
        if chains:
            lines.extend(["", "#### 共鸣链（命座）效果", ""])
            for node in sorted(chains, key=lambda x: x.get("GroupIndex", 0)):
                idx = node.get("GroupIndex", "-")
                nname = clean_text(node.get("NodeName"))
                ndesc = clean_text(node.get("AttributesDescription")).replace("\n", " ")
                lines.append(f"{idx}. **{nname}**：{ndesc}")

        lines.append("")

    return "\n".join(lines)


def render_weapons_md(weapons: list[dict[str, Any]]) -> str:
    wps = sorted(
        weapons,
        key=lambda w: (-(w.get("QualityId") or 0), w.get("WeaponType") or 0, int(w.get("ItemId") or 0)),
    )
    lines = [
        "# 鸣潮全武器资料库",
        "",
        f"共收录 **{len(wps)}** 把武器（数据来源：[encore.moe API v2](https://api-v2.encore.moe/_docs/scalar) `zh-Hans`）。",
        "",
        "| ID | 武器名称 | 星级 | 类型 | 基础属性（Lv.1 → Lv.90） | 谐振名称与 1–5 阶效果 |",
        "| :--- | :--- | :--- | :--- | :--- | :--- |",
    ]

    for wp in wps:
        wid = wp.get("ItemId", "-")
        name = md_cell(wp.get("WeaponName") or "未知武器")
        rarity = wp.get("QualityId", "-")
        wtype = md_cell(wp.get("WeaponTypeName") or "-")

        prop_parts = []
        for p in wp.get("Properties") or []:
            pname = p.get("Name", "")
            gv = p.get("GrowthValues") or []
            if gv:
                prop_parts.append(f"{pname}: {gv[0].get('Value', '-')} → {gv[-1].get('Value', '-')}")
            else:
                prop_parts.append(f"{pname}: {p.get('BaseValue', '-')}")
        stat_str = md_cell("；".join(prop_parts) or "-")

        rname = md_cell(wp.get("ResonName") or "")
        rdesc = md_cell(wp.get("Desc") or "-")
        effect_str = f"**{rname}**：{rdesc}" if rname else rdesc
        lines.append(f"| `{wid}` | **{name}** | {rarity}★ | {wtype} | {stat_str} | {effect_str} |")

    return "\n".join(lines) + "\n"


def render_echoes_md(echoes: list[dict[str, Any]]) -> str:
    ecs = sorted(
        echoes,
        key=lambda e: (-(RARITY_TO_COST.get(e.get("Rarity", -1), (0, ""))[0]), int(e.get("MonsterId") or 0)),
    )
    lines = [
        "# 鸣潮全声骸、词条档位与合鸣套装资料库",
        "",
        f"共收录 **{len(ecs)}** 个声骸（动态数据来源：[encore.moe API v2](https://api-v2.encore.moe/_docs/scalar) `zh-Hans`；主副词条离散档位与概率来源：[Wuthering Waves Wiki](https://wutheringwaves.fandom.com/wiki/Echo/Stats)）。",
        "",
        "## 一、声骸基础主词条满级数值（5 星 +25）",
        "",
        "| COST 等级 | 固定副主词条（+0 → +25） | 可选随机主词条（+25 满级） |",
        "| :--- | :--- | :--- |",
    ]
    for cost, fixed_stat, main_pool in ECHO_MAINSTAT_TABLE:
        lines.append(f"| **{cost}** | {fixed_stat} | {main_pool} |")

    lines.extend(
        [
            "",
            "## 二、声骸副词条种类与精确离散档位（共 13 种）",
            "",
            "| 词条名称 | 离散档位（1档 → 满档） | 官方各档位出现概率分布 |",
            "| :--- | :--- | :--- |",
        ]
    )
    for row in ECHO_SUBSTAT_TIERS:
        lines.append(f"| **{row['name']}** | `{' / '.join(row['tiers'])}` | {row['probs']} |")

    sonata_sets: dict[str, list[tuple[int, str]]] = {}
    for ec in ecs:
        fd = ec.get("FetterDetails") or {}
        if isinstance(fd, dict):
            for sname, sinfo in fd.items():
                if sname not in sonata_sets and isinstance(sinfo, dict):
                    keys = sinfo.get("EffectKeys") or []
                    descs = sinfo.get("EffectDescriptions") or []
                    pairs = [(keys[i], clean_text(descs[i])) for i in range(min(len(keys), len(descs)))]
                    sonata_sets[sname] = pairs

    lines.extend(
        [
            "",
            f"## 三、全合鸣套装及其效果（共 {len(sonata_sets)} 套）",
            "",
            "| 套装名称 | 套装件数效果 |",
            "| :--- | :--- |",
        ]
    )
    for sname, pairs in sorted(sonata_sets.items()):
        eff = "；".join(f"**{k}件套**：{md_cell(d)}" for k, d in pairs) or "-"
        lines.append(f"| **{md_cell(sname)}** | {eff} |")

    lines.extend(
        [
            "",
            f"## 四、全声骸清单（共 {len(ecs)} 个）",
            "",
            "| ID | 声骸名称 | Cost（级别） | 元素 | 所属合鸣套装 | 声骸技能与冷却 |",
            "| :--- | :--- | :--- | :--- | :--- | :--- |",
        ]
    )
    for ec in ecs:
        eid = ec.get("MonsterId", "-")
        name = md_cell(ec.get("MonsterName") or "未知声骸")
        cost_num, intensity_fallback = RARITY_TO_COST.get(ec.get("Rarity", -1), (0, "未知"))
        intensity = (ec.get("Handbook") or {}).get("Intensity") or intensity_fallback
        cost_str = f"{cost_num}C（{intensity}）" if cost_num else intensity
        elem = md_cell((ec.get("Element") or {}).get("Name") or "-")
        fd = ec.get("FetterDetails") or {}
        sets_str = md_cell("、".join(fd.keys()) if isinstance(fd, dict) else "-")
        sk = ec.get("Skill") or {}
        sk_desc = md_cell(sk.get("DescriptionEx") or sk.get("SimplyDescription") or "-")
        if len(sk_desc) > 160:
            sk_desc = sk_desc[:160] + "..."
        lines.append(f"| `{eid}` | **{name}** | {cost_str} | {elem} | {sets_str} | {sk_desc} |")

    return "\n".join(lines) + "\n"


def build_plugin_json(
    characters: list[dict[str, Any]],
    weapons: list[dict[str, Any]],
    echoes: list[dict[str, Any]],
) -> dict[str, Any]:
    sonata_sets: dict[str, list[dict[str, Any]]] = {}
    echo_records = []
    for ec in echoes:
        cost_num, intensity_fallback = RARITY_TO_COST.get(ec.get("Rarity", -1), (0, "未知"))
        fd = ec.get("FetterDetails") or {}
        set_names = list(fd.keys()) if isinstance(fd, dict) else []
        if isinstance(fd, dict):
            for sname, sinfo in fd.items():
                if sname not in sonata_sets and isinstance(sinfo, dict):
                    keys = sinfo.get("EffectKeys") or []
                    descs = sinfo.get("EffectDescriptions") or []
                    sonata_sets[sname] = [
                        {"pieces": keys[i], "effect": clean_text(descs[i])}
                        for i in range(min(len(keys), len(descs)))
                    ]
        echo_records.append(
            {
                "id": ec.get("MonsterId"),
                "name": clean_text(ec.get("MonsterName")),
                "cost": cost_num,
                "intensity": (ec.get("Handbook") or {}).get("Intensity") or intensity_fallback,
                "element": (ec.get("Element") or {}).get("Name"),
                "sonata_sets": set_names,
            }
        )

    char_records = []
    for ch in characters:
        props_90 = {}
        for p in ch.get("Properties") or []:
            gv = p.get("GrowthValues") or []
            if gv:
                props_90[p.get("Name", "")] = gv[-1].get("value")
        damage_summary = []
        for sk in ch.get("Skills") or []:
            dmg_types = sorted(
                {
                    str(dm.get("Type"))
                    for dm in (sk.get("DamageList") or [])
                    if dm.get("Type")
                }
            )
            scaling_props = sorted(
                {
                    str(dm.get("PropertyName"))
                    for dm in (sk.get("DamageList") or [])
                    if dm.get("PropertyName")
                }
            )
            damage_summary.append(
                {
                    "skill_type": clean_text(sk.get("SkillType")),
                    "skill_name": clean_text(sk.get("SkillName")),
                    "damage_types": dmg_types,
                    "scaling_properties": scaling_props,
                }
            )
        char_records.append(
            {
                "id": ch.get("Id"),
                "name": clean_text(ch.get("Name")),
                "rarity": ch.get("QualityId"),
                "element": ch.get("ElementName"),
                "weapon_type": ch.get("WeaponTypeName"),
                "combat_styles": [
                    clean_text(t.get("TagName")) for t in (ch.get("Tags") or []) if isinstance(t, dict)
                ],
                "base_stats_lv90": props_90,
                "skill_damage_summary": damage_summary,
            }
        )

    weapon_records = []
    for wp in weapons:
        props_90 = {}
        for p in wp.get("Properties") or []:
            gv = p.get("GrowthValues") or []
            if gv:
                props_90[p.get("Name", "")] = gv[-1].get("Value")
        weapon_records.append(
            {
                "id": wp.get("ItemId"),
                "name": clean_text(wp.get("WeaponName")),
                "rarity": wp.get("QualityId"),
                "weapon_type": wp.get("WeaponTypeName"),
                "base_stats_lv90": props_90,
                "passive_name": clean_text(wp.get("ResonName")),
                "passive_desc": clean_text(wp.get("Desc")),
            }
        )

    return {
        "source": f"{BASE_URL}/zh-Hans",
        "counts": {
            "characters": len(char_records),
            "weapons": len(weapon_records),
            "echoes": len(echo_records),
            "sonata_sets": len(sonata_sets),
        },
        "echo_mainstats": ECHO_MAINSTAT_TABLE,
        "echo_substat_tiers": ECHO_SUBSTAT_TIERS,
        "sonata_sets": sonata_sets,
        "characters": char_records,
        "weapons": weapon_records,
        "echoes": echo_records,
    }


def main() -> None:
    parser = argparse.ArgumentParser(description="鸣潮全量数据抓取与 Markdown 文档生成工具")
    parser.add_argument("--lang", default="zh-Hans", help="目标语言代码（默认 zh-Hans）")
    parser.add_argument("--cache-dir", default="raw_data", help="原始 JSON 缓存目录")
    parser.add_argument("--out-dir", default="output", help="Markdown 与汇总 JSON 输出目录")
    parser.add_argument("--workers", type=int, default=12, help="并发请求线程数（默认 12）")
    parser.add_argument("--refresh", action="store_true", help="忽略本地缓存强制重新拉取")
    parser.add_argument("--offline", action="store_true", help="仅使用本地缓存重新渲染文档")
    args = parser.parse_args()

    raw_root = Path(args.cache_dir)
    out_root = Path(args.out_dir)
    out_root.mkdir(parents=True, exist_ok=True)

    characters = fetch_category(
        args.lang, "character", "roleList", raw_root / "characters", args.refresh, args.offline, args.workers
    )
    weapons = fetch_category(
        args.lang, "weapon", "weapons", raw_root / "weapons", args.refresh, args.offline, args.workers
    )
    echoes = fetch_category(
        args.lang, "echo", "Echo", raw_root / "echoes", args.refresh, args.offline, args.workers
    )

    (out_root / "wuwa_characters.md").write_text(render_characters_md(characters), encoding="utf-8")
    (out_root / "wuwa_weapons.md").write_text(render_weapons_md(weapons), encoding="utf-8")
    (out_root / "wuwa_echoes.md").write_text(render_echoes_md(echoes), encoding="utf-8")

    plugin_dataset = build_plugin_json(characters, weapons, echoes)
    (out_root / "wuwa_plugin_dataset.json").write_text(
        json.dumps(plugin_dataset, ensure_ascii=False, indent=2), encoding="utf-8"
    )

    print("\n=== 生成完成 ===", flush=True)
    print(json.dumps(plugin_dataset["counts"], ensure_ascii=False), flush=True)


if __name__ == "__main__":
    main()