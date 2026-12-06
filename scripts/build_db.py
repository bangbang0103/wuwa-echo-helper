#!/usr/bin/env python3
"""
从 data/raw/wuwa_plugin_dataset.json 和 docs/reference/wuwa_characters.md
构建仓库内可维护的结构化文件数据库：
  - data/substat_tiers.json
  - data/characters.json
  - data/weapons.json
  - data/echoes.json
  - data/sonata_sets.json

所有生成的 JSON 均支持人工直接编辑，或在 data/character_builds/<id>.json 中按角色单独覆写
命座词条权重与角色加成词条。
"""

import json
import re
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parent.parent
RAW_DATASET = ROOT / "data" / "raw" / "wuwa_plugin_dataset.json"
CHAR_MD = ROOT / "docs" / "reference" / "wuwa_characters.md"
DATA_DIR = ROOT / "data"

ELEMENT_MAINSTAT_KEY = {
    "冷凝": "glacio_dmg",
    "热熔": "fusion_dmg",
    "导电": "electro_dmg",
    "气动": "aero_dmg",
    "衍射": "spectro_dmg",
    "湮灭": "havoc_dmg",
}

STYLE_TO_DMG_KEY = {
    "普攻伤害": "basic_dmg",
    "重击伤害": "heavy_dmg",
    "共鸣技能伤害": "skill_dmg",
    "共鸣解放伤害": "liberation_dmg",
}

# 常用英文 slug 别名，方便 CLI 使用 --character feixue / jinhsi 等
KNOWN_SLUGS = {
    "绯雪": "feixue",
    "今汐": "jinhsi",
    "长离": "changli",
    "椿": "camellya",
    "珂莱塔": "carlotta",
    "忌炎": "jiyan",
    "相里要": "xiangliyao",
    "菲比": "phoebe",
    "赞妮": "zani",
    "卡提希娅": "cartethyia",
    "布兰特": "brant",
    "折枝": "zhezhi",
    "吟霖": "yinlin",
    "散华": "sanhua",
    "守岸人": "shorekeeper",
    "坎特蕾拉": "cantarella",
    "洛可可": "roccia",
    "夏空": "ciaccona",
    "露帕": "lupa",
    "维里奈": "verina",
    "莫特斐": "mortefi",
    "安可": "encore",
    "卡卡罗": "calcharo",
    "鉴心": "jianxin",
    "凌阳": "lingyang",
    "丹瑾": "danjin",
    "炽霞": "chixia",
    "秧秧": "yangyang",
    "白芷": "baizhi",
    "桃祈": "taoqi",
    "渊武": "yuanwu",
    "秋水": "aalto",
    "釉瑚": "youhu",
    "灯灯": "lumi",
    "弗洛洛": "phrolova",
    "奥古斯塔": "augusta",
    "尤诺": "iuno",
    "仇远": "qiuyuan",
    "千咲": "chisa",
    "嘉贝莉娜": "galbrena",
    "琳奈": "lynae",
    "莫宁": "mornye",
}


