#!/usr/bin/env python3
"""
鸣潮全量图片资源并发拉取脚本（零第三方依赖，仅用 Python 3 标准库）。
从 encore.moe API v2 拉取并落盘到 assets/：
  - assets/characters/avatar/{game_id}.webp         # 角色方形头像 256x256
  - assets/characters/avatar_circle/{game_id}.webp  # 角色圆形头像 256x256
  - assets/characters/portrait/{game_id}.webp       # 角色立绘/编队卡
  - assets/weapons/icon/{id}.webp                   # 武器图标
  - assets/weapons/art/{id}.webp                    # 武器大图 (732)
  - assets/echoes/icon/{id}.webp                    # 声骸头像
  - assets/elements/{name}.webp                     # 属性图标
  - assets/manifest.json                            # 供 Rust / GPUI 快速索引的清单

默认跳过本地已存在且非空的文件（断点续传）；传 --refresh 可强制重下。
"""

from __future__ import annotations

import argparse
import concurrent.futures
import json
import sys
import time
import urllib.error
import urllib.request
from pathlib import Path
from typing import Any

BASE_API = "https://api-v2.encore.moe/api/zh-Hans"
RESOURCE_PREFIX = "https://api-v2.encore.moe/resource/Data"
USER_AGENT = "Mozilla/5.0 (compatible; Google-Agent; +https://developers.google.com/crawling/docs/crawlers-fetchers/google-agent)"

ROOT = Path(__file__).resolve().parent.parent
ASSETS_DIR = ROOT / "assets"


def normalize_resource_url(raw: str | None) -> str | None:
    if not raw or not isinstance(raw, str):
        return None
    s = raw.strip()
    if not s:
        return None
    if s.startswith("http://") or s.startswith("https://"):
        return s
    if s.startswith("/Game/"):
        # Unreal asset path like /Game/.../Foo.Foo -> https://api-v2.encore.moe/resource/Data/Game/.../Foo.webp
        if "." in s.rsplit("/", 1)[-1]:
            s = s.rsplit(".", 1)[0]
        return f"{RESOURCE_PREFIX}{s}.webp"
    return None


def http_get_bytes(url: str, retries: int = 3, timeout: int = 20) -> bytes:
    headers = {"User-Agent": USER_AGENT}
    last_err: Exception | None = None
    for attempt in range(1, retries + 1):
        try:
            req = urllib.request.Request(url, headers=headers)
            with urllib.request.urlopen(req, timeout=timeout) as resp:
                return resp.read()
        except urllib.error.HTTPError as e:
            if e.code == 404:
                raise
            last_err = e
            time.sleep(0.5 * attempt)
        except Exception as e:
            last_err = e
            time.sleep(0.5 * attempt)
    raise RuntimeError(f"GET {url} failed after {retries} retries: {last_err}")


def http_get_json(url: str) -> Any:
    return json.loads(http_get_bytes(url).decode("utf-8"))


def extract_list(payload: Any) -> list[dict[str, Any]]:
    if isinstance(payload, list):
        return payload
    if isinstance(payload, dict):
        for v in payload.values():
            if isinstance(v, list):
                return v
    return []


def download_one(url: str, dest: Path, refresh: bool) -> tuple[str, bool, str]:
    dest.parent.mkdir(parents=True, exist_ok=True)
    if not refresh and dest.exists() and dest.stat().st_size > 128:
        return (str(dest.relative_to(ROOT)), True, "cached")
    try:
        data = http_get_bytes(url)
        if len(data) < 64:
            return (str(dest.relative_to(ROOT)), False, "empty")
        dest.write_bytes(data)
        return (str(dest.relative_to(ROOT)), True, "downloaded")
    except urllib.error.HTTPError as e:
        return (str(dest.relative_to(ROOT)), False, f"http_{e.code}")
    except Exception as e:
        return (str(dest.relative_to(ROOT)), False, f"err:{e}")


