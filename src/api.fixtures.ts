/**
 * 开发预览固定数据。
 *
 * 只在 window.__TAURI_INTERNALS__ 不存在时被 api.ts 读取；真实 Tauri 环境
 * 永远走 invoke。预览数据仅用于核对版式、层级与四态，不代表玩家的真实档案。
 * 资源路径使用仓库内 assets，Vite 预览可直接读取。
 */
import type {
  BackpackEcho,
  CharacterCombatPanel,
  EchoSlotItem,
  HudState,
  OrbState,
  RosterCharacter,
  ShellSnapshot,
  SyncLogItem,
  SyncLogsData,
  TeamMember,
  TeamPreset,
} from "./types";
import { gradeForAverageScore } from "./types";

type FixtureSubstat = EchoSlotItem["substats"][number];

export type PreviewScenario =
  | "ready"
  | "loading"
  | "empty"
  | "sync-failure"
  | "fetch-failure"
  | "teams-empty"
  | "backpack-empty"
  | "onboarding-unauthorized"
  | "onboarding-progress"
  | "onboarding-failure"
  | "onboarding-complete"
  | "hud-detected"
  | "hud-empty"
  | "hud-unlocked"
  | "hud-other"
  | "orb-default"
  | "orb-burst"
  | "orb-pop";

/** ?preview=loading|empty|sync-failure|fetch-failure|onboarding-*|hud-*|orb-*；默认 ready。 */
export function previewScenario(): PreviewScenario {
  if (typeof window === "undefined") return "ready";
  const value = new URLSearchParams(window.location.search).get("preview");
  switch (value) {
    case "loading":
    case "empty":
    case "sync-failure":
    case "fetch-failure":
    case "teams-empty":
    case "backpack-empty":
    case "onboarding-unauthorized":
    case "onboarding-progress":
    case "onboarding-failure":
    case "onboarding-complete":
    case "hud-detected":
    case "hud-empty":
    case "hud-unlocked":
    case "hud-other":
    case "orb-default":
    case "orb-burst":
    case "orb-pop":
      return value;
    default:
      return "ready";
  }
}

const characterPortrait = (id: string) => `assets/characters/portrait/${id}.webp`;
const characterAvatar = (id: string) => `assets/characters/avatar_circle/${id}.webp`;
const echoIcon = (id: string) => `assets/echoes/icon/${id}.webp`;
const elementIcon = (element: string) => `assets/elements/${element}.webp`;

const minutesAgo = (minutes: number) =>
  new Date(Date.now() - minutes * 60_000).toISOString();

interface CharacterSeed {
  characterId: string;
  name: string;
  element: string;
  sequence: number;
  weaponName: string;
  weaponRank: number;
  totalScore: number;
  avgGrade: string;
  effectiveRolls: number;
  critRatePct: number;
  critDmgPct: number;
  erPct: number;
  targetErPct: number;
  combatPower: number;
  hp: number;
  atk: number;
  def: number;
}