def build_substat_tiers() -> dict[str, Any]:
    return {
        "version": "1.0",
        "substats": [
            {
                "key": "crit_rate",
                "label": "暴击率",
                "is_percent": True,
                "tiers": [6.3, 6.9, 7.5, 8.1, 8.7, 9.3, 9.9, 10.5],
                "tier_probs": [0.2333, 0.2333, 0.2334, 0.08, 0.08, 0.08, 0.03, 0.03],
            },
            {
                "key": "crit_dmg",
                "label": "暴击伤害",
                "is_percent": True,
                "tiers": [12.6, 13.8, 15.0, 16.2, 17.4, 18.6, 19.8, 21.0],
                "tier_probs": [0.2333, 0.2333, 0.2334, 0.08, 0.08, 0.08, 0.03, 0.03],
            },
            {
                "key": "atk_pct",
                "label": "攻击%",
                "is_percent": True,
                "tiers": [6.4, 7.1, 7.9, 8.6, 9.4, 10.1, 10.9, 11.6],
                "tier_probs": [0.0680, 0.0777, 0.2039, 0.2427, 0.1748, 0.1456, 0.0583, 0.0291],
            },
            {
                "key": "hp_pct",
                "label": "生命%",
                "is_percent": True,
                "tiers": [6.4, 7.1, 7.9, 8.6, 9.4, 10.1, 10.9, 11.6],
                "tier_probs": [0.0680, 0.0777, 0.2039, 0.2427, 0.1748, 0.1456, 0.0583, 0.0291],
            },
            {
                "key": "basic_dmg",
                "label": "普攻伤害加成",
                "is_percent": True,
                "tiers": [6.4, 7.1, 7.9, 8.6, 9.4, 10.1, 10.9, 11.6],
                "tier_probs": [0.0680, 0.0777, 0.2039, 0.2427, 0.1748, 0.1456, 0.0583, 0.0291],
            },
            {
                "key": "heavy_dmg",
                "label": "重击伤害加成",
                "is_percent": True,
                "tiers": [6.4, 7.1, 7.9, 8.6, 9.4, 10.1, 10.9, 11.6],
                "tier_probs": [0.0680, 0.0777, 0.2039, 0.2427, 0.1748, 0.1456, 0.0583, 0.0291],
            },
            {
                "key": "skill_dmg",
                "label": "共鸣技能伤害加成",
                "is_percent": True,
                "tiers": [6.4, 7.1, 7.9, 8.6, 9.4, 10.1, 10.9, 11.6],
                "tier_probs": [0.0680, 0.0777, 0.2039, 0.2427, 0.1748, 0.1456, 0.0583, 0.0291],
            },
            {
                "key": "liberation_dmg",
                "label": "共鸣解放伤害加成",
                "is_percent": True,
                "tiers": [6.4, 7.1, 7.9, 8.6, 9.4, 10.1, 10.9, 11.6],
                "tier_probs": [0.0680, 0.0777, 0.2039, 0.2427, 0.1748, 0.1456, 0.0583, 0.0291],
            },
            {
                "key": "def_pct",
                "label": "防御%",
                "is_percent": True,
                "tiers": [8.1, 9.0, 10.0, 10.9, 11.8, 12.8, 13.8, 14.7],
                "tier_probs": [0.0680, 0.0777, 0.2039, 0.2427, 0.1748, 0.1456, 0.0583, 0.0291],
            },
            {
                "key": "energy_regen",
                "label": "共鸣效率",
                "is_percent": True,
                "tiers": [6.8, 7.6, 8.4, 9.2, 10.0, 10.8, 11.6, 12.4],
                "tier_probs": [0.0680, 0.0777, 0.2039, 0.2427, 0.1748, 0.1456, 0.0583, 0.0291],
            },
            {
                "key": "hp_flat",
                "label": "生命（小生命）",
                "is_percent": False,
                "tiers": [320.0, 360.0, 390.0, 430.0, 470.0, 510.0, 540.0, 580.0],
                "tier_probs": [0.0680, 0.0777, 0.2039, 0.2427, 0.1748, 0.1456, 0.0583, 0.0291],
            },
            {
                "key": "atk_flat",
                "label": "攻击（小攻击）",
                "is_percent": False,
                "tiers": [30.0, 40.0, 50.0, 60.0],
                "tier_probs": [0.0680, 0.5243, 0.3786, 0.0291],
            },
            {
                "key": "def_flat",
                "label": "防御（小防御）",
                "is_percent": False,
                "tiers": [40.0, 50.0, 60.0, 70.0],
                "tier_probs": [0.1456, 0.4466, 0.3204, 0.0874],
            },
        ],
        "main_stats_lv25": {
            "1": {
                "fixed_secondary": {"key": "hp_flat", "label": "生命", "value": 2280.0},
                "primary_options": [
                    {"key": "hp_pct", "label": "生命%", "value": 22.8},
                    {"key": "atk_pct", "label": "攻击%", "value": 18.0},
                    {"key": "def_pct", "label": "防御%", "value": 18.0},
                ],
            },
            "3": {
                "fixed_secondary": {"key": "atk_flat", "label": "攻击", "value": 100.0},
                "primary_options": [
                    {"key": "glacio_dmg", "label": "冷凝伤害加成", "value": 30.0},
                    {"key": "fusion_dmg", "label": "热熔伤害加成", "value": 30.0},
                    {"key": "electro_dmg", "label": "导电伤害加成", "value": 30.0},
                    {"key": "aero_dmg", "label": "气动伤害加成", "value": 30.0},
                    {"key": "spectro_dmg", "label": "衍射伤害加成", "value": 30.0},
                    {"key": "havoc_dmg", "label": "湮灭伤害加成", "value": 30.0},
                    {"key": "energy_regen", "label": "共鸣效率", "value": 32.0},
                    {"key": "hp_pct", "label": "生命%", "value": 30.0},
                    {"key": "atk_pct", "label": "攻击%", "value": 30.0},
                    {"key": "def_pct", "label": "防御%", "value": 38.0},
                ],
            },
            "4": {
                "fixed_secondary": {"key": "atk_flat", "label": "攻击", "value": 150.0},
                "primary_options": [
                    {"key": "crit_rate", "label": "暴击率", "value": 22.0},
                    {"key": "crit_dmg", "label": "暴击伤害", "value": 44.0},
                    {"key": "healing_bonus", "label": "治疗效果加成", "value": 26.0},
                    {"key": "hp_pct", "label": "生命%", "value": 33.0},
                    {"key": "atk_pct", "label": "攻击%", "value": 33.0},
                    {"key": "def_pct", "label": "防御%", "value": 41.5},
                ],
            },
        },
    }