def main() -> None:
    parser = argparse.ArgumentParser(description="拉取鸣潮全量角色/武器/声骸图片资源")
    parser.add_argument("--workers", type=int, default=8, help="并发下载线程数 (默认 8)")
    parser.add_argument("--refresh", action="store_true", help="忽略本地缓存强制重新下载")
    args = parser.parse_args()

    print("[1/4] 拉取角色 / 武器 / 声骸列表...")
    chars_list = extract_list(http_get_json(f"{BASE_API}/character"))
    weapons_list = extract_list(http_get_json(f"{BASE_API}/weapon"))
    echoes_list = extract_list(http_get_json(f"{BASE_API}/echo"))
    print(f"      列表就绪: {len(chars_list)} 角色, {len(weapons_list)} 武器, {len(echoes_list)} 声骸")

    print("[2/4] 并发获取角色详情以提取立绘与圆形头像 URL...")
    char_details: dict[int, dict[str, Any]] = {}
    with concurrent.futures.ThreadPoolExecutor(max_workers=args.workers) as pool:
        futs = {
            pool.submit(http_get_json, f"{BASE_API}/character/{c['Id']}"): int(c["Id"])
            for c in chars_list
        }
        for fut in concurrent.futures.as_completed(futs):
            cid = futs[fut]
            try:
                char_details[cid] = fut.result()
            except Exception as e:
                print(f"      [warn] character/{cid} 详情拉取失败: {e}", file=sys.stderr)

    # 收集所有下载任务 (key_tuple -> (url, dest_path))
    tasks: list[tuple[str, str, str, Path]] = []
    manifest: dict[str, Any] = {
        "source": BASE_API,
        "characters": {},
        "weapons": {},
        "echoes": {},
        "elements": {},
    }

    # 1. Characters
    for c in chars_list:
        cid = int(c["Id"])
        name = c.get("Name", str(cid))
        detail = char_details.get(cid, {})

        avatar_url = normalize_resource_url(
            detail.get("RoleHeadIconLarge") or c.get("RoleHeadIcon") or detail.get("RoleHeadIconBig")
        )
        circle_url = normalize_resource_url(detail.get("RoleHeadIconCircle"))
        portrait_url = normalize_resource_url(
            detail.get("FormationRoleCard") or detail.get("RolePortrait") or detail.get("Card")
        )

        entry: dict[str, Any] = {"game_id": cid, "name": name}
        if avatar_url:
            dest = ASSETS_DIR / "characters" / "avatar" / f"{cid}.webp"
            tasks.append(("char_avatar", str(cid), avatar_url, dest))
            entry["avatar"] = str(dest.relative_to(ROOT))
        if circle_url:
            dest = ASSETS_DIR / "characters" / "avatar_circle" / f"{cid}.webp"
            tasks.append(("char_circle", str(cid), circle_url, dest))
            entry["avatar_circle"] = str(dest.relative_to(ROOT))
        if portrait_url:
            dest = ASSETS_DIR / "characters" / "portrait" / f"{cid}.webp"
            tasks.append(("char_portrait", str(cid), portrait_url, dest))
            entry["portrait"] = str(dest.relative_to(ROOT))

        elem = detail.get("ElementIcon") or (c.get("Element") or {}).get("Icon")
        elem_name = (c.get("Element") or {}).get("Name")
        elem_url = normalize_resource_url(elem)
        if elem_name and elem_url and elem_name not in manifest["elements"]:
            dest = ASSETS_DIR / "elements" / f"{elem_name}.webp"
            tasks.append(("element", elem_name, elem_url, dest))
            manifest["elements"][elem_name] = str(dest.relative_to(ROOT))

        manifest["characters"][str(cid)] = entry

    # 2. Weapons (Icon + 732 Big Art)
    for w in weapons_list:
        wid = str(w["Id"])
        name = w.get("Name", wid)
        icon_url = normalize_resource_url(w.get("Icon"))
        art_url = f"{RESOURCE_PREFIX}/Game/Aki/UI/UIResources/Common/Image/IconWeapon732/T_IconWeapon732_{wid}_UI.webp"

        entry = {"id": wid, "name": name}
        if icon_url:
            dest = ASSETS_DIR / "weapons" / "icon" / f"{wid}.webp"
            tasks.append(("weapon_icon", wid, icon_url, dest))
            entry["icon"] = str(dest.relative_to(ROOT))
        dest_art = ASSETS_DIR / "weapons" / "art" / f"{wid}.webp"
        tasks.append(("weapon_art", wid, art_url, dest_art))
        entry["art"] = str(dest_art.relative_to(ROOT))
        manifest["weapons"][wid] = entry

    # 3. Echoes (Icon)
    for e in echoes_list:
        eid = str(e["Id"])
        name = e.get("Name", eid)
        icon_url = normalize_resource_url(e.get("Icon") or e.get("IconMiddle") or e.get("IconSmall"))
        entry = {"id": eid, "name": name}
        if icon_url:
            dest = ASSETS_DIR / "echoes" / "icon" / f"{eid}.webp"
            tasks.append(("echo_icon", eid, icon_url, dest))
            entry["icon"] = str(dest.relative_to(ROOT))
        manifest["echoes"][eid] = entry

    print(f"[3/4] 开始并发下载 {len(tasks)} 张图片资源 (workers={args.workers})...")
    ok_count = 0
    cached_count = 0
    fail_count = 0
    failed_paths: set[str] = set()

    with concurrent.futures.ThreadPoolExecutor(max_workers=args.workers) as pool:
        futs = [pool.submit(download_one, url, dest, args.refresh) for (_, _, url, dest) in tasks]
        for idx, fut in enumerate(concurrent.futures.as_completed(futs), 1):
            rel, ok, reason = fut.result()
            if ok:
                ok_count += 1
                if reason == "cached":
                    cached_count += 1
            else:
                fail_count += 1
                failed_paths.add(rel)
            if idx % 100 == 0 or idx == len(tasks):
                print(f"      进度 {idx}/{len(tasks)} (成功 {ok_count}, 缓存 {cached_count}, 失败 {fail_count})")

    # 清理 manifest 中下载失败的字段（例如个别武器无 732 大图时回退到 icon）
    for sec in ("characters", "weapons", "echoes"):
        for item in manifest[sec].values():
            for k in list(item.keys()):
                if isinstance(item[k], str) and item[k] in failed_paths:
                    del item[k]

    ASSETS_DIR.mkdir(parents=True, exist_ok=True)
    manifest_path = ASSETS_DIR / "manifest.json"
    manifest_path.write_text(json.dumps(manifest, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(f"[4/4] 完成！清单已写入 {manifest_path}（总成功 {ok_count}，失败 {fail_count}）")


if __name__ == "__main__":
    main()
