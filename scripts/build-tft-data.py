#!/usr/bin/env python3
"""
Builds crates/tft-core/data/tft_vi_set19.json by merging:
1. Riot DataDragon vi_VN (champions, items, traits, augments)
2. TFTAcademy set=19 (meta comps, item builds, augment tiers)
3. Tactics.tools (Set 19 recipes, Team Planner codes, champion unlocks,
   champion traits & trait breakpoints)
"""
import gzip
import json
import os
import re
import tempfile
import urllib.request

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT_PATH = os.path.join(ROOT, "crates", "tft-core", "data", "tft_vi_set19.json")

TIER_RANK = {"S": 4, "A": 3, "B": 2, "C": 1}

UNLOCK_VI_MAP = {
    "da_akalikda19": "Đạt 12 tổng cấp sao K/DA (khi chưa mở khóa Akali True Damage)",
    "da_akali_truedamage19": "Tích 320 True Damage Bling (khi chưa mở khóa Akali K/DA)",
    "da_alistar19": "Lắp Giáp Lưới cho tướng vai trò Caster hoặc Marksman",
    "da_alune19": "4 tướng Heartsteel hoặc Phi Thường khác nhau",
    "da_aphelios19": "Alune hoặc Yone 2★",
    "da_ashe19": "1 tướng Beach Pop cầm 2 trang bị",
    "da_baronnashor19": "Đủ 5 thành viên nhóm Baron / Malzahar mạnh nhất gây 60.000 sát thương",
    "da_evelynn19": "3 tướng K/DA hoặc Ngoại Đạo khác nhau",
    "da_gwen19": "Fan Ionic Spark cổ vũ 250 lần",
    "da_janna19": "Nhận 25 vàng lợi tức khi ra sân Xayah",
    "da_jinx19": "3 trang bị trên 1 tướng Ionic Spark hoặc Hitmaker",
    "da_kayle19": "4 tướng Pentakill hoặc Tốc Kích khác nhau",
    "da_kobuko19": "Ziggs 2★ cầm 1 trang bị",
    "da_leesin19": "Gây 40 sát thương lên người chơi khi ra sân Xayah",
    "da_lulu19": "Tướng Hyperpop tung chiêu 10 lần khi kích hoạt hệ",
    "da_mordekaiser19": "Đạt 9 tổng cấp sao Pentakill",
    "da_pyke19": "Có từ 85 vàng trở lên cuối giao tranh",
    "da_rakan19": "Thắng 4 giao tranh liên tiếp ở Cấp 8+ / Thua 3 trận liên tiếp ở Cấp 8+",
    "da_samira19": "2 trang bị trên tướng Cổ Điển, Ngoại Đạo hoặc Xạ Thuật Sư",
    "da_seraphine19_indie": "Roll 4 lần trước vòng đi chợ Stage 2",
    "da_smeech19": "Kích hoạt từ 9 tộc/hệ không độc nhất trở lên",
    "da_sona19": "Tướng Collab được truyền cảm hứng 20 lần trong giao tranh",
    "da_taliyah19": "Có tướng ở mỗi bậc giá bắt đầu trong ô Beach Pop",
    "da_teemo19": "Thu thập 900 điểm Hype của Hyperpop",
    "da_thresh19": "Kẻ địch chịu Mê Hoặc bởi Cổ Điển đủ 275 giây",
    "da_tibbers19": "Annie 2★ cầm 1 trang bị",
    "da_tristana19": "Hạ gục 5 tướng khi kích hoạt Hyperpop",
    "da_vayne19": "Đạt 5 tổng cấp sao Rock hoặc Xạ Thuật Sư",
    "da_vladimir19": "Chỉ đặt duy nhất 1 tướng ở 2 hàng trên",
    "da_wukong19": "Đồng minh gây 25.000 sát thương khi ra sân Xayah",
    "da_yasuo19": "Đạt 6 tổng cấp sao True Damage hoặc Đồ Tể",
    "da_zac19": "5 tướng Beach Pop hoặc Dũng Sĩ khác nhau",
}


def fetch_text(url: str) -> str:
    req = urllib.request.Request(
        url,
        headers={
            "User-Agent": "tft-overlay-builder/0.1",
            "Accept-Encoding": "gzip",
        },
    )
    with urllib.request.urlopen(req, timeout=30) as resp:
        raw = resp.read()
        if resp.headers.get("Content-Encoding") == "gzip":
            raw = gzip.decompress(raw)
        return raw.decode("utf-8")