def extract_buffs_from_text(text: str, source: str, default_target: str = "self") -> list[dict[str, Any]]:
    """从技能/延奏/共鸣链/武器被动中文描述中抽取结构化加成词条。"""
    if not text:
        return []
    buffs: list[dict[str, Any]] = []
    target = default_target
    if any(k in text for k in ["下一位登场角色", "下一个登场角色", "下一位切入"]):
        target = "next_character"
    elif any(k in text for k in ["附近队伍中所有角色", "队伍中所有角色", "附近队伍中", "全队"]):
        target = "team"

    patterns = [
        (r"(冷凝|热熔|导电|气动|衍射|湮灭)伤害加深(\d+(?:\.\d+)?)%", "element_deepen"),
        (r"(普攻|重击|共鸣技能|共鸣解放|声骸技能|协同攻击)伤害加深(\d+(?:\.\d+)?)%", "dmg_type_deepen"),
        (r"全伤害加深(\d+(?:\.\d+)?)%|伤害加深(\d+(?:\.\d+)?)%", "all_dmg_deepen"),
        (r"暴击伤害提升(\d+(?:\.\d+)?)%|暴击伤害增加(\d+(?:\.\d+)?)%", "crit_dmg"),
        (r"暴击率?提升(\d+(?:\.\d+)?)%|暴击率?增加(\d+(?:\.\d+)?)%", "crit_rate"),
        (r"攻击(?:力)?提升(\d+(?:\.\d+)?)%", "atk_pct"),
        (r"生命(?:上限)?提升(\d+(?:\.\d+)?)%", "hp_pct"),
        (r"防御(?:力)?提升(\d+(?:\.\d+)?)%", "def_pct"),
        (r"共鸣效率提升(\d+(?:\.\d+)?)%", "energy_regen"),
        (r"全属性伤害加成提升(\d+(?:\.\d+)?)%|造成的伤害提升(\d+(?:\.\d+)?)%|伤害提升(\d+(?:\.\d+)?)%", "all_dmg_bonus"),
    ]

    seen: set[tuple[str, float, str]] = set()
    for pat, kind in patterns:
        for m in re.finditer(pat, text):
            groups = [g for g in m.groups() if g is not None]
            if kind in ("element_deepen", "dmg_type_deepen") and len(groups) >= 2:
                stat_label = f"{groups[0]}伤害加深"
                val = float(groups[1])
            elif groups:
                stat_label = kind
                val = float(groups[-1])
            else:
                continue
            key = (stat_label, val, target)
            if key in seen:
                continue
            seen.add(key)
            buffs.append(
                {
                    "source": source,
                    "target": target,
                    "stat": stat_label,
                    "value_pct": val,
                    "description": m.group(0),
                }
            )
    return buffs


