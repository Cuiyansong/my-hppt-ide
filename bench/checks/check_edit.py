#!/usr/bin/env python3
"""预览编辑层（window.__ide）行为检查：选中 / 拖拽 / 缩放后的拖拽 / 吸附

做法：用 `hppt-export --preview` 生成预览壳 → 注入 ipc 桩（把 postMessage 记到 window.__msgs）
→ 在 Chrome 里跑探针，读回消息与元素位置。

用法: python3 bench/checks/check_edit.py
"""
import json
import re
import subprocess
import tempfile
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from common import EXPORT_BIN, build, chrome  # noqa: E402

DECK = build("reference.hppt.json")
SLIDE = 3          # 第 4 页（content，3 张卡片）
STUB = "<script>window.__msgs=[];window.ipc={postMessage:function(m){window.__msgs.push(JSON.parse(m));}};</script>"

PROBE = r"""
(async function () {
  const out = {};
  try {
  const frame = document.createElement('iframe');
  frame.style.cssText = 'position:fixed;left:0;top:0;width:660px;height:560px;border:0';
  frame.src = TARGET;
  document.body.appendChild(frame);
  await new Promise((r) => { frame.onload = r; });
  await new Promise((r) => setTimeout(r, 400));
  const doc = frame.contentDocument;
  const win = frame.contentWindow;
  const wait = (ms) => new Promise((r) => setTimeout(r, ms));

  const k = () => doc.getElementById('fit').getBoundingClientRect().width / 1280;
  const CARD = 's4-s9';   // 中间那张卡片的底形状（451,384.9 378×78.3）
  const card = () => doc.querySelector('.stage .el[data-id="' + CARD + '"]');
  const inViewOf = (el) => {
    const r = el.getBoundingClientRect();
    return r.left >= -1 && r.top >= -1 && r.right <= win.innerWidth + 1 && r.bottom <= win.innerHeight + 1;
  };
  const press = (x, y) => doc.elementFromPoint(x, y)
    .dispatchEvent(new win.MouseEvent('mousedown', { bubbles: true, clientX: x, clientY: y }));
  const move = (x, y) => win.dispatchEvent(new win.MouseEvent('mousemove', { bubbles: true, clientX: x, clientY: y }));
  const release = (x, y) => win.dispatchEvent(new win.MouseEvent('mouseup', { bubbles: true, clientX: x, clientY: y }));

  async function dragOnce(dxScreen, dyScreen, label) {
    win.__ide.select(CARD);           // 选中 + 自动移进视野
    await wait(140);
    const c = card();
    const r = c.getBoundingClientRect();
    const cx = Math.min(Math.max(r.left + r.width / 2, 20), win.innerWidth - 20);
    const cy = Math.min(Math.max(r.top + r.height / 2, 20), win.innerHeight - 20);
    win.__msgs.length = 0;
    press(cx, cy);                    // 选中的是鼠标下的那个元素（可能是卡内文字）
    await wait(30);
    const selId = win.__ide.info().selected;
    const el = doc.querySelector('.stage .el[data-id="' + selId + '"]') || c;
    const visible = inViewOf(el);
    const before = [el.offsetLeft, el.offsetTop];
    move(cx + dxScreen, cy + dyScreen);
    const moved = [el.offsetLeft - before[0], el.offsetTop - before[1]];
    release(cx + dxScreen, cy + dyScreen);
    await wait(120);
    const frames = win.__msgs.filter((m) => m.type === 'frame');
    out[label] = {
      k: +k().toFixed(3), dragged: selId, visible, before, moved,
      expect: [Math.round(dxScreen / k()), Math.round(dyScreen / k())],
      frameMsg: frames.length ? frames[frames.length - 1] : null,
    };
  }

  // 1) 适应窗口（k≈0.51）
  await dragOnce(40, 20, 'fit');
  // 2) 100%
  win.__ide.setZoom(1);
  await wait(120);
  await dragOnce(60, 30, 'zoom100');
  // 3) 150%
  win.__ide.setZoom(1.5);
  await wait(120);
  await dragOnce(60, 30, 'zoom150');
  // 4) 回到适应窗口后还能拖
  win.__ide.setZoom(0);
  await wait(120);
  await dragOnce(40, 20, 'fitAgain');

  // 5) 放大后：滚轮能平移（元素屏幕位置随之改变）
  win.__ide.setZoom(1.5);
  await wait(150);
  win.__ide.select(CARD);
  await wait(120);
  const beforeWheel = card().getBoundingClientRect().top;
  win.dispatchEvent(new win.WheelEvent('wheel', { deltaY: 200, deltaX: 0, bubbles: true, cancelable: true }));
  await wait(80);
  out.wheelPan = { beforeTop: Math.round(beforeWheel), afterTop: Math.round(card().getBoundingClientRect().top) };

  // 6) 选中后保证在视野内（150% 下选中右边缘的卡片）
  win.__ide.select('s4-s12');
  await wait(150);
  const rr = doc.querySelector('.stage .el[data-id="s4-s12"]').getBoundingClientRect();
  out.ensureVisible = { inView: rr.left >= -1 && rr.right <= win.innerWidth + 1, rect: [Math.round(rr.left), Math.round(rr.right)], viewport: win.innerWidth };

  } catch (e) {
    out.__error = String(e && e.stack || e);
  }
  const pre = document.createElement('pre');
  pre.id = 'probe-result';
  pre.textContent = JSON.stringify(out);
  document.body.appendChild(pre);
})();
"""