const CHARACTER_SEEDS: CharacterSeed[] = [
  {
    characterId: "1304",
    name: "今汐",
    element: "衍射",
    sequence: 2,
    weaponName: "诸方玄枢",
    weaponRank: 1,
    totalScore: 88.4,
    avgGrade: "S+",
    effectiveRolls: 21,
    critRatePct: 71.2,
    critDmgPct: 268,
    erPct: 132,
    targetErPct: 125,
    combatPower: 18420,
    hp: 14360,
    atk: 1988,
    def: 682,
  },
  {
    characterId: "1107",
    name: "珂莱塔",
    element: "冷凝",
    sequence: 0,
    weaponName: "死与舞",
    weaponRank: 1,
    totalScore: 86.1,
    avgGrade: "S+",
    effectiveRolls: 19,
    critRatePct: 68.4,
    critDmgPct: 254,
    erPct: 118,
    targetErPct: 130,
    combatPower: 17960,
    hp: 13820,
    atk: 2106,
    def: 604,
  },
  {
    characterId: "1603",
    name: "椿",
    element: "湮灭",
    sequence: 6,
    weaponName: "裁春",
    weaponRank: 1,
    totalScore: 84.7,
    avgGrade: "S",
    effectiveRolls: 18,
    critRatePct: 74.1,
    critDmgPct: 236,
    erPct: 121,
    targetErPct: 120,
    combatPower: 17410,
    hp: 15120,
    atk: 2214,
    def: 718,
  },
  {
    characterId: "1409",
    name: "卡提希娅",
    element: "气动",
    sequence: 1,
    weaponName: "焰光裁定",
    weaponRank: 1,
    totalScore: 82.9,
    avgGrade: "S",
    effectiveRolls: 17,
    critRatePct: 65.2,
    critDmgPct: 241,
    erPct: 116,
    targetErPct: 125,
    combatPower: 16880,
    hp: 12940,
    atk: 2042,
    def: 590,
  },
  {
    characterId: "1205",
    name: "长离",
    element: "热熔",
    sequence: 0,
    weaponName: "赫奕流明",
    weaponRank: 1,
    totalScore: 80.3,
    avgGrade: "A",
    effectiveRolls: 15,
    critRatePct: 62.8,
    critDmgPct: 228,
    erPct: 128,
    targetErPct: 120,
    combatPower: 16040,
    hp: 12480,
    atk: 1976,
    def: 566,
  },
  {
    characterId: "1505",
    name: "守岸人",
    element: "衍射",
    sequence: 0,
    weaponName: "星序协响",
    weaponRank: 1,
    totalScore: 78.6,
    avgGrade: "A",
    effectiveRolls: 14,
    critRatePct: 54.9,
    critDmgPct: 218,
    erPct: 142,
    targetErPct: 150,
    combatPower: 15520,
    hp: 16240,
    atk: 1486,
    def: 812,
  },
  {
    characterId: "1404",
    name: "忌炎",
    element: "气动",
    sequence: 2,
    weaponName: "苍鳞千嶂",
    weaponRank: 1,
    totalScore: 76.2,
    avgGrade: "A",
    effectiveRolls: 13,
    critRatePct: 60.1,
    critDmgPct: 210,
    erPct: 122,
    targetErPct: 120,
    combatPower: 15180,
    hp: 13180,
    atk: 1932,
    def: 642,
  },
  {
    characterId: "1501",
    name: "漂泊者·衍射",
    element: "衍射",
    sequence: 4,
    weaponName: "千古洑流",
    weaponRank: 1,
    totalScore: 74.8,
    avgGrade: "A",
    effectiveRolls: 12,
    critRatePct: 58.6,
    critDmgPct: 204,
    erPct: 126,
    targetErPct: 120,
    combatPower: 14890,
    hp: 12760,
    atk: 1884,
    def: 608,
  },
];