def parse_character_md_details() -> dict[int, dict[str, Any]]:
    """解析 docs/reference/wuwa_characters.md 中的延奏技能与 1-6 阶共鸣链。"""
    if not CHAR_MD.exists():
        return {}
    content = CHAR_MD.read_text(encoding="utf-8")
    sections = re.split(r"\n(?=### )", content)
    details: dict[int, dict[str, Any]] = {}

    for sec in sections:
        header = re.match(r"### ([^\n]+?)\（[^）]*ID `(\d+)`\）", sec)
        if not header:
            continue
        cid = int(header.group(2))

        # 延奏技能
        outro_text = ""
        outro_m = re.search(
            r"##### 延奏技能[^\n]*\n+\*\*技能描述原文\*\*：\n+(.*?)(?=\n##### |\n#### |\Z)",
            sec,
            re.S,
        )
        if outro_m:
            outro_text = re.sub(r"\s+", " ", outro_m.group(1)).strip()

        # 共鸣链 1..6
        sequences: list[dict[str, Any]] = []
        chain_m = re.search(r"#### 共鸣链（命座）效果\n+(.*?)(?=\n### |\Z)", sec, re.S)
        if chain_m:
            chain_body = chain_m.group(1)
            for line in chain_body.splitlines():
                sm = re.match(r"^(\d+)\.\s+\*\*(.+?)\*\*：(.*)$", line.strip())
                if sm:
                    lvl = int(sm.group(1))
                    sname = sm.group(2).strip()
                    sdesc = sm.group(3).strip()
                    seq_buffs = extract_buffs_from_text(sdesc, f"sequence_{lvl}", default_target="self")
                    sequences.append(
                        {
                            "level": lvl,
                            "name": sname,
                            "description": sdesc,
                            "weight_overrides": {},
                            "provided_buffs": seq_buffs,
                        }
                    )

        # 逐段技能伤害倍率汇总（按 (damage_type, scaling_stat) 聚合 Lv.10 总倍率）
        seg_agg: dict[tuple[str, str], list[float]] = {}
        for line in sec.splitlines():
            if not line.startswith("|"):
                continue
            cols = [c.strip() for c in line.strip("|").split("|")]
            if len(cols) >= 7 and cols[0].isdigit() and cols[6].endswith("%"):
                dmg_type = cols[2]
                sub_kind = cols[3]
                if "Heal" in sub_kind or "Shield" in sub_kind or "治疗" in dmg_type or "护盾" in dmg_type:
                    continue
                scale_raw = cols[4]
                scale_key = "hp" if "生命" in scale_raw else ("def" if "防御" in scale_raw else "atk")
                try:
                    lv10 = float(cols[6].rstrip("%"))
                except ValueError:
                    continue
                if lv10 <= 0:
                    continue
                dtype_key = "other"
                if "普攻" in dmg_type:
                    dtype_key = "basic_dmg"
                elif "重击" in dmg_type:
                    dtype_key = "heavy_dmg"
                elif "共鸣技能" in dmg_type:
                    dtype_key = "skill_dmg"
                elif "共鸣解放" in dmg_type:
                    dtype_key = "liberation_dmg"
                seg_agg.setdefault((dtype_key, scale_key), []).append(lv10)

        skill_segments = [
            {
                "damage_type": dt,
                "scaling_stat": sc,
                "hit_count": len(vals),
                "total_lv10_pct": round(sum(vals), 2),
            }
            for (dt, sc), vals in sorted(seg_agg.items())
        ]

        details[cid] = {
            "outro_desc": outro_text,
            "sequences": sequences,
            "skill_segments": skill_segments,
        }
    return details