HARNESS = """<!doctype html><html><head><meta charset="utf-8"></head>
<body style="margin:0"><script>const TARGET = %s;</script><script>%s</script></body></html>"""


def make_preview() -> Path:
    tmp = Path(tempfile.mkdtemp()) / "preview.html"
    r = subprocess.run([str(EXPORT_BIN), "--preview", str(DECK), str(tmp), str(SLIDE)],
                       capture_output=True, text=True)
    if r.returncode != 0:
        raise RuntimeError(r.stderr.strip())
    html = tmp.read_text(encoding="utf-8").replace("<head>", "<head>" + STUB, 1)
    tmp.write_text(html, encoding="utf-8")
    return tmp


def main() -> int:
    prev = make_preview()
    harness_html = HARNESS % (json.dumps(prev.as_uri()), PROBE)
    hp = prev.parent / "harness.html"
    hp.write_text(harness_html, encoding="utf-8")

    dom = subprocess.run(
        [chrome(), "--headless=new", "--disable-gpu", "--allow-file-access-from-files",
         "--virtual-time-budget=20000", "--dump-dom", hp.as_uri()],
        capture_output=True, text=True, timeout=180).stdout
    m = re.search(r'<pre id="probe-result">(.*?)</pre>', dom, re.S)
    if not m:
        raise RuntimeError("探针未产出结果")
    import html as H
    o = json.loads(H.unescape(m.group(1)))

    def check(label: str, key: str, ok_fn):
        d = o.get(key) or {}
        ok = ok_fn(d)
        print(f"{'✅' if ok else '❌'} {label:<26} {json.dumps(d, ensure_ascii=False)[:150]}")
        return ok

    results = []
    for key, name in [("fit", "适应窗口"), ("zoom100", "100%"), ("zoom150", "150%"), ("fitAgain", "回到适应窗口")]:
        results.append(check(
            f"{name} 拖拽位移",
            key,
            lambda d: d.get("visible") and abs(d["moved"][0] - d["expect"][0]) <= 8
                      and abs(d["moved"][1] - d["expect"][1]) <= 8 and d["frameMsg"] is not None,
        ))
    results.append(check("150% 滚轮平移", "wheelPan",
                         lambda d: d["afterTop"] != d["beforeTop"]))
    results.append(check("选中后自动移进视野", "ensureVisible",
                         lambda d: d["inView"]))

    print(f"\n{sum(results)}/{len(results)} 通过")
    return 0 if all(results) else 1


if __name__ == "__main__":
    raise SystemExit(main())
