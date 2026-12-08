declare global {
  interface Window {
    __TAURI_INTERNALS__?: unknown;
  }
}

export interface AccountSummary {
  uid: string;
  playerName: string;
}

export interface OrbState {
  burstSeq: number;
  isSyncing: boolean;
  activeCharacterId: string | null;
  avatarUrl: string | null;
  overlaysVisible: boolean;
  /** 以下字段是 Pop / Burst 的前端扩展；真实 Rust 状态暂未提供。 */
  latestEchoName?: string | null;
  latestEchoIconUrl?: string | null;
  latestScore?: string | null;
  latestGrade?: string | null;
  popVisible?: boolean;
}

/** 同步失败的结构化原因；由 Rust 的 syncError 字段直接提供。 */
export type SyncErrorKind =
  | "auth_expired"
  | "privacy_off"
  | "interrupted"
  | "rate_limited";

export interface SyncError {
  kind: SyncErrorKind;
  message: string;
  at?: string | null;
}

export interface ShellSnapshot {
  activeUid: string;
  activePlayerName: string;
  userAvatarUrl: string | null;
  accounts: AccountSummary[];
  needsOnboarding: boolean;
  kuroHasToken: boolean;
  kuroLastSyncAt: string | null;
  kuroSyncProgress: string | null;
  statusBanner: string;
  rosterCount: number;
  backpackCount: number;
  teamCount: number;
  syncCount: number;
  orb: OrbState;
  /** 可选：真实环境由 Rust 补齐；开发预览由 fixture 提供。 */
  syncError?: SyncError | null;
}

export interface SubstatItem {
  label: string;
  value: string;
  tier: number;
  total: number;
  contrib: string;
  weight: number;
}

export interface EchoSlotItem {
  slotIndex: number;
  echoName: string;
  echoIconUrl: string | null;
  cost: number;
  sonataSet: string;
  mainStatText: string;
  score: number;
  grade: string;
  substats: SubstatItem[];
}

export interface CharacterCombatPanel {
  characterId: string;
  element: string;
  hp: number;
  atk: number;
  def: number;
  critRatePct: number;
  critDmgPct: number;
  erPct: number;
  elementDmgBonusPct: number;
  basicDmgBonusPct: number;
  heavyDmgBonusPct: number;
  skillDmgBonusPct: number;
  liberationDmgBonusPct: number;
  conversionNotes: string[];
  combatPower: number;
}

export interface RosterCharacter {
  characterId: string;
  name: string;
  element: string;
  elementIconUrl: string | null;
  avatarUrl: string | null;
  portraitUrl: string | null;
  sequence: number;
  weaponName: string;
  weaponIconUrl: string | null;
  weaponRank: number;
  totalScore: number;
  avgGrade: string;
  effectiveRolls: number;
  critRatePct: number;
  critDmgPct: number;
  erPct: number;
  targetErPct: number;
  combatPanel: CharacterCombatPanel | null;
  selfBuffTags: string[];
  slots: EchoSlotItem[];
}

export interface BackpackEcho {
  index: number;
  echoName: string;
  echoIconUrl: string | null;
  cost: number;
  level: number;
  sonataSet: string;
  mainStatText: string;
  score: number;
  grade: string;
  equippedBy: string | null;
  equippedName: string | null;
  equippedAvatarUrl: string | null;
  substats: SubstatItem[];
  /** 可选前端演示字段；真实档案由 backend 补齐。TODO(backend): favorite/cacheState。 */
  favorite?: boolean;
  cacheState?: "cached" | "expired";
}

export type BuffScope = "selfOnly" | "teammatesOnly" | "anyMember";

export interface TeamBuff {
  id: string;
  sourceCharId: string;
  sourceTag: string;
  label: string;
  statKey: string;
  valuePct: number;
  scope: BuffScope;
  targetMembers: string[];
}

export interface TeamMember {
  characterId: string;
  name: string;
  element: string;
  elementIconUrl: string | null;
  avatarUrl: string | null;
  sequence: number;
  weaponName: string;
  weaponRank: number;
  panel: CharacterCombatPanel | null;
  echoes: EchoSlotItem[];
}

export interface TeamPreset {
  index: number;
  id: string;
  name: string;
  isTemplate: boolean;
  teamCombatPower: number;
  grade: string;
  members: TeamMember[];
  teamBuffs: TeamBuff[];
}

export interface SyncLogItem {
  timestamp: string;
  pageType: string;
  characterName: string;
  summary: string;
  status: string;
  fingerprint: string | null;
  /** 以下为时间流增强字段；真实 Rust 日志缺失时由前端降级展示。 */
  kind?: "echo" | "sync" | "auth";
  echoName?: string | null;
  echoIconUrl?: string | null;
  bestCharacterName?: string | null;
  bestCharacterAvatarUrl?: string | null;
  score?: number | null;
  grade?: string | null;
}

export interface SyncLogsData {
  kuroHasToken: boolean;
  kuroLastSyncAt: string | null;
  kuroSyncProgress: string | null;
  isSyncing: boolean;
  logs: SyncLogItem[];
  orb: OrbState;
}