const ECHO_SEEDS: Array<{
  echoId: string;
  echoName: string;
  cost: number;
  sonataSet: string;
  mainStatText: string;
  score: number;
  grade: string;
  level: number;
  equippedBy: string | null;
  equippedName: string | null;
  favorite?: boolean;
  cacheState?: "cached" | "expired";
}> = [
  {
    echoId: "6000042",
    echoName: "无冠者",
    cost: 4,
    sonataSet: "轻云出月",
    mainStatText: "暴击伤害 44.0%",
    score: 92.1,
    grade: "ACE",
    level: 25,
    equippedBy: "1304",
    equippedName: "今汐",
  },
  {
    echoId: "6000043",
    echoName: "飞廉之猩",
    cost: 4,
    sonataSet: "凝夜白霜",
    mainStatText: "暴击率 22.0%",
    score: 89.6,
    grade: "S+",
    level: 25,
    equippedBy: "1107",
    equippedName: "珂莱塔",
  },
  {
    echoId: "6000044",
    echoName: "辉萤军势",
    cost: 3,
    sonataSet: "轻云出月",
    mainStatText: "衍射伤害加成 30.0%",
    score: 87.2,
    grade: "S+",
    level: 25,
    equippedBy: "1304",
    equippedName: "今汐",
  },
  {
    echoId: "6000052",
    echoName: "无常凶鹭",
    cost: 1,
    sonataSet: "隐世回光",
    mainStatText: "攻击 18.0%",
    score: 85,
    grade: "S",
    level: 25,
    equippedBy: "1304",
    equippedName: "今汐",
  },
  {
    echoId: "6000053",
    echoName: "无妄者",
    cost: 4,
    sonataSet: "沉日劫明",
    mainStatText: "暴击伤害 41.0%",
    score: 83.4,
    grade: "S",
    level: 25,
    equippedBy: "1603",
    equippedName: "椿",
  },
  {
    echoId: "6000039",
    echoName: "朔雷之鳞",
    cost: 3,
    sonataSet: "彻空冥雷",
    mainStatText: "导电伤害加成 30.0%",
    score: 81.7,
    grade: "S",
    level: 25,
    equippedBy: "1505",
    equippedName: "守岸人",
  },
  {
    echoId: "6000045",
    echoName: "哀声鸷",
    cost: 3,
    sonataSet: "啸谷长风",
    mainStatText: "气动伤害加成 30.0%",
    score: 80.2,
    grade: "A",
    level: 25,
    equippedBy: "1409",
    equippedName: "卡提希娅",
  },
  {
    echoId: "390080007",
    echoName: "燎照之骑",
    cost: 4,
    sonataSet: "熔山裂谷",
    mainStatText: "暴击率 22.0%",
    score: 78.9,
    grade: "A",
    level: 25,
    equippedBy: "1205",
    equippedName: "长离",
  },
  {
    echoId: "6000048",
    echoName: "聚械机偶",
    cost: 3,
    sonataSet: "轻云出月",
    mainStatText: "攻击 18.0%",
    score: 79.5,
    grade: "A",
    level: 25,
    equippedBy: "1304",
    equippedName: "今汐",
  },
  {
    echoId: "6000051",
    echoName: "叮咚咚",
    cost: 1,
    sonataSet: "隐世回光",
    mainStatText: "攻击 18.0%",
    score: 81.3,
    grade: "A",
    level: 25,
    equippedBy: "1304",
    equippedName: "今汐",
  },
  {
    echoId: "6000047",
    echoName: "啾啾河豚",
    cost: 1,
    sonataSet: "隐世回光",
    mainStatText: "生命 18.0%",
    score: 76.4,
    grade: "A",
    level: 25,
    equippedBy: "1304",
    equippedName: "今汐",
  },
  {
    echoId: "390080005",
    echoName: "鸣钟之龟",
    cost: 1,
    sonataSet: "隐世回光",
    mainStatText: "生命 18.0%",
    score: 71.3,
    grade: "A",
    level: 20,
    equippedBy: null,
    equippedName: null,
  },
  {
    echoId: "390080003",
    echoName: "云闪之鳞",
    cost: 3,
    sonataSet: "彻空冥雷",
    mainStatText: "攻击 18.0%",
    score: 62.4,
    grade: "B",
    level: 15,
    equippedBy: null,
    equippedName: null,
  },
  {
    echoId: "6020014",
    echoName: "无妄者",
    cost: 4,
    sonataSet: "沉日劫明",
    mainStatText: "防御 18.0%",
    score: 58.9,
    grade: "B",
    level: 0,
    equippedBy: null,
    equippedName: null,
  },
];

const EXTRA_UNEQUIPPED: typeof ECHO_SEEDS = [
  { echoId: "6000038", echoName: "幼猿", cost: 1, sonataSet: "隐世回光", mainStatText: "攻击 18.0%", score: 62.0, grade: "B", level: 12, equippedBy: null, equippedName: null, favorite: true, cacheState: "cached" },
  { echoId: "6000040", echoName: "戏猿", cost: 3, sonataSet: "啸谷长风", mainStatText: "气动伤害加成 30.0%", score: 74.5, grade: "A", level: 20, equippedBy: null, equippedName: null },
  { echoId: "6000041", echoName: "晶螯蝎", cost: 3, sonataSet: "凝夜白霜", mainStatText: "冷凝伤害加成 30.0%", score: 77.8, grade: "A", level: 22, equippedBy: null, equippedName: null, cacheState: "expired" },
  { echoId: "6000046", echoName: "车刃镰", cost: 1, sonataSet: "轻云出月", mainStatText: "攻击 18.0%", score: 68.9, grade: "S", level: 18, equippedBy: null, equippedName: null },
  { echoId: "6000049", echoName: "巡哨机傀", cost: 1, sonataSet: "浮星祛暗", mainStatText: "攻击 18.0%", score: 66.2, grade: "A", level: 10, equippedBy: null, equippedName: null, favorite: true },
  { echoId: "6000050", echoName: "通行灯偶", cost: 1, sonataSet: "隐世回光", mainStatText: "生命 18.0%", score: 59.4, grade: "B", level: 0, equippedBy: null, equippedName: null, cacheState: "expired" },
  { echoId: "6000054", echoName: "融火虫", cost: 1, sonataSet: "熔山裂谷", mainStatText: "热熔伤害加成 30.0%", score: 70.1, grade: "A", level: 15, equippedBy: null, equippedName: null },
  { echoId: "6000055", echoName: "侏侏鸵", cost: 1, sonataSet: "啸谷长风", mainStatText: "气动伤害加成 30.0%", score: 57.8, grade: "B", level: 0, equippedBy: null, equippedName: null, cacheState: "expired" },
  { echoId: "6000056", echoName: "雪鬃狼", cost: 3, sonataSet: "凝夜白霜", mainStatText: "冷凝伤害加成 30.0%", score: 73.6, grade: "A", level: 20, equippedBy: null, equippedName: null },
  { echoId: "6000057", echoName: "游鳞机枢", cost: 3, sonataSet: "彻空冥雷", mainStatText: "导电伤害加成 30.0%", score: 71.9, grade: "A", level: 18, equippedBy: null, equippedName: null, cacheState: "cached" },
  { echoId: "6000058", echoName: "踏光兽", cost: 1, sonataSet: "浮星祛暗", mainStatText: "衍射伤害加成 30.0%", score: 69.3, grade: "A", level: 12, equippedBy: null, equippedName: null },
  { echoId: "6000059", echoName: "角", cost: 4, sonataSet: "沉日劫明", mainStatText: "暴击率 22.0%", score: 80.4, grade: "S", level: 25, equippedBy: null, equippedName: null },
  { echoId: "6000060", echoName: "无归的谬误", cost: 4, sonataSet: "轻云出月", mainStatText: "暴击伤害 44.0%", score: 61.2, grade: "B", level: 0, equippedBy: null, equippedName: null, cacheState: "expired" },
  { echoId: "6000061", echoName: "风鬃狼", cost: 3, sonataSet: "啸谷长风", mainStatText: "气动伤害加成 30.0%", score: 64.7, grade: "B", level: 10, equippedBy: null, equippedName: null },
];

