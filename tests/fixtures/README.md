# `tests/fixtures/` —— 本地 OCR 回归测试样本目录

本目录用于存放**从 Windows 真机采集的无损 PNG 截图**，作为 `rust/` 下 OCR 引擎（DBNet 检测 + SVTR 识别）与 `scorer-core` 打分逻辑的离线回归语料。样本本身**不入库**（截图中包含个人账号 UI、分辨率庞大），只提交本说明文件。

---

## 1. 为什么必须是无损 PNG

- 鸣潮声骸副词条字号小、且依赖末尾 `%` 区分大小攻击 / 大小生命 / 大小防御。微信 / QQ / 论坛等渠道的转发会二次压缩，**抹掉小数点与小数字边缘**，导致档位吸附（`snap_substat`）误判。
- 采集方式：游戏内截图快捷键 / Win+Shift+S 保存为 PNG，或 `PowerShell` 截屏后以 `image/png` 无压缩写出。**禁止**：JPEG、WebP、经过聊天软件转发的图、手机翻拍。
- 建议保留完整窗口客户区（无边框窗口化，不裁黑边），不要手工裁剪或缩放，ROI 与检测逻辑需要原始像素。

## 2. 命名约定

```
tests/fixtures/<screen_type>__<resolution>__<aspect>__<hdr>__<note>.png
```

示例：

```
tests/fixtures/character_echo__2560x1440__16-9__hdr-off__4c-atk-pct-5sub.png
tests/fixtures/character_echo__3440x1440__21-9__hdr-off__3c-glacio-3sub.png
tests/fixtures/inventory__3840x2160__16-9__hdr-on__1c-hp-pct-1sub.png
```

- `screen_type`：`character_echo`（角色声骸页）/ `inventory`（背包页）。
- `resolution`：`宽x高`，纯数字。
- `aspect`：`16-9`、`21-9`、`32-9`。
- `hdr`：`hdr-on` / `hdr-off`，HDR 过曝会影响灰度与二值化阈值。
- `note`：`<cost>-<主词条>-<副词条数量>sub` 之类的简述，避免空格与中文标点。

配套标注文件（可选，推荐）：

```
tests/fixtures/<同名>.expected.json
```

内容为人工核对后的期望解析结果，字段与 `DetectionResponse` 对齐，例如：

```json
{
  "screenType": "character_echo",
  "echoName": "共鸣回响·鸣式·虚造神型",
  "cost": 4,
  "level": 25,
  "mainStat": { "key": "atk_pct", "value": 33.0 },
  "sonataSet": "雪落无声之愿",
  "characterId": "feixue",
  "substats": [
    { "key": "crit_rate", "snappedValue": 6.9 },
    { "key": "atk_pct", "snappedValue": 8.6 },
    { "key": "heavy_dmg", "snappedValue": 7.9 },
    { "key": "energy_regen", "snappedValue": 10.0 },
    { "key": "basic_dmg", "snappedValue": 7.1 }
  ]
}
```

## 3. 必测覆盖矩阵（最低要求）

| 维度 | 至少覆盖 |
| :--- | :--- |
| 分辨率 / 比例 | 1920x1080（16:9）、2560x1440（16:9）、3440x1440（21:9）、3840x2160（16:9） |
| 界面 | 角色声骸页、背包页（无角色上下文） |
| 副词条数量 | 1、2、3、4、5 条各 ≥1 张（验证未满级止损与期望计算） |
| COST | 1C、3C、4C 各 ≥1 张 |
| 词条混排 | 大小攻击 / 大小生命 / 大小防御同屏，验证 `%` 判定与固定值吸附 |
| HDR | `hdr-on` 与 `hdr-off` 各 ≥1 张 |
| 边界 | 低档双暴、满档双暴、主词条歪（触发降级门控）各 ≥1 张 |

## 4. 如何在本地跑测试

集成测试位于 `rust/src/engine.rs`（`mod integration_tests`），当前会读取仓库根目录下的：

```
public/assets/aistudio/_____2026-12-05_185049_e7eccc6e.png   # 16:9 基准样本
public/assets/aistudio/_____2026-12-05_185038_fabfa6cc.png   # 备用样本
```

并自动合成 21:9 / 32:9 变体。**这些图片不入库**，缺失时测试会自动跳过（不报错）。

推荐做法：把采集到的样本放进本目录，再建立软链接供测试读取（Windows 可用目录联接或直接复制）：

```bash
mkdir -p public/assets/aistudio
ln -sf "$PWD/tests/fixtures/character_echo__2560x1440__16-9__hdr-off__4c-atk-pct-5sub.png" \
       public/assets/aistudio/_____2026-12-05_185049_e7eccc6e.png
ln -sf "$PWD/tests/fixtures/<另一张样本>.png" \
       public/assets/aistudio/_____2026-12-05_185038_fabfa6cc.png
```

然后运行：

```bash
cd rust
cargo test                     # 单元测试 + 集成测试（样本缺失则自动跳过）
cargo test -- --nocapture      # 打印识别日志与 correction_logs
```

单张图快速人工核对（输出完整 JSON，含 `timing`、`anchors`、`correctionLogs`）：

```bash
cd rust
cargo run --release -- --models ../models/ppocrv4 \
  ../tests/fixtures/character_echo__2560x1440__16-9__hdr-off__4c-atk-pct-5sub.png
```

## 5. 隐私与体积提示

- 截图可能包含 UID / 昵称，入库前必须裁剪或打码；**默认全部不入库**（`.gitignore` 已忽略 `debug_crops/`，本目录仅保留 `README.md`）。
- 单张 4K PNG 常见 8–15MB，请勿批量提交；如需共享语料，请压缩为 PNG 最优级别后放入对象存储或私有 Release 附件。