def infer_scaling_stat(char: dict[str, Any]) -> str:
    counts = {"攻击": 0, "生命": 0, "防御": 0}
    for sk in char.get("skill_damage_summary", []):
        for prop in sk.get("scaling_properties", []):
            if "生命" in prop:
                counts["生命"] += 1
            elif "防御" in prop:
                counts["防御"] += 1
            elif "攻击" in prop:
                counts["攻击"] += 1
    if counts["生命"] > counts["攻击"] and counts["生命"] >= counts["防御"]:
        return "hp"
    if counts["防御"] > counts["攻击"] and counts["防御"] > counts["生命"]:
        return "def"
    # 特殊角色按满级基础属性与定位兜底（如守岸人/白芷/维里奈等治疗或生命倍率）
    name = char.get("name", "")
    if name in {"守岸人", "白芷", "卡提希娅", "穗穗", "莉莉"}:
        return "hp"
    if name in {"渊武", "桃祈"}:
        return "def"
    return "atk"


def infer_default_weights(
    scaling_stat: str,
    combat_styles: list[str],
    primary_dmg_types: list[str],
) -> dict[str, float]:
    is_healer = "生存治疗" in combat_styles and "主力输出" not in combat_styles
    is_subdps = "快速协奏" in combat_styles and "主力输出" not in combat_styles

    weights = {
        "crit_rate": 1.0,
        "crit_dmg": 1.0,
        "atk_pct": 0.0,
        "hp_pct": 0.0,
        "def_pct": 0.0,
        "energy_regen": 0.35,
        "basic_dmg": 0.0,
        "heavy_dmg": 0.0,
        "skill_dmg": 0.0,
        "liberation_dmg": 0.0,
        "atk_flat": 0.0,
        "hp_flat": 0.0,
        "def_flat": 0.0,
    }

    if is_healer:
        weights["energy_regen"] = 1.0
        weights["crit_rate"] = 0.2
        weights["crit_dmg"] = 0.2
        if scaling_stat == "hp":
            weights["hp_pct"] = 0.9
            weights["hp_flat"] = 0.3
        elif scaling_stat == "def":
            weights["def_pct"] = 0.9
            weights["def_flat"] = 0.3
        else:
            weights["atk_pct"] = 0.9
            weights["atk_flat"] = 0.3
        return weights

    if scaling_stat == "hp":
        weights["hp_pct"] = 0.70
        weights["hp_flat"] = 0.25
    elif scaling_stat == "def":
        weights["def_pct"] = 0.70
        weights["def_flat"] = 0.25
    else:
        weights["atk_pct"] = 0.70
        weights["atk_flat"] = 0.25

    if is_subdps:
        weights["energy_regen"] = 0.55

    for dmg_key in primary_dmg_types:
        weights[dmg_key] = 0.50

    return weights


def infer_damage_type_ratio(
    primary_dmg_types: list[str], combat_styles: list[str]
) -> dict[str, float]:
    """根据战斗风格与核心伤害类型推算四维伤害占比向量（总和 = 1.0）。"""
    base = {
        "basic_dmg": 0.15,
        "heavy_dmg": 0.15,
        "skill_dmg": 0.35,
        "liberation_dmg": 0.35,
    }
    if primary_dmg_types:
        # 将 0.65 权重分配给核心伤害类型，0.35 均分给其余类型
        others = [k for k in base if k not in primary_dmg_types]
        p_share = round(0.65 / len(primary_dmg_types), 4)
        o_share = round(0.35 / len(others), 4) if others else 0.0
        for k in base:
            base[k] = p_share if k in primary_dmg_types else o_share
    elif "生存治疗" in combat_styles and "主力输出" not in combat_styles:
        base = {
            "basic_dmg": 0.25,
            "heavy_dmg": 0.15,
            "skill_dmg": 0.30,
            "liberation_dmg": 0.30,
        }
    total = sum(base.values())
    return {k: round(v / total, 3) for k, v in base.items()}