const ALL_ECHO_SEEDS: typeof ECHO_SEEDS = [...ECHO_SEEDS, ...EXTRA_UNEQUIPPED];

const RICH_SUBSTATS: FixtureSubstat[] = [
  { label: "暴击率", value: "9.9%", tier: 7, total: 8, contrib: "+8.6", weight: 1 },
  { label: "暴击伤害", value: "19.8%", tier: 7, total: 8, contrib: "+8.6", weight: 1 },
  { label: "攻击%", value: "10.9%", tier: 7, total: 8, contrib: "+6.1", weight: 0.7 },
  { label: "共鸣效率", value: "10.8%", tier: 6, total: 8, contrib: "+3.4", weight: 0.4 },
  { label: "防御", value: "60", tier: 4, total: 4, contrib: "+0.0", weight: 0 },
];

const FEW_SUBSTATS: FixtureSubstat[] = RICH_SUBSTATS.slice(0, 3);

const SLOT_TEMPLATES: Array<{
  echoId: string;
  echoName: string;
  cost: number;
  sonataSet: string;
  mainStatText: string;
  score: number;
  grade: string;
  substats: FixtureSubstat[];
}> = [
  {
    echoId: "6000042",
    echoName: "无冠者",
    cost: 4,
    sonataSet: "轻云出月",
    mainStatText: "暴击伤害 44.0%",
    score: 92.1,
    grade: "ACE",
    substats: RICH_SUBSTATS,
  },
  {
    echoId: "6000044",
    echoName: "辉萤军势",
    cost: 3,
    sonataSet: "轻云出月",
    mainStatText: "衍射伤害加成 30.0%",
    score: 87.2,
    grade: "S+",
    substats: RICH_SUBSTATS,
  },
  {
    echoId: "6000048",
    echoName: "聚械机偶",
    cost: 3,
    sonataSet: "轻云出月",
    mainStatText: "攻击 18.0%",
    score: 79.5,
    grade: "A",
    substats: FEW_SUBSTATS,
  },
  {
    echoId: "6000051",
    echoName: "叮咚咚",
    cost: 1,
    sonataSet: "隐世回光",
    mainStatText: "攻击 18.0%",
    score: 81.3,
    grade: "A",
    substats: RICH_SUBSTATS,
  },
  {
    echoId: "6000047",
    echoName: "啾啾河豚",
    cost: 1,
    sonataSet: "隐世回光",
    mainStatText: "生命 18.0%",
    score: 76.4,
    grade: "A",
    substats: RICH_SUBSTATS,
  },
];

function selfBuffTags(seed: CharacterSeed, slots: EchoSlotItem[]): string[] {
  const tags: string[] = [];
  if (seed.sequence > 0) {
    tags.push(`共鸣链 ${seed.sequence} · 技能伤害 +${10 + seed.sequence * 3}%`);
  }
  tags.push(`武器 ${seed.weaponName} · 攻击 +12%`);
  const set = slots[0]?.sonataSet;
  if (set) {
    tags.push(`套装 ${set} · 属性伤害 +20%`);
  }
  tags.push("队友 维里奈 · 攻击 +20%");
  return tags;
}

