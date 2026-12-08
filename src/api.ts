import { invoke } from "@tauri-apps/api/core";
import * as fixtures from "./api.fixtures";
import type {
  BackpackEcho,
  DataSource,
  HudState,
  OrbState,
  OverviewData,
  RosterCharacter,
  ShellSnapshot,
  SyncLogsData,
  TeamPreset,
} from "./types";
import { compareByPersonalPower, countEquippedEchoes } from "./types";

/** 真实 Tauri 环境检测：只有存在 __TAURI_INTERNALS__ 才允许走 invoke。 */
export const isTauriEnvironment = (): boolean =>
  typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

const PREVIEW_FAILURE = "预览：读取本地档案失败（?preview=fetch-failure）。";

/**
 * 读取命令：真实环境始终 invoke；没有 Tauri 时才使用本地固定数据。
 * 预览失败态只用于核对 ErrorState，不影响真实环境。
 */
async function readCommand<T>(command: string, fallback: () => T): Promise<T> {
  if (!isTauriEnvironment()) {
    if (fixtures.previewScenario() === "fetch-failure") {
      throw new Error(PREVIEW_FAILURE);
    }
    return fallback();
  }
  return invoke<T>(command);
}

/** 写命令在预览模式下不产生副作用，只回报固定壳层数据。 */
async function previewShellOr<T>(
  command: string,
  fallback: () => T,
  args?: Record<string, unknown>
): Promise<T> {
  if (!isTauriEnvironment()) return fallback();
  return invoke<T>(command, args);
}

const MAX_ECHO_LEVEL = 25;

/** 总览聚合：优先复用现有命令，仅补齐后端没有的偏好与派生字段。 */
export async function getOverviewData(): Promise<OverviewData> {
  const [shell, roster, backpack, teams, syncLogs] = await Promise.all([
    api.getShellSnapshot(),
    api.getRosterData(),
    api.getBackpackData(),
    api.getTeamsData(),
    api.getSyncLogs(),
  ]);

  const preferred = await api.getActiveTrainingCharacter();
  const preferredIsValid =
    preferred !== null &&
    roster.some((character) => character.characterId === preferred);
  const strongest = [...roster].sort(compareByPersonalPower)[0];

  const trainingCharacterId = preferredIsValid
    ? preferred
    : strongest?.characterId ?? null;

  const backendSource: DataSource = isTauriEnvironment() ? "tauri" : "fixture";
  const trainingSource: DataSource = preferredIsValid ? backendSource : "derived";

  const equippedCount = countEquippedEchoes(roster, backpack);
  const pendingCount = backpack.filter((echo) => echo.level < MAX_ECHO_LEVEL).length;

  return {
    shell,
    roster,
    backpack,
    teams,
    syncLogs,
    trainingCharacterId,
    equippedCount,
    pendingCount,
    sources: {
      shell: backendSource,
      roster: backendSource,
      backpack: backendSource,
      teams: backendSource,
      syncLogs: backendSource,
      trainingCharacterId: trainingSource,
      equippedCount: "derived",
      pendingCount: "derived",
    },
    isPreview: !isTauriEnvironment(),
  };
}

export const api = {
  getShellSnapshot: () =>
    readCommand<ShellSnapshot>("get_shell_snapshot", () => fixtures.shellFixture()),
  getRosterData: () =>
    readCommand<RosterCharacter[]>("get_roster_data", () =>
      fixtures.rosterFixtureForScenario()
    ),
  getBackpackData: () =>
    readCommand<BackpackEcho[]>("get_backpack_data", () =>
      fixtures.backpackFixtureForScenario()
    ),
  getTeamsData: () =>
    readCommand<TeamPreset[]>("get_teams_data", () =>
      fixtures.teamsFixtureForScenario()
    ),
  getSyncLogs: () =>
    readCommand<SyncLogsData>("get_sync_logs", () => fixtures.syncLogsFixture()),
  getHudState: () =>
    readCommand<HudState>("get_hud_state", () => fixtures.hudFixtureForScenario()),
  getOrbState: () =>
    readCommand<OrbState>("get_orb_state", () => fixtures.orbFixtureForScenario()),
  getActiveTrainingCharacter: () =>
    readCommand<string | null>(
      "get_active_training_character",
      () => fixtures.shellFixture().orb.activeCharacterId
    ),
  setActiveTrainingCharacter: (characterId: string) =>
    previewShellOr<ShellSnapshot>(
      "set_active_training_character",
      () => ({
        ...fixtures.shellFixture(),
        orb: {
          ...fixtures.shellFixture().orb,
          activeCharacterId: characterId,
        },
      }),
      { characterId }
    ),

  openKuroLoginWindow: () =>
    // TODO(backend): Rust 创建/聚焦 kuro-login 官方登录小窗口；前端只持有入口与结果状态。
    isTauriEnvironment()
      ? invoke<void>("open_kuro_login_window")
      : Promise.resolve(),
  runKuroSync: (forceOverwrite: boolean) =>
    isTauriEnvironment()
      ? invoke<void>("run_kuro_sync", { forceOverwrite })
      : Promise.resolve(),
  exportCharacterCard: (charId: string) =>
    isTauriEnvironment()
      ? invoke<string>("export_character_card", { charId })
      : Promise.resolve(""),
  openDashboardWindow: () =>
    isTauriEnvironment()
      ? invoke<void>("open_dashboard_window")
      : Promise.resolve(),
  showHudWindow: () =>
    isTauriEnvironment() ? invoke<void>("show_hud_window") : Promise.resolve(),
  showOrbWindow: () =>
    isTauriEnvironment() ? invoke<void>("show_orb_window") : Promise.resolve(),
  triggerOrbBurst: () =>
    isTauriEnvironment() ? invoke<void>("trigger_orb_burst") : Promise.resolve(),
  getOrbWindowPos: () =>
    isTauriEnvironment()
      ? invoke<[number, number] | null>("get_orb_window_pos")
      : Promise.resolve(null),
  moveOrbWindow: (x: number, y: number) =>
    isTauriEnvironment()
      ? invoke<void>("move_orb_window", { x, y })
      : Promise.resolve(),
  quitApp: () =>
    isTauriEnvironment() ? invoke<void>("quit_app") : Promise.resolve(),
};