def infer_target_er(name: str, combat_styles: list[str]) -> float:
    """推算角色循环达标共鸣效率目标（%）。"""
    if name == "守岸人":
        return 250.0
    if name == "布兰特":
        return 260.0
    if "生存治疗" in combat_styles and "主力输出" not in combat_styles:
        return 200.0
    if "快速协奏" in combat_styles and "主力输出" not in combat_styles:
        return 135.0
    if "共鸣解放伤害" in combat_styles:
        return 125.0
    return 120.0


def infer_conversion_rules(name: str) -> list[dict[str, Any]]:
    """已知具备特殊属性转模机制的角色规则。"""
    if name == "布兰特":
        return [
            {
                "from_stat": "energy_regen",
                "to_stat": "atk_flat",
                "threshold": 150.0,
                "cap": 280.0,
                "ratio_per_pct": 12.0,
                "note": "共鸣效率超过 150% 后每 1% 转化为固定攻击（最高计至 280%）",
            }
        ]
    if name == "守岸人":
        return [
            {
                "from_stat": "energy_regen",
                "to_stat": "crit_rate",
                "threshold": 100.0,
                "cap": 250.0,
                "ratio_per_pct": 0.0833,
                "note": "共鸣效率最高至 250% 时为全队提供最高 12.5% 暴击率与 25% 暴击伤害",
            }
        ]
    return []


def infer_recommended_main_stats(
    element: str, scaling_stat: str, combat_styles: list[str]
) -> dict[str, list[str]]:
    is_healer = "生存治疗" in combat_styles and "主力输出" not in combat_styles
    elem_key = ELEMENT_MAINSTAT_KEY.get(element, "atk_pct")
    scale_pct = {"atk": "atk_pct", "hp": "hp_pct", "def": "def_pct"}[scaling_stat]

    if is_healer:
        return {
            "4": ["healing_bonus", scale_pct, "crit_dmg"],
            "3": ["energy_regen", scale_pct],
            "1": [scale_pct],
        }
    return {
        "4": ["crit_rate", "crit_dmg"],
        "3": [elem_key, scale_pct],
        "1": [scale_pct],
    }