function combatPanel(seed: CharacterSeed): CharacterCombatPanel {
  return {
    characterId: seed.characterId,
    element: seed.element,
    hp: seed.hp,
    atk: seed.atk,
    def: seed.def,
    critRatePct: seed.critRatePct,
    critDmgPct: seed.critDmgPct,
    erPct: seed.erPct,
    elementDmgBonusPct: 61.2,
    basicDmgBonusPct: 28.4,
    heavyDmgBonusPct: 18.6,
    skillDmgBonusPct: 34.8,
    liberationDmgBonusPct: 42.1,
    conversionNotes: ["预览样例：面板由固定数据提供，未接入评分链路。"],
    combatPower: seed.combatPower,
  };
}

function rosterFixture(): RosterCharacter[] {
  return CHARACTER_SEEDS.map((seed) => {
    // 最后一个角色只保留 3 件槽位，用来覆盖“不足 5 件”的空槽位状态。
    const slotCount = seed.characterId === "1501" ? 3 : SLOT_TEMPLATES.length;
    const slots: EchoSlotItem[] = SLOT_TEMPLATES.slice(0, slotCount).map(
      (echo, index) => ({
        slotIndex: index + 1,
        echoName: echo.echoName,
        echoIconUrl: echoIcon(echo.echoId),
        cost: echo.cost,
        sonataSet: echo.sonataSet,
        mainStatText: echo.mainStatText,
        score: echo.score,
        grade: echo.grade,
        substats: echo.substats,
      })
    );

    return {
      characterId: seed.characterId,
      name: seed.name,
      element: seed.element,
      elementIconUrl: elementIcon(seed.element),
      avatarUrl: characterAvatar(seed.characterId),
      portraitUrl: characterPortrait(seed.characterId),
      sequence: seed.sequence,
      weaponName: seed.weaponName,
      weaponIconUrl: null,
      weaponRank: seed.weaponRank,
      totalScore: seed.totalScore,
      avgGrade: seed.avgGrade,
      effectiveRolls: seed.effectiveRolls,
      critRatePct: seed.critRatePct,
      critDmgPct: seed.critDmgPct,
      erPct: seed.erPct,
      targetErPct: seed.targetErPct,
      combatPanel:
        seed.characterId === "1501" ? null : combatPanel(seed),
      selfBuffTags: selfBuffTags(seed, slots),
      slots,
    };
  });
}

function backpackFixture(): BackpackEcho[] {
  return ALL_ECHO_SEEDS.map((echo, index) => ({
    index,
    echoName: echo.echoName,
    echoIconUrl: echoIcon(echo.echoId),
    cost: echo.cost,
    level: echo.level,
    sonataSet: echo.sonataSet,
    mainStatText: echo.mainStatText,
    score: echo.score,
    grade: echo.grade,
    equippedBy: echo.equippedBy,
    equippedName: echo.equippedName,
    equippedAvatarUrl: echo.equippedBy ? characterAvatar(echo.equippedBy) : null,
    substats:
      echo.equippedBy === null ? FEW_SUBSTATS : RICH_SUBSTATS,
    favorite: echo.favorite,
    cacheState: echo.cacheState,
  }));
}

const READY_ROSTER = rosterFixture();
const READY_BACKPACK = backpackFixture();

function teamMemberFromRoster(character: RosterCharacter): TeamMember {
  return {
    characterId: character.characterId,
    name: character.name,
    element: character.element,
    elementIconUrl: character.elementIconUrl,
    avatarUrl: character.avatarUrl,
    sequence: character.sequence,
    weaponName: character.weaponName,
    weaponRank: character.weaponRank,
    panel: character.combatPanel,
    echoes: character.slots,
  };
}

function teamFromRoster(
  index: number,
  id: string,
  name: string,
  isTemplate: boolean,
  memberIds: string[]
): TeamPreset {
  const members = memberIds
    .map((characterId) =>
      READY_ROSTER.find((character) => character.characterId === characterId)
    )
    .filter((character): character is RosterCharacter => Boolean(character))
    .map(teamMemberFromRoster);
  const echoScores = members.flatMap((member) =>
    member.echoes.map((echo) => echo.score)
  );
  const average = echoScores.length
    ? echoScores.reduce((sum, score) => sum + score, 0) / echoScores.length
    : 0;
  return {
    index,
    id,
    name,
    isTemplate,
    teamCombatPower: Math.round(
      members.reduce((sum, member) => sum + (member.panel?.combatPower ?? 0), 0)
    ),
    grade: gradeForAverageScore(average),
    members,
    teamBuffs: [],
  };
}