export interface HudMatch {
  characterId: string;
  characterName: string;
  avatarUrl: string | null;
  score: string;
  grade: string;
}

/* --------------------------------------------------------------------------
   总览数据契约
   来源标注：tauri = 真实命令；fixture = 开发预览固定数据；
   derived = 本地派生；local = 本机偏好（无后端命令，阶段 1 临时方案）。
   -------------------------------------------------------------------------- */

export type DataSource = "tauri" | "fixture" | "derived" | "local";

export interface OverviewSources {
  shell: DataSource;
  roster: DataSource;
  backpack: DataSource;
  teams: DataSource;
  syncLogs: DataSource;
  trainingCharacterId: DataSource;
  equippedCount: DataSource;
  pendingCount: DataSource;
}

export interface OverviewData {
  shell: ShellSnapshot;
  roster: RosterCharacter[];
  backpack: BackpackEcho[];
  teams: TeamPreset[];
  syncLogs: SyncLogsData;
  trainingCharacterId: string | null;
  /** 已装备声骸件数；与背包总件数分开统计。 */
  equippedCount: number;
  pendingCount: number;
  sources: OverviewSources;
  isPreview: boolean;
}

export type HudMode = "echo" | "character" | "backpack" | "other";

export type HudBuffGroup =
  | "weight"
  | "sequence"
  | "weapon"
  | "sonata"
  | "teammate"
  | "teammateWeapon";

export interface HudBuffItem {
  id: string;
  group: HudBuffGroup;
  label: string;
  detail: string;
  valuePct: number;
  scoreDelta: number;
  enabledByDefault?: boolean;
}

export interface HudSlotCompare {
  cost: number;
  currentName: string | null;
  currentScore: number | null;
  currentGrade: string | null;
  currentIconUrl: string | null;
  candidateName: string;
  candidateScore: number;
  candidateGrade: string;
  candidateIconUrl: string | null;
}

export interface HudState {
  hasDetection: boolean;
  echoName: string;
  echoIconUrl: string | null;
  sonataSet: string | null;
  sonataIconUrl: string | null;
  costLv: string;
  characterName: string;
  element: string;
  elementIconUrl: string | null;
  sequence: number;
  mainStatText: string;
  mainStatValid: boolean;
  advice: string | null;
  scoreText: string;
  grade: string;
  hasScore: boolean;
  substats: SubstatItem[];
  matches: HudMatch[];
  /** 可选前后端扩展；缺失时 HUD 降级展示。TODO(backend): mode / unmaxed / buffItems / slotCompare。 */
  mode?: HudMode;
  weaponName?: string | null;
  weaponRank?: number | null;
  unmaxedSockets?: number | null;
  doubleCritChancePct?: number | null;
  overlayUnlocked?: boolean;
  buffItems?: HudBuffItem[];
  slotCompare?: HudSlotCompare | null;
}

/* 元素色的唯一出口是 L0 变量，组件不得散落硬编码色值。 */
export function colorForElement(element: string): string {
  switch (element.trim()) {
    case "冷凝":
    case "Glacio":
      return "var(--el-glacio)";
    case "热熔":
    case "Fusion":
      return "var(--el-fusion)";
    case "导电":
    case "Electro":
      return "var(--el-electro)";
    case "气动":
    case "Aero":
      return "var(--el-aero)";
    case "衍射":
    case "Spectro":
      return "var(--el-spectro)";
    case "湮灭":
    case "Havoc":
      return "var(--el-havoc)";
    default:
      return "var(--el-none)";
  }
}

export function colorForWeight(weight: number): string {
  if (weight >= 0.85) return "var(--tier-gold)";
  if (weight >= 0.55) return "var(--tier-purple)";
  if (weight >= 0.25) return "var(--tier-blue)";
  return "var(--text-muted)";
}

export function colorForGrade(grade: string): string {
  if (grade.startsWith("ACE") || grade.startsWith("S")) return "var(--tier-gold)";
  if (grade.startsWith("A")) return "var(--tier-purple)";
  if (grade.startsWith("B")) return "var(--tier-blue)";
  return "var(--text-secondary)";
}

/* --------------------------------------------------------------------------
   展示与状态辅助
   -------------------------------------------------------------------------- */

/** 只读取 Rust 输出的结构化错误，不再从 statusBanner 做关键字推断。 */
export function detectSyncError(shell: ShellSnapshot): SyncError | null {
  return shell.syncError ?? null;
}

const MINUTE = 60_000;
const HOUR = 60 * MINUTE;
const DAY = 24 * HOUR;

/** 相对时间：刚刚 / n 分钟前 / n 小时前 / n 天前 / 具体日期。 */
export function formatRelativeTime(iso: string | null | undefined, now = Date.now()): string {
  if (!iso) return "从未同步";
  const ts = Date.parse(iso);
  if (Number.isNaN(ts)) return "时间未知";
  const diff = Math.max(0, now - ts);
  if (diff < MINUTE) return "刚刚";
  if (diff < HOUR) return `${Math.floor(diff / MINUTE)} 分钟前`;
  if (diff < DAY) return `${Math.floor(diff / HOUR)} 小时前`;
  if (diff < 30 * DAY) return `${Math.floor(diff / DAY)} 天前`;
  const d = new Date(ts);
  const mm = `${d.getMonth() + 1}`.padStart(2, "0");
  const dd = `${d.getDate()}`.padStart(2, "0");
  return `${d.getFullYear()}-${mm}-${dd}`;
}

