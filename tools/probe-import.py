"""Black-box save isolation probe; only synthetic fixtures in a fresh temporary home."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

def legacy_pack(chart):
    kit=chart["pack"].copy()
    slots=kit["slots"]
    assert len(slots)==45 and all(v=={"kind":"Air","n":0,"wear":0} for v in slots[8::9])
    kit["slots"]=[v for i,v in enumerate(slots) if i%9<8]
    return kit

exe = Path(sys.argv[1]).resolve(strict=True)
assert sys.platform == "darwin" and exe.is_file()
# Keep a checkout called cairncurrent/ outside our synthetic data parent.
# The same guard as production must still reject any nested voyage tree.
with tempfile.TemporaryDirectory(prefix="voxel-probe-") as tmp:
    home = Path(tmp)
    parent = home / "Library/Application Support"
    old = parent/"Brinewake"
    root = parent/"Cairncurrent"
    source = old/"charts-v6"/"expedition.json"
    source.parent.mkdir(parents=True)
    source.write_bytes(Path("tests/fixtures/p6-expedition.json").read_bytes())
    wrong = old/"workshop.json"
    wrong.write_text('{"revision": 6, "name": "unrelated app sentinel"}')
    untouched = old/"not-a-chart.dat"
    untouched.write_bytes(bytes(range(256)))
    legacy = home/"archived-early.json"
    legacy.write_bytes(Path("tests/fixtures/p2-workshop.json").read_bytes())
    future = home/"future.json"
    data = json.loads(source.read_text())
    data["revision"]=99
    future.write_text(json.dumps(data))
    prior_game = parent/"Brinewake Voxel Playtest"
    for kind in ("expedition", "workshop"):
        prior_slot=prior_game/"charts-v15"/f"{kind}.json"
        prior_slot.parent.mkdir(parents=True,exist_ok=True)
        prior_slot.write_bytes(Path(f"tests/fixtures/p15-{kind}.json").read_bytes())
    # The former override must not choose the destination of a new import.
    env = dict(os.environ, HOME=tmp, BRINEWAKE_SAVES=str(old),
               BRINEWAKE_VOXEL_PARENT=str(prior_game))
    env.pop("CAIRNCURRENT_PARENT", None)

    def stamps(path):
        return {q.relative_to(path): (q.stat().st_mtime_ns, hashlib.sha256(q.read_bytes()).hexdigest()
                                      if q.is_file() else None) for q in path.rglob("*")}
    prior = stamps(old)
    former = stamps(prior_game)
    def attempt(wanted, path, slot, **overwrite):
        r = subprocess.run([exe,"--import-playtest",path,str(slot)],
                           capture_output=True,text=True,env={**env,**overwrite},timeout=15)
        assert wanted == (r.returncode==0), (r.returncode,r.stdout,r.stderr)
        assert stamps(old)==prior, "Old content or timestamp changed"
        assert stamps(prior_game)==former, "Pre-standalone playtest touched"
        print("PASS",path.name,slot, "copied" if wanted else "refused")

    for bad in [old, wrong, future, untouched]:
        attempt(False,bad,1)
    attempt(False,source,5)
    attempt(False,source,1,CAIRNCURRENT_PARENT=str(old))
    for reserved in (old,prior_game,parent/"Brinewake Voxel Playtest. "):
        attempt(False,source,1,CAIRNCURRENT_PARENT=str(reserved/"test-shelf"))
    alias=home/"an-alias"
    alias.symlink_to(prior_game,target_is_directory=True)
    attempt(False,source,1,CAIRNCURRENT_PARENT=str(alias/"not-yet-created"))
    assert not root.exists()
    attempt(True,source,1)
    path=root/"charts-v16/expedition.json"
    chart=json.loads(path.read_text())
    assert chart["revision"]==16 and not chart["creative"] and legacy_pack(chart)==data["pack"]
    preserved=stamps(root)
    attempt(False,source,1)
    attempt(False,path,2)
    assert preserved==stamps(root)
    attempt(True,legacy,3)
    earlier=json.loads((root/"shelf-03/charts-v16/early-workshop.json").read_text())
    assert earlier["revision"]==16 and earlier["creative"] and earlier["edition"]=="Early"
    assert legacy.read_bytes()==Path("tests/fixtures/p2-workshop.json").read_bytes()
    assert sorted(p.name for p in root.rglob("*.json"))==["early-workshop.json","expedition.json"]
    # Rehearse a seventh-playtest user opening this same app namespace.
    # No read outside our synthetic home. The current desk must not allow a
    # foreign chart to shadow an earlier file staged at the chosen slot.
    seven=root/"shelf-02/charts-v7"
    seven.mkdir(parents=True)
    for mode in ("expedition", "workshop"):
        (seven/(mode+".json")).write_bytes(Path(f"tests/fixtures/p7-{mode}.json").read_bytes())
    original=stamps(seven)
    snapshot=stamps(root)
    attempt(False,source,2)
    assert stamps(root)==snapshot
    for mode in ("expedition","workshop"):
        previous=seven/(mode+".json")
        attempt(False,previous,2)
        assert stamps(seven)==original
        attempt(True,previous,4)
        chart=json.loads((root/"shelf-04/charts-v16"/previous.name).read_text())
        old_chart=json.loads(previous.read_text())
        assert chart["revision"]==16 and chart["name"]
        for field in ("realm", "creative", "seed", "edition", "at", "carry", "bearings", "pack"):
            assert (legacy_pack(chart) if field=="pack" else chart[field])==old_chart[field],field
        assert stamps(seven)==original
        again=stamps(root)
        attempt(False,previous,4)
        assert stamps(root)==again
    print("P7 expedition and workshop: paid voyage, position, fractional carry, fixes, pack and file dates kept.")
    for mode in ("expedition","workshop"):
        eight=home/f"{mode}.json"
        data=Path(f"tests/fixtures/p8-{mode}.json").read_bytes()
        eight.write_bytes(data)
        attempt(True,eight,3)
        new=root/"shelf-03/charts-v16"/eight.name
        now=json.loads(new.read_bytes())
        then=json.loads(data)
        assert then["revision"]==8 and now["revision"]==16 and now.get("post") is None
        for field in ("name","seed","edition","creative","edits","at","carry","pack","recipe_pin","volume"):
            assert (legacy_pack(now) if field=="pack" else now[field])==then[field],field
        both=stamps(root)
        attempt(False,eight,3)
        assert stamps(root)==both and eight.read_bytes()==data
    print("P8 expedition and workshop: two hand-named coasts, seed, edits, kit, pinned recipe and audio retained.")
    for index,tag in enumerate(("expedition","wait"),1):
        nine=home/f"p9-{tag}.json"
        data=Path(f"tests/fixtures/p9-{tag}.json").read_bytes()
        nine.write_bytes(data)
        prior_stamp=nine.stat().st_mtime_ns
        branch=home/"two-skippers"
        attempt(True,nine,index,CAIRNCURRENT_PARENT=str(branch))
        desk=branch/"Cairncurrent"
        slot=desk if index==1 else desk/"shelf-02"
        now=json.loads((slot/"charts-v16/expedition.json").read_bytes())
        then=json.loads(data)
        assert then["revision"]==9 and now["revision"]==16
        for field in ("post","pack","edits","garden","at","name"):
            assert (legacy_pack(now) if field=="pack" else now[field])==then[field],field
        both=stamps(branch)
        attempt(False,nine,index,CAIRNCURRENT_PARENT=str(branch))
        assert stamps(branch)==both and nine.read_bytes()==data and nine.stat().st_mtime_ns==prior_stamp
    print("P9 expedition: mid-step loaded return and waiting empty sling, both immutable.")
    for index,tag in enumerate(("expedition","retracted","workshop"),1):
        ten=home/f"p10-{tag}.json"
        data=Path(f"tests/fixtures/p10-{tag}.json").read_bytes()
        ten.write_bytes(data)
        prior_stamp=ten.stat().st_mtime_ns
        branch=home/"two-spans"
        attempt(True,ten,index,CAIRNCURRENT_PARENT=str(branch))
        desk=branch/"Cairncurrent"
        slot=desk if index==1 else desk/f"shelf-{index:02}"
        filename="workshop.json" if tag=="workshop" else "expedition.json"
        now=json.loads((slot/"charts-v16"/filename).read_bytes())
        then=json.loads(data)
        assert then["revision"]==10 and now["revision"]==16 and not now.get("berth")
        assert len(now["joinery"])==(2 if index==1 else 0)
        for field in ("post","pack","edits","garden","at","name","joinery","clock","creative"):
            assert (legacy_pack(now) if field=="pack" else now[field])==then[field],field
        both=stamps(branch)
        attempt(False,ten,index,CAIRNCURRENT_PARENT=str(branch))
        assert stamps(branch)==both and ten.read_bytes()==data and ten.stat().st_mtime_ns==prior_stamp
    print("P10: paid spans, retracted timber and workshop retained. No berth added.")
    for index,tag in enumerate(("expedition","lost","workshop"),1):
        eleven=home/f"p11-{tag}.json"
        data=Path(f"tests/fixtures/p11-{tag}.json").read_bytes()
        eleven.write_bytes(data)
        prior_stamp=eleven.stat().st_mtime_ns
        branch=home/"before-the-rain"
        attempt(True,eleven,index,CAIRNCURRENT_PARENT=str(branch))
        desk=branch/"Cairncurrent"
        slot=desk if index==1 else desk/f"shelf-{index:02}"
        filename="workshop.json" if tag=="workshop" else "expedition.json"
        now=json.loads((slot/"charts-v16"/filename).read_bytes())
        then=json.loads(data)
        assert then["revision"]==11 and now["revision"]==16 and now["growth_clock"]==0
        for field in ("post","pack","edits","garden","at","name","joinery","clock","creative","health","berth","played"):
            assert (legacy_pack(now) if field=="pack" else now[field])==then[field],field
        both=stamps(branch)
        attempt(False,eleven,index,CAIRNCURRENT_PARENT=str(branch))
        assert stamps(branch)==both and eleven.read_bytes()==data and eleven.stat().st_mtime_ns==prior_stamp
    print("P11: marked shelter, unrecovered loss and workshop retained. No elapsed time added.")
    for index,tag in enumerate(("expedition","shutters","workshop"),1):
        twelve=home/f"p12-{tag}.json"
        data=Path(f"tests/fixtures/p12-{tag}.json").read_bytes()
        twelve.write_bytes(data)
        prior_stamp=twelve.stat().st_mtime_ns
        branch=home/"nine-wells"
        attempt(True,twelve,index,CAIRNCURRENT_PARENT=str(branch))
        desk=branch/"Cairncurrent"
        slot=desk if index==1 else desk/f"shelf-{index:02}"
        filename="workshop.json" if tag=="workshop" else "expedition.json"
        now=json.loads((slot/"charts-v16"/filename).read_bytes())
        then=json.loads(data)
        assert then["revision"]==12 and now["revision"]==16 and now["growth_clock"]==then["growth_clock"]
        for field in ("post","pack","edits","garden","at","name","joinery","clock","creative","health","berth","played"):
            assert (legacy_pack(now) if field=="pack" else now[field])==then[field],field
        both=stamps(branch)
        attempt(False,twelve,index,CAIRNCURRENT_PARENT=str(branch))
        assert stamps(branch)==both and twelve.read_bytes()==data and twelve.stat().st_mtime_ns==prior_stamp
    print("P12: two stages of the earned garden, all panes, all berries and a workbench kept.")
    thirteen=home/"expedition-13.json"
    data=Path("tests/fixtures/p13-expedition.json").read_bytes()
    thirteen.write_bytes(data)
    original=thirteen.stat().st_mtime_ns
    branch=home/"tideworks"
    attempt(True,thirteen,1,CAIRNCURRENT_PARENT=str(branch))
    current=branch/"Cairncurrent/charts-v16/expedition.json"
    before=json.loads(data)
    after=json.loads(current.read_bytes())
    assert before.pop("revision")==13 and after.pop("revision")==16
    for field in ("name","seed","edition","pack","wilds","edits","at","garden","berth","played"):
        assert before[field]==after[field],field
    snapshot=stamps(branch)
    attempt(False,thirteen,1,CAIRNCURRENT_PARENT=str(branch))
    assert stamps(branch)==snapshot and thirteen.read_bytes()==data and thirteen.stat().st_mtime_ns==original
    print("P13: the mill journey, nine-slot belt, landmarks, wildlife and timer retained.")
    for key in ("expedition", "workshop"):
        data=Path(f"tests/fixtures/p14-{key}.json").read_bytes()
        src=home/f"{key}-14.json"
        src.write_bytes(data)
        prior_stamp=src.stat().st_mtime_ns
        branch=home/"before-the-outfitter"
        attempt(True,src,1,CAIRNCURRENT_PARENT=str(branch))
        current=branch/"Cairncurrent"/"charts-v16"/f"{key}.json"
        before=json.loads(data)
        after=json.loads(current.read_bytes())
        assert before.pop("revision")==14 and after.pop("revision")==16
        assert after.pop("format")=="cairncurrent/voyage"
        assert "currents" not in after and "gear" not in after["pack"]
        assert before==after, sorted(k for k in before.keys() | after.keys() if before.get(k)!=after.get(k))
        snapshot=stamps(branch)
        attempt(False,src,1,CAIRNCURRENT_PARENT=str(branch))
        assert stamps(branch)==snapshot and src.read_bytes()==data and src.stat().st_mtime_ns==prior_stamp
    print("P14: both play modes copied intact. No gear added or unsupported sand scanned.")
    # The user selected these exact two files, not a directory or account.
    for key in ("expedition", "workshop"):
        src=prior_game/"charts-v15"/f"{key}.json"
        original=json.loads(src.read_bytes())
        branch=home/"two-coasts"
        attempt(True,src,1,CAIRNCURRENT_PARENT=str(branch))
        dest=branch/"Cairncurrent"/"charts-v16"/src.name
        current=json.loads(dest.read_bytes())
        assert current.pop("format")=="cairncurrent/voyage"
        assert original.pop("revision")==15 and current.pop("revision")==16
        assert current==original, sorted(k for k in current.keys()|original.keys() if current.get(k)!=original.get(k))
        independent=stamps(branch)
        attempt(False,src,1,CAIRNCURRENT_PARENT=str(branch))
        attempt(False,dest,2,CAIRNCURRENT_PARENT=str(branch))
        assert stamps(branch)==independent
    print("P15: both roles exactly preserved after explicit copy with a new format marker.")
    print("Default namespace: PASS. Both old roots, sentinels, timestamps and bytes untouched.")