const READY_TEAMS: TeamPreset[] = [
  teamFromRoster(0, "recommended-spectro", "衍射速切", true, [
    "1304",
    "1505",
    "1409",
  ]),
  teamFromRoster(1, "recommended-glacio", "冷凝爆发", true, [
    "1107",
    "1205",
    "1505",
  ]),
  teamFromRoster(2, "local-jinhsi", "自定义 · 今汐主 C", false, [
    "1304",
    "1107",
    "1505",
  ]),
];

const orbFixture = () => ({
  burstSeq: 0,
  isSyncing: false,
  activeCharacterId: "1304",
  avatarUrl: characterAvatar("1304"),
  overlaysVisible: false,
});

function baseShell(): ShellSnapshot {
  return {
    activeUid: "100234567",
    activePlayerName: "漂泊者",
    userAvatarUrl: null,
    accounts: [{ uid: "100234567", playerName: "漂泊者" }],
    needsOnboarding: false,
    kuroHasToken: true,
    kuroLastSyncAt: minutesAgo(12),
    kuroSyncProgress: null,
    statusBanner: "库街区数据存在同步延时，游戏内实时识别优先。",
    rosterCount: READY_ROSTER.length,
    backpackCount: READY_BACKPACK.length,
    teamCount: READY_TEAMS.length,
    syncCount: 5,
    orb: orbFixture(),
  };
}

export function shellFixture(): ShellSnapshot {
  const scenario = previewScenario();
  const shell = baseShell();

  if (scenario === "onboarding-unauthorized") {
    return {
      ...shell,
      activePlayerName: "",
      activeUid: "",
      accounts: [],
      needsOnboarding: true,
      kuroHasToken: false,
      kuroLastSyncAt: null,
      kuroSyncProgress: null,
      statusBanner: "首次启动需要连接库街区完成授权。",
      rosterCount: 0,
      backpackCount: 0,
      teamCount: 0,
      syncCount: 0,
      orb: { ...shell.orb, isSyncing: false, activeCharacterId: null },
    };
  }

  if (scenario === "onboarding-progress") {
    return {
      ...shell,
      needsOnboarding: true,
      kuroHasToken: true,
      kuroLastSyncAt: null,
      kuroSyncProgress: "正在同步角色详情（12 / 45）…",
      statusBanner: "正在执行首次全量同步。",
      rosterCount: 0,
      backpackCount: 0,
      teamCount: 0,
      syncCount: 0,
      orb: { ...shell.orb, isSyncing: true, activeCharacterId: null },
    };
  }

  if (scenario === "onboarding-failure") {
    return {
      ...shell,
      needsOnboarding: true,
      kuroHasToken: true,
      kuroLastSyncAt: null,
      kuroSyncProgress: null,
      statusBanner: "库街区登录已过期，需要重新授权。",
      rosterCount: 0,
      backpackCount: 0,
      teamCount: 0,
      syncCount: 0,
      orb: { ...shell.orb, isSyncing: false, activeCharacterId: null },
      syncError: {
        kind: "auth_expired",
        message: "库街区登录已过期，需要重新授权。",
        at: minutesAgo(2 * 24 * 60),
      },
    };
  }

  if (scenario === "onboarding-complete") {
    return {
      ...shell,
      needsOnboarding: true,
      kuroHasToken: true,
      kuroLastSyncAt: minutesAgo(1),
      kuroSyncProgress: null,
      statusBanner: "首次全量同步已完成。",
      rosterCount: READY_ROSTER.length,
      backpackCount: READY_BACKPACK.length,
      teamCount: READY_TEAMS.length,
      syncCount: 1,
      orb: { ...shell.orb, isSyncing: false, activeCharacterId: "1304" },
    };
  }

  if (scenario === "teams-empty") {
    return {
      ...shell,
      teamCount: 0,
      statusBanner: "本地预览 · 空配队状态。",
    };
  }

  if (scenario === "backpack-empty") {
    return {
      ...shell,
      backpackCount: 0,
      statusBanner: "本地预览 · 空背包状态。",
    };
  }

  if (scenario === "loading") {
    return {
      ...shell,
      kuroSyncProgress: "正在同步角色详情（12 / 45）…",
      rosterCount: 0,
      backpackCount: 0,
      teamCount: 0,
      syncCount: 0,
      orb: { ...shell.orb, isSyncing: true },
      statusBanner: "本地预览 · 正在同步样例档案。",
    };
  }

  if (scenario === "empty" || scenario === "sync-failure") {
    return {
      ...shell,
      rosterCount: 0,
      backpackCount: 0,
      teamCount: 0,
      syncCount: 0,
      statusBanner:
        scenario === "empty"
          ? "本地预览 · 空档案状态。"
          : "库街区登录已过期，需要重新授权。",
      syncError:
        scenario === "sync-failure"
          ? { kind: "auth_expired", message: "库街区登录已过期，需要重新授权。", at: minutesAgo(2 * 24 * 60) }
          : null,
      kuroHasToken: scenario === "empty",
      kuroLastSyncAt:
        scenario === "empty" ? null : minutesAgo(2 * 24 * 60),
    };
  }

  return shell;
}