/** 个人战力：缺少面板数据时返回 null，排序时置后，不用评分伪装。 */
export function personalPower(character: RosterCharacter): number | null {
  const power = character.combatPanel?.combatPower;
  return typeof power === "number" && Number.isFinite(power) ? power : null;
}

/**
 * 统一的个人战力比较：战力降序 → 5 件总分降序 → 中文名升序。
 * 缺少面板数据的角色始终置后，避免三处各自兜底选出不同默认角色。
 */
export function compareByPersonalPower(
  a: RosterCharacter,
  b: RosterCharacter
): number {
  const left = personalPower(a);
  const right = personalPower(b);
  if (left === null && right === null) {
    if (b.totalScore !== a.totalScore) return b.totalScore - a.totalScore;
    return a.name.localeCompare(b.name, "zh-CN");
  }
  if (left === null) return 1;
  if (right === null) return -1;
  if (right !== left) return right - left;
  if (b.totalScore !== a.totalScore) return b.totalScore - a.totalScore;
  return a.name.localeCompare(b.name, "zh-CN");
}

/** 已装备声骸：优先用 roster slots 之和，缺槽位时退回 backpack.equippedBy。 */
export function countEquippedEchoes(
  roster: RosterCharacter[],
  backpack: BackpackEcho[]
): number {
  const fromRoster = roster.reduce(
    (total, character) => total + character.slots.length,
    0
  );
  if (fromRoster > 0) return fromRoster;
  return backpack.filter((echo) => echo.equippedBy !== null).length;
}

export function formatPower(character: RosterCharacter): string {
  const power = personalPower(character);
  if (power === null) return "—";
  return Math.round(power).toLocaleString("zh-CN");
}

export function formatScore(score: number, digits = 1): string {
  return score.toFixed(digits);
}

/* --------------------------------------------------------------------------
   阶段 3-a 共享派生
   -------------------------------------------------------------------------- */

export const CYCLE_SEGMENTS = 12;
export const CYCLE_SECONDS = 24;

/** 与阶段 2 二级页一致的归一化循环估算；仅供本地横向比较。 */
export function estimateCycleDamage(
  panel: CharacterCombatPanel
): { dpr: number; dps: number } {
  const critRate = Math.min(100, Math.max(0, panel.critRatePct)) / 100;
  const critDmg = Math.max(0, panel.critDmgPct) / 100;
  const expectedCrit = 1 + critRate * Math.max(0, critDmg - 1);
  const typeBonus =
    (panel.basicDmgBonusPct +
      panel.heavyDmgBonusPct +
      panel.skillDmgBonusPct +
      panel.liberationDmgBonusPct) /
    4 /
    100;
  const bonus = 1 + panel.elementDmgBonusPct / 100 + typeBonus;
  const dpr = panel.atk * expectedCrit * bonus * CYCLE_SEGMENTS;
  return {
    dpr: Math.round(dpr),
    dps: Math.round(dpr / CYCLE_SECONDS),
  };
}

export function averageEchoScore(
  items: Array<{ score: number }>
): number | null {
  if (items.length === 0) return null;
  const total = items.reduce((sum, item) => sum + item.score, 0);
  return total / items.length;
}

export function gradeForAverageScore(score: number): string {
  if (score >= 82) return "ACE";
  if (score >= 75) return "S+";
  if (score >= 68) return "S";
  if (score >= 55) return "A";
  return "B";
}

/** 兼容 Rust 的 Unix 秒级时间戳与 ISO 字符串。 */
export function normalizeTimestamp(value: string | null | undefined): string | null {
  if (!value) return null;
  const raw = value.trim();
  if (/^\d+$/.test(raw)) {
    const numeric = Number(raw);
    if (!Number.isFinite(numeric)) return null;
    return new Date(numeric > 1e12 ? numeric : numeric * 1000).toISOString();
  }
  const parsed = Date.parse(raw);
  return Number.isNaN(parsed) ? null : new Date(parsed).toISOString();
}

/* --------------------------------------------------------------------------
   loading 表面的阶段与进度
   -------------------------------------------------------------------------- */

export type LoadingPhase =
  | "awaiting-auth"
  | "fetching-roster"
  | "fetching-details"
  | "writing"
  | "ready";

export interface LoadingProgress {
  done: number;
  total: number;
}

export interface LoadingMeta {
  accountName?: string | null;
  accountUid?: string | null;
  lastSyncAt?: string | null;
  rosterCount?: number;
  /** 已装备声骸件数（与背包总量分开）。 */
  equippedCount?: number;
  /** 背包内声骸总件数。 */
  backpackCount?: number;
}

/** 冷启动 vs 打开面板：只影响等待原因文案。 */
export type LoadingReason = "coldStart" | "panelOpen";