def fetch_json(url: str):
    return json.loads(fetch_text(url))


def humanize_api(api: str) -> str:
    s = api
    for p in ("DA_19_", "DA_Component_", "DA_Artifact_", "DA_", "TFT19_", "TFT_Item_"):
        if s.startswith(p):
            s = s[len(p):]
    if s.endswith("19"):
        s = s[:-2]
    return s.replace("_", " ").strip()


def fetch_tacticstools_metadata():
    s19_raw = fetch_text("https://ap.tft.tools/static/s19/data.js")
    s19 = json.loads(s19_raw.split("JSON.parse(`", 1)[1].rsplit("`)", 1)[0])
    planner_codes = {}
    unit_order = {}
    for idx, (api, info) in enumerate(s19.get("units", {}).items()):
        code = info.get("code", "")
        if code:
            planner_codes[api.lower()] = code
            unit_order[api.lower()] = idx

    unlocks = {}
    for api, info in s19.get("unlocks", {}).items():
        parts = info.get("parts") or []
        if parts:
            low = api.lower()
            hint = UNLOCK_VI_MAP.get(low, " / ".join(parts))
            level = info.get("lvl")
            unlocks[low] = f"Cấp {level} trở lên · {hint}" if level else hint

    tt_html = fetch_text("https://tactics.tools/team-compositions")
    unit_traits = {}
    trait_breakpoints = {}
    m_app = re.search(r'/_next/static/chunks/pages/_app-[^"]+\.js', tt_html)
    if m_app:
        app_js = fetch_text("https://tactics.tools" + m_app.group(0))
        start_u = app_js.find("units:{")
        end_u = app_js.find("},traits:{", start_u)
        if start_u != -1 and end_u != -1:
            u_block = app_js[start_u:end_u + 1]
            for m in re.finditer(
                r'([A-Za-z0-9_]+):\{tier:(\d+),(?:cost:\d+,)?traits:\[\[([^\]]*)\]\],sets:\[([^\]]+)\][^}]*\}',
                u_block,
            ):
                api, _, tr_raw, sets_raw = m.groups()
                if "190" in [x.strip() for x in sets_raw.split(",")]:
                    unit_traits[api.lower()] = re.findall(r'"([^"]+)"', tr_raw)

        start_t = end_u + 2 if end_u != -1 else -1
        if start_t != -1:
            m_end_t = re.search(r'\]\},[A-Za-z0-9_]+:', app_js[start_t:])
            t_slice = app_js[start_t:start_t + (m_end_t.start() + 2 if m_end_t else 120000)]
            for m in re.finditer(r'([A-Za-z0-9_]+):\[\{sets:\[([^\]]+)\],tiers:\[([0-9,]+)\]', t_slice):
                t_api, sets_raw, tiers_raw = m.groups()
                if "190" in [x.strip() for x in sets_raw.split(",")]:
                    trait_breakpoints[t_api] = [int(x) for x in tiers_raw.split(",") if x]

    return planner_codes, unit_order, unlocks, unit_traits, trait_breakpoints, s19["items"]


def ddragon_icon_url(patch: str, group: str, info: dict, fallback_id: str = "") -> str:
    img = info.get("image") if isinstance(info, dict) else None
    filename = ""
    if isinstance(img, dict):
        if group == "tft-champion":
            filename = (img.get("icon") or img.get("full") or "").strip()
        else:
            filename = (img.get("full") or img.get("icon") or "").strip()
    if not filename and fallback_id:
        filename = f"{fallback_id}.png"
    return f"https://ddragon.leagueoflegends.com/cdn/{patch}/img/{group}/{filename}" if filename else ""


def encode_team_planner_code(unit_apis, planner_codes, unit_order):
    seen = set()
    selected = []
    for api in unit_apis:
        low = api.lower()
        code = planner_codes.get(low)
        if code and low not in seen:
            seen.add(low)
            selected.append((unit_order.get(low, 999), code))
    selected.sort(key=lambda x: x[0])
    if len(selected) > 10 or not selected:
        return ""
    pad = "000" * (10 - len(selected))
    return "02" + "".join(c for _, c in selected) + pad + "TFTSet19"