def main() -> None:
    raw = json.loads(RAW_DATASET.read_text(encoding="utf-8"))
    md_details = parse_character_md_details()

    # 1. substat_tiers.json
    substat_tiers = build_substat_tiers()
    (DATA_DIR / "substat_tiers.json").write_text(
        json.dumps(substat_tiers, ensure_ascii=False, indent=2) + "\n",
        encoding="utf-8",
    )

    # 2. characters.json
    characters_out: list[dict[str, Any]] = []
    for ch in raw.get("characters", []):
        cid = int(ch["id"])
        name = ch["name"]
        element = ch.get("element", "")
        styles = ch.get("combat_styles", [])
        scaling_stat = infer_scaling_stat(ch)

        primary_dmg_types: list[str] = []
        for st in styles:
            if st in STYLE_TO_DMG_KEY and STYLE_TO_DMG_KEY[st] not in primary_dmg_types:
                primary_dmg_types.append(STYLE_TO_DMG_KEY[st])

        weights = infer_default_weights(scaling_stat, styles, primary_dmg_types)
        rec_main = infer_recommended_main_stats(element, scaling_stat, styles)
        dmg_ratio = infer_damage_type_ratio(primary_dmg_types, styles)
        target_er = infer_target_er(name, styles)
        conv_rules = infer_conversion_rules(name)

        md = md_details.get(cid, {})
        outro_desc = md.get("outro_desc", "")
        sequences = md.get("sequences", [])

        provided_buffs: list[dict[str, Any]] = []
        provided_buffs.extend(
            extract_buffs_from_text(outro_desc, "outro", default_target="next_character")
        )
        for st in styles:
            if "加深" in st or "充能" in st:
                provided_buffs.append(
                    {
                        "source": "combat_style",
                        "target": "team",
                        "stat": st,
                        "value_pct": None,
                        "description": st,
                    }
                )
        for seq in sequences:
            provided_buffs.extend(seq.get("provided_buffs", []))

        slug = KNOWN_SLUGS.get(name, str(cid))
        characters_out.append(
            {
                "id": slug,
                "game_id": cid,
                "name": name,
                "rarity": ch.get("rarity", 5),
                "element": element,
                "weapon_type": ch.get("weapon_type", ""),
                "combat_styles": styles,
                "scaling_stat": scaling_stat,
                "primary_damage_types": primary_dmg_types,
                "damage_type_ratio": dmg_ratio,
                "skill_segments": md.get("skill_segments", []),
                "target_er": target_er,
                "conversion_rules": conv_rules,
                "base_stats_lv90": ch.get("base_stats_lv90", {}),
                "recommended_main_stats": rec_main,
                "default_weights": weights,
                "outro_desc": outro_desc,
                "provided_buffs": provided_buffs,
                "sequences": sequences,
            }
        )

    (DATA_DIR / "characters.json").write_text(
        json.dumps(
            {"version": "1.0", "count": len(characters_out), "characters": characters_out},
            ensure_ascii=False,
            indent=2,
        )
        + "\n",
        encoding="utf-8",
    )

    # 3. weapons.json
    weapons_out: list[dict[str, Any]] = []
    for w in raw.get("weapons", []):
        stats = w.get("base_stats_lv90", {})
        base_atk = None
        sub_stat_label = None
        sub_stat_val = None
        for k, v in stats.items():
            if k == "攻击":
                try:
                    base_atk = float(str(v).replace("%", ""))
                except ValueError:
                    pass
            else:
                sub_stat_label = k
                sub_stat_val = str(v)

        passive_desc = w.get("passive_desc", "")
        weapons_out.append(
            {
                "id": str(w["id"]),
                "name": w["name"],
                "rarity": w.get("rarity", 4),
                "weapon_type": w.get("weapon_type", ""),
                "base_atk_lv90": base_atk,
                "sub_stat_label": sub_stat_label,
                "sub_stat_value": sub_stat_val,
                "passive_name": w.get("passive_name", ""),
                "passive_desc": passive_desc,
                "provided_buffs": extract_buffs_from_text(passive_desc, "weapon_passive", default_target="self"),
            }
        )

    (DATA_DIR / "weapons.json").write_text(
        json.dumps(
            {"version": "1.0", "count": len(weapons_out), "weapons": weapons_out},
            ensure_ascii=False,
            indent=2,
        )
        + "\n",
        encoding="utf-8",
    )

    # 4. echoes.json
    echoes_out = raw.get("echoes", [])
    (DATA_DIR / "echoes.json").write_text(
        json.dumps(
            {"version": "1.0", "count": len(echoes_out), "echoes": echoes_out},
            ensure_ascii=False,
            indent=2,
        )
        + "\n",
        encoding="utf-8",
    )

    # 5. sonata_sets.json
    sonata_raw = raw.get("sonata_sets", {})
    sonata_out = [{"name": k, "effects": v} for k, v in sonata_raw.items()]
    (DATA_DIR / "sonata_sets.json").write_text(
        json.dumps(
            {"version": "1.0", "count": len(sonata_out), "sonata_sets": sonata_out},
            ensure_ascii=False,
            indent=2,
        )
        + "\n",
        encoding="utf-8",
    )

    print(
        f"Generated DB in {DATA_DIR}: "
        f"{len(characters_out)} characters, {len(weapons_out)} weapons, "
        f"{len(echoes_out)} echoes, {len(sonata_out)} sonata sets."
    )


if __name__ == "__main__":
    main()