export function rosterFixtureForScenario(): RosterCharacter[] {
  const scenario = previewScenario();
  return scenario === "ready" ||
    scenario === "fetch-failure" ||
    scenario === "teams-empty" ||
    scenario === "backpack-empty" ||
    scenario === "onboarding-complete"
    ? READY_ROSTER
    : [];
}

export function backpackFixtureForScenario(): BackpackEcho[] {
  const scenario = previewScenario();
  return scenario === "backpack-empty"
    ? []
    : scenario === "ready" ||
        scenario === "fetch-failure" ||
        scenario === "teams-empty" ||
        scenario === "onboarding-complete"
      ? READY_BACKPACK
      : [];
}

export function teamsFixtureForScenario(): TeamPreset[] {
  const scenario = previewScenario();
  return scenario === "teams-empty"
    ? []
    : scenario === "ready" ||
        scenario === "fetch-failure" ||
        scenario === "backpack-empty" ||
        scenario === "onboarding-complete"
      ? READY_TEAMS
      : [];
}

export function syncLogsFixture(): SyncLogsData {
  const shell = shellFixture();
  return {
    kuroHasToken: shell.kuroHasToken,
    kuroLastSyncAt: shell.kuroLastSyncAt,
    kuroSyncProgress: shell.kuroSyncProgress,
    isSyncing: shell.orb.isSyncing,
    logs:
      previewScenario() === "ready" ||
      previewScenario() === "fetch-failure" ||
      previewScenario() === "onboarding-complete"
        ? ([
            {
              timestamp: minutesAgo(12),
              pageType: "全量同步",
              characterName: "全账号",
              summary: "角色与已装备声骸写入本地档案。",
              status: "成功",
              fingerprint: null,
              kind: "sync",
            },
            {
              timestamp: minutesAgo(26),
              pageType: "视觉识别",
              characterName: "今汐",
              summary: "无冠者入库 · 全角色最高适配 今汐。",
              status: "已入库",
              fingerprint: null,
              kind: "echo",
              echoName: "无冠者",
              echoIconUrl: echoIcon("6000042"),
              bestCharacterName: "今汐",
              bestCharacterAvatarUrl: characterAvatar("1304"),
              score: 92.1,
              grade: "ACE",
            },
            {
              timestamp: minutesAgo(120),
              pageType: "视觉识别",
              characterName: "珂莱塔",
              summary: "辉萤军势入库 · 全角色最高适配 珂莱塔。",
              status: "已入库",
              fingerprint: null,
              kind: "echo",
              echoName: "辉萤军势",
              echoIconUrl: echoIcon("6000044"),
              bestCharacterName: "珂莱塔",
              bestCharacterAvatarUrl: characterAvatar("1107"),
              score: 87.2,
              grade: "S+",
            },
            {
              timestamp: minutesAgo(24 * 60),
              pageType: "视觉识别",
              characterName: "长离",
              summary: "聚械机偶入库 · 全角色最高适配 长离。",
              status: "已入库",
              fingerprint: null,
              kind: "echo",
              echoName: "聚械机偶",
              echoIconUrl: echoIcon("6000048"),
              bestCharacterName: "长离",
              bestCharacterAvatarUrl: characterAvatar("1205"),
              score: 79.5,
              grade: "A",
            },
            {
              timestamp: minutesAgo(100 * 24 * 60),
              pageType: "全量同步",
              characterName: "全账号",
              summary: "超过 3 个月的旧同步记录，应在保留期外。",
              status: "成功",
              fingerprint: null,
              kind: "sync",
            },
          ] satisfies SyncLogItem[])
        : [],
    orb: shell.orb,
  };
}