def main():
    versions = fetch_json("https://ddragon.leagueoflegends.com/api/versions.json")
    cdn_version = versions[0]
    dd_base = f"https://ddragon.leagueoflegends.com/cdn/{cdn_version}/data/vi_VN"
    ddragon = [fetch_json(f"{dd_base}/tft-{name}.json") for name in ("champion", "item", "trait", "augments")]
    reported_versions = {source.get("version") for source in ddragon}
    if len(reported_versions) != 1 or not all(isinstance(v, str) and v.strip() for v in reported_versions):
        raise ValueError("Data Dragon sources have missing or different versions")
    patch = reported_versions.pop().strip()
    dd_champs, dd_items, dd_traits, dd_augs = [source["data"] for source in ddragon]

    ta_comps = fetch_json("https://tftacademy.com/api/tierlist/comps?set=19")["guides"]
    ta_augs_lists = fetch_json("https://tftacademy.com/api/tierlist/augments?set=19").get("augments_tierlists", [])
    planner_codes, unit_order, unlocks, unit_traits, trait_breakpoints, tactics_items = fetch_tacticstools_metadata()

    aug_tiers = {}
    for tl in ta_augs_lists:
        rarity = {1: "Bạc", 2: "Vàng", 3: "Kim Cương"}.get(tl.get("augmenttier"), "")
        stage = tl.get("stage", "")
        for tier_label, ids in (tl.get("tier") or {}).items():
            for api in ids:
                rec = aug_tiers.setdefault(api, {"best": tier_label, "rarity": rarity, "stages": {}})
                if TIER_RANK.get(tier_label, 0) > TIER_RANK.get(rec["best"], 0):
                    rec["best"] = tier_label
                if stage:
                    rec["stages"][stage] = tier_label

    base_comp_apis = {k for k in dd_items if k.startswith("DA_Component_")}
    # Tactics.tools recipe references use one-based item IDs.
    component_by_ref = {tactics_items[api]["id"] + 1: api for api in base_comp_apis}
    recipe_pairs = set()

    items_out = []
    item_name_by_api = {}
    for api, info in sorted(dd_items.items()):
        name = info.get("name", humanize_api(api)).strip()
        item_name_by_api[api] = name
        is_comp = api in base_comp_apis
        refs = tactics_items.get(api, {}).get("from", [])
        recipe = [component_by_ref[ref] for ref in refs] if len(refs) == 2 and all(
            ref in component_by_ref for ref in refs
        ) else []
        if recipe:
            pair = tuple(sorted(recipe))
            if pair in recipe_pairs:
                raise ValueError(f"Duplicate Set 19 recipe for {api}: {pair}")
            recipe_pairs.add(pair)
        if is_comp or len(recipe) == 2:
            items_out.append({
                "id": api,
                "name": name,
                "iconUrl": ddragon_icon_url(patch, "tft-item", info, api),
                "isComponent": is_comp,
                "recipe": recipe,
                "recipeNames": [dd_items[r]["name"].strip() for r in recipe if r in dd_items],
            })

    if len(base_comp_apis) != 10 or len(recipe_pairs) != 55:
        raise ValueError("Incomplete Set 19 recipes: expected 10 components and 55 combinations")

    trait_name_by_api = {
        api: info.get("name", humanize_api(api)).strip()
        for api, info in dd_traits.items()
    }

    traits_out = [
        {
            "id": api,
            "name": trait_name_by_api[api],
            "iconUrl": ddragon_icon_url(patch, "tft-trait", dd_traits[api], api),
            "breakpoints": trait_breakpoints.get(api, []),
        }
        for api in sorted(dd_traits.keys())
    ]

    champs_out = []
    champ_by_api = {}
    for api, info in sorted(dd_champs.items()):
        cost = int(info.get("cost") or info.get("tier") or 1)
        name = info.get("name", humanize_api(api)).strip()
        raw_traits = unit_traits.get(api.lower(), [])
        vi_traits = [trait_name_by_api.get(t, humanize_api(t)) for t in raw_traits]
        rec = {
            "id": api,
            "name": name,
            "cost": cost,
            "iconUrl": ddragon_icon_url(patch, "tft-champion", info, api),
            "traits": vi_traits,
            "teamCode": planner_codes.get(api.lower(), ""),
            "plannerOrder": unit_order.get(api.lower()),
            "unlockHint": unlocks.get(api.lower(), ""),
        }
        champs_out.append(rec)
        champ_by_api[api.lower()] = rec

    augs_name_map = {}
    augments_out = []
    seen_aug_ids = set()
    for api, info in sorted(dd_augs.items()):
        name = info.get("name", humanize_api(api)).strip()
        augs_name_map[api] = name
        if api in aug_tiers or ("18" not in api and "17" not in api and "16" not in api):
            t_info = aug_tiers.get(api)
            augments_out.append({
                "id": api,
                "name": name,
                "iconUrl": ddragon_icon_url(patch, "tft-augment", info, api),
                "description": (info.get("description") or "").strip(),
                "tier": t_info["best"] if t_info else None,
                "rarity": t_info["rarity"] if t_info else "",
                "stageTiers": t_info["stages"] if t_info else {},
            })
            seen_aug_ids.add(api)

    for api, t_info in sorted(aug_tiers.items()):
        if api not in seen_aug_ids:
            augments_out.append({
                "id": api,
                "name": humanize_api(api),
                "iconUrl": "",
                "description": "",
                "tier": t_info["best"],
                "rarity": t_info["rarity"],
                "stageTiers": t_info["stages"],
            })

    comps_out = []
    for g in ta_comps:
        def map_unit(u):
            api = u.get("apiName", "")
            c_info = champ_by_api.get(api.lower())
            u_name = c_info["name"] if c_info else humanize_api(api)
            u_cost = c_info["cost"] if c_info else 1
            u_items = [
                {
                    "id": i_api,
                    "name": item_name_by_api.get(i_api, humanize_api(i_api)),
                }
                for i_api in u.get("items", [])
            ]
            return {
                "apiName": api,
                "name": u_name,
                "cost": u_cost,
                "stars": int(u.get("stars") or 2),
                "boardIndex": u.get("boardIndex"),
                "items": u_items,
            }

        core_units = [map_unit(u) for u in g.get("finalComp", [])]
        early_units = [map_unit(u) for u in g.get("earlyComp", [])]
        augments = [
            augs_name_map.get(a.get("apiName", ""), humanize_api(a.get("apiName", "")))
            for a in g.get("augments", [])
            if not a.get("disabled", False)
        ]
        tips = [
            {"stage": t.get("stage", ""), "tip": t.get("tip", "")}
            for t in g.get("tips", [])
            if t.get("tip")
        ]
        team_planner_code = encode_team_planner_code(
            [u["apiName"] for u in core_units],
            planner_codes,
            unit_order,
        )

        comps_out.append({
            "slug": g.get("compSlug", ""),
            "title": g.get("title", ""),
            "tier": g.get("tier", "B"),
            "style": g.get("style", ""),
            "difficulty": g.get("difficulty", ""),
            "teamPlannerCode": team_planner_code,
            "stats": None,
            "coreUnits": core_units,
            "earlyUnits": early_units,
            "augments": list(dict.fromkeys(augments)),
            "tips": tips,
        })

    dataset = {
        "schemaVersion": 3,
        "patch": patch,
        "setNumber": 19,
        "locale": "vi_VN",
        "champions": champs_out,
        "items": items_out,
        "traits": traits_out,
        "augments": augments_out,
        "comps": comps_out,
    }
    os.makedirs(os.path.dirname(OUT_PATH), exist_ok=True)
    if not all(dataset[key] for key in ("champions", "items", "traits", "augments", "comps")):
        raise ValueError("Refusing to replace a complete dataset with missing sections")
    temp_path = None
    try:
        with tempfile.NamedTemporaryFile(mode="w", encoding="utf-8", dir=os.path.dirname(OUT_PATH), delete=False) as f:
            temp_path = f.name
            json.dump(dataset, f, ensure_ascii=False, indent=2)
            f.write("\n")
        os.replace(temp_path, OUT_PATH)
    finally:
        if temp_path and os.path.exists(temp_path):
            os.unlink(temp_path)

    with_traits = sum(1 for c in champs_out if c["traits"])
    with_codes = sum(1 for c in champs_out if c["teamCode"])
    with_unlocks = sum(1 for c in champs_out if c["unlockHint"])
    with_planner = sum(1 for c in comps_out if len(c["teamPlannerCode"]) == 40)
    print(
        f"Wrote {OUT_PATH}: patch={patch}, champs={len(champs_out)} "
        f"(traits={with_traits}, teamCodes={with_codes}, unlocks={with_unlocks}), "
        f"traits_bps={sum(1 for t in traits_out if t['breakpoints'])}, "
        f"comps={len(comps_out)} (plannerCodes={with_planner})"
    )


if __name__ == "__main__":
    main()