/* --------------------------------------------------------------------------
   HUD / Orb 开发预览
   -------------------------------------------------------------------------- */

const emptyHud = (): HudState => ({
  hasDetection: false,
  echoName: "",
  echoIconUrl: null,
  sonataSet: null,
  sonataIconUrl: null,
  costLv: "",
  characterName: "",
  element: "",
  elementIconUrl: null,
  sequence: 0,
  mainStatText: "",
  mainStatValid: true,
  advice: null,
  scoreText: "—",
  grade: "",
  hasScore: false,
  substats: [],
  matches: [],
  mode: "other",
});

export function hudFixtureForScenario(): HudState {
  const scenario = previewScenario();
  if (scenario === "hud-empty") return emptyHud();

  const matches = [
    {
      characterId: "1304",
      characterName: "今汐",
      avatarUrl: characterAvatar("1304"),
      score: "88.4",
      grade: "S+",
    },
    {
      characterId: "1603",
      characterName: "椿",
      avatarUrl: characterAvatar("1603"),
      score: "76.2",
      grade: "S",
    },
    {
      characterId: "1205",
      characterName: "长离",
      avatarUrl: characterAvatar("1205"),
      score: "71.5",
      grade: "A",
    },
  ];

  return {
    hasDetection: true,
    echoName: "无冠者",
    echoIconUrl: echoIcon("6000042"),
    sonataSet: "轻云出月",
    sonataIconUrl: "assets/sonata/轻云出月.webp",
    costLv: "4C · +10",
    characterName: "今汐",
    element: "衍射",
    elementIconUrl: elementIcon("衍射"),
    sequence: 2,
    mainStatText: "暴击伤害 44.0%",
    mainStatValid: true,
    advice: "继续强化 · 未满级 3 孔，双暴概率 18.7%",
    scoreText: "92.1",
    grade: "ACE",
    hasScore: true,
    substats: RICH_SUBSTATS.slice(0, 2),
    matches,
    mode: scenario === "hud-other" ? "other" : "backpack",
    weaponName: "诸方玄枢",
    weaponRank: 1,
    unmaxedSockets: 3,
    doubleCritChancePct: 18.7,
    overlayUnlocked: scenario === "hud-unlocked",
    buffItems: [
      { id: "weight-cr", group: "weight", label: "暴击 / 暴伤", detail: "动态权重来源", valuePct: 0, scoreDelta: 0.8, enabledByDefault: true },
      { id: "seq-2", group: "sequence", label: "2 链", detail: "技能伤害 +16%", valuePct: 16, scoreDelta: 1.6, enabledByDefault: true },
      { id: "weapon-1", group: "weapon", label: "精炼 1", detail: "攻击 +12%", valuePct: 12, scoreDelta: 1.2, enabledByDefault: true },
      { id: "sonata", group: "sonata", label: "轻云出月", detail: "属性伤害 +20%", valuePct: 20, scoreDelta: 2.0, enabledByDefault: true },
      { id: "teammate", group: "teammate", label: "维里奈", detail: "攻击 +20%", valuePct: 20, scoreDelta: 1.5, enabledByDefault: true },
      { id: "teammate-weapon", group: "teammateWeapon", label: "星序协响", detail: "共鸣效率 +10%", valuePct: 10, scoreDelta: 0.6, enabledByDefault: true },
    ],
    slotCompare: {
      cost: 4,
      currentName: "无冠者",
      currentScore: 92.1,
      currentGrade: "ACE",
      currentIconUrl: echoIcon("6000042"),
      candidateName: "角",
      candidateScore: 80.4,
      candidateGrade: "S",
      candidateIconUrl: echoIcon("6000059"),
    },
  };
}

export function orbFixtureForScenario(): OrbState {
  const scenario = previewScenario();
  const base: OrbState = {
    burstSeq: 0,
    isSyncing: false,
    activeCharacterId: "1304",
    avatarUrl: characterAvatar("1304"),
    overlaysVisible: false,
  };
  if (scenario === "orb-burst" || scenario === "orb-pop") {
    return {
      ...base,
      burstSeq: 1,
      latestEchoName: "无冠者",
      latestEchoIconUrl: echoIcon("6000042"),
      latestScore: "92.1",
      latestGrade: "ACE",
      popVisible: scenario === "orb-pop",
    };
  }
  return base;
}
