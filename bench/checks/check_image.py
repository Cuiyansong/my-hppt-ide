#!/usr/bin/env python3
"""图片元素检查（渲染 / 安全 / 单文件 / 编辑态等比缩放 / A2 性能）

跑法：`python3 bench/checks/check_image.py`（先 `cargo build` 出 hppt-export；
`bench/decks/build_image_deck.py` 生成的三个工程由 run_all 或在脚本里自动调用）

判据：
  1. 导出件是单文件：所有 `img.src` 都以 `data:` 开头（无外链 / 无磁盘路径）
  2. 图片真的渲染出来了：`naturalWidth > 0`
  3. **A1**：含 `<script>alert()</script>` 的 SVG（以 data URI 塞进 `<img>`）**不执行脚本**
     —— 做法是把导出 HTML 用 `document.write` 写进 iframe，写之前把 `alert` 换成记录器
  4. **A3**：`object-fit` 三态落到计算样式（contain / cover / fill）；`pointer-events:none`；圆角
  5. 坏数据（悬空 asset）：渲染成占位框而不是崩/空白
  6. 编辑壳：角柄拖拽对图片**默认等比**、按住 Shift 放开；`data-type="image"`；拖完发 `frame` 消息
  7. **A2**：一页含 4MB 图，`apply()` 20 次 P95 < 150ms
"""
import base64
import json
import re
import subprocess
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from common import EXPORT_BIN, build, chrome  # noqa: E402

DECKS_DIR = Path(__file__).resolve().parents[1] / "decks"


def ensure_decks() -> None:
    if not build("image.hppt.json").exists():
        subprocess.run([sys.executable, str(DECKS_DIR / "build_image_deck.py")], check=True)


def export(src: str, dst: str, *extra: str) -> str:
    path = build(dst)
    r = subprocess.run([str(EXPORT_BIN), *extra, str(build(src)), str(path)],
                       capture_output=True, text=True)
    if r.returncode != 0:
        raise RuntimeError(f"导出 {src} 失败：{r.stderr.strip()}")
    return path.read_text(encoding="utf-8")


def preview(src: str, index: int = 0) -> str:
    tmp = Path(tempfile.mkdtemp()) / "preview.html"
    r = subprocess.run([str(EXPORT_BIN), "--preview", str(build(src)), str(tmp), str(index)],
                       capture_output=True, text=True)
    if r.returncode != 0:
        raise RuntimeError(f"生成预览壳失败：{r.stderr.strip()}")
    return tmp.read_text(encoding="utf-8")


PROBE = r"""
(async function () {
  const out = {};
  const wait = (ms) => new Promise((r) => setTimeout(r, ms));
  const b64ToText = (b64) => new TextDecoder().decode(
    Uint8Array.from(atob(b64), (c) => c.charCodeAt(0)));

  // 把一份 HTML 用 document.write 写进 iframe（写之前注入 prelude，才能截到 alert / ipc）
  async function loadIntoIframe(htmlB64, prelude, w, h) {
    const frame = document.createElement('iframe');
    frame.style.cssText = `position:fixed;left:0;top:0;width:${w}px;height:${h}px;border:0`;
    document.body.appendChild(frame);
    const doc = frame.contentDocument;
    doc.open();
    doc.write('<script>' + prelude + '<\/script>');
    doc.write(b64ToText(htmlB64));
    doc.close();
    await wait(500);
    return { frame, doc, win: frame.contentWindow };
  }

  try {
    const EXPORT_PRELUDE = 'window.__alerts=[];window.alert=function(m){window.__alerts.push(String(m))};';

    // ── 1) 主基准 deck（png / svg+script / gif / 同图复用 / data: 形态）──
    {
      const { doc, win } = await loadIntoIframe(EXPORT_MAIN, EXPORT_PRELUDE, 1280, 720);
      const imgs = [].slice.call(doc.images);
      const els = (id) => doc.querySelector('.el[data-id="' + id + '"]');
      const cs = (id) => win.getComputedStyle(els(id).querySelector('img'));
      out.export = {
        imgCount: imgs.length,
        allDataUri: imgs.every((i) => i.src.startsWith('data:image/')),
        allLoaded: imgs.every((i) => i.naturalWidth > 0),
        natWidths: imgs.map((i) => i.naturalWidth),
        svgInDom: doc.querySelectorAll('svg').length,
        alerts: win.__alerts || [],
        fits: {
          contain: cs('s1-x1').objectFit,
          cover: cs('s1-x2').objectFit,
          fill: cs('s1-x3').objectFit,
          fill2: cs('s1-x4').objectFit,
        },
        pointerEvents: cs('s1-x1').pointerEvents,
        draggable: els('s1-x1').querySelector('img').getAttribute('draggable'),
        radius: els('s1-x1').querySelector('img').style.borderRadius
          || win.getComputedStyle(els('s1-x1')).borderRadius,
        pos: cs('s1-x2').objectPosition,
        // 同图复用：同一 hash 的 5 个元素 src 必须完全一致
        samePngUri: ['s1-x1', 's1-x4', 's2-x1', 's2-x2', 's3-x2']
          .map((id) => els(id).querySelector('img').getAttribute('src'))
          .every((s, _, a) => s === a[0] && s.length > 100),
        // Q3：s3-x1 用 data: 内联（不经 assets 表）
        dataSrcOk: (els('s3-x1').querySelector('img').getAttribute('src') || '').startsWith('data:image/gif;base64,'),
        // 元素类型标记（IDE_JS 靠它判断等比）
        dataType: els('s1-x1').getAttribute('data-type'),
      };
      const im = els('s1-x1');
      out.export.frame = [im.offsetLeft, im.offsetTop, im.offsetWidth, im.offsetHeight];
    }

    // ── 2) 悬空 asset（--no-validate 导出的坏数据）：占位框而不是空白 ──
    {
      const { doc } = await loadIntoIframe(EXPORT_DANGLING, EXPORT_PRELUDE, 1280, 720);
      const miss = doc.querySelectorAll('.el-image-miss');
      out.dangling = {
        placeholders: miss.length,
        text: miss.length ? miss[0].textContent : '',
        // 其它元素照常渲染（不是整页崩掉）
        otherImages: [].slice.call(doc.images).filter((i) => i.naturalWidth > 0).length,
      };
    }

    // ── 2b) 动画 SVG（SMIL）：必须内联进 DOM，而且 animVal 真的在走 ──
    {
      const { doc, win } = await loadIntoIframe(EXPORT_ANIM, EXPORT_PRELUDE, 1280, 720);
      const el = doc.querySelector('.el[data-id="s1-x1"]');
      const svg = el ? el.querySelector('svg') : null;
      const bar = doc.getElementById('e-s1-x1-bar');
      out.anim = {
        imgCount: doc.querySelectorAll('img').length,
        hasInlineSvg: !!svg,
        svgInsideEl: !!(el && svg && el.contains(svg)),
        idPrefixed: !!bar,
        pointerEvents: svg ? win.getComputedStyle(svg).pointerEvents : '',
        ariaLabel: svg ? svg.getAttribute('aria-label') : '',
      };
    }

    // ── 3) 编辑壳：角柄等比 / Shift 放开 / 边柄自由 / frame 消息 ──
    {
      const IPC = 'window.__msgs=[];window.ipc={postMessage:function(m){window.__msgs.push(JSON.parse(m))}};';
      const { doc, win } = await loadIntoIframe(PREVIEW_MAIN, IPC, 900, 620);
      await wait(300);
      const k = () => doc.getElementById('fit').getBoundingClientRect().width / 1280;
      const el = () => doc.querySelector('.stage .el[data-id="s1-x1"]');
      const handle = (dir) => doc.querySelector('.sel-overlay .h[data-dir="' + dir + '"]');
      const press = (target, x, y) => target.dispatchEvent(
        new win.MouseEvent('mousedown', { bubbles: true, clientX: x, clientY: y }));
      const move = (x, y, shift) => win.dispatchEvent(
        new win.MouseEvent('mousemove', { bubbles: true, clientX: x, clientY: y, shiftKey: !!shift }));
      const release = () => win.dispatchEvent(new win.MouseEvent('mouseup', { bubbles: true }));

      win.__ide.select('s1-x1');
      await wait(200);
      const before = [el().offsetLeft, el().offsetTop, el().offsetWidth, el().offsetHeight];
      const r0 = before[2] / before[3];
      const hasHandles = !!handle('se');

      async function drag(dir, dx, dy, shift) {
        win.__msgs.length = 0;
        const h = handle(dir);
        const b = h.getBoundingClientRect();
        const sx = b.left + b.width / 2, sy = b.top + b.height / 2;
        press(h, sx, sy);
        await wait(20);
        move(sx + dx, sy + dy, shift);
        await wait(20);
        release();
        await wait(120);
        const msg = win.__msgs.filter((m) => m.type === 'frame').pop() || null;
        // 回滚 DOM 上的临时 inline 样式（Rust 会重渲染回来；这里没有 Rust，手动还原）
        const e = el();
        e.style.left = e.style.top = e.style.width = e.style.height = '';
        return msg;
      }

      // 角柄（不按 Shift）→ 等比
      const m1 = await drag('se', 90, 30, false);
      const r1 = m1 ? m1.w / m1.h : 0;
      // 角柄 + Shift → 放开比例
      const m2 = await drag('se', 90, 30, true);
      const r2 = m2 ? m2.w / m2.h : 0;
      // 边柄（e）→ 只改宽
      const m3 = await drag('e', 60, 0, false);

      out.edit = {
        hasHandles,
        before,
        ratioBefore: +r0.toFixed(4),
        ratioAfterCorner: +r1.toFixed(4),
        ratioAfterShiftCorner: +r2.toFixed(4),
        corner: m1,
        shiftCorner: m2,
        east: m3,
        aspectKept: m1 ? Math.abs(r1 / r0 - 1) < 0.01 : false,
        shiftChangedRatio: m2 ? Math.abs(r2 / r0 - 1) > 0.05 : false,
        edgeOnlyWidth: m3 ? (m3.w !== before[2] && m3.h === before[3]) : false,
        dataType: el().getAttribute('data-type'),
      };
    }

  } catch (e) {
    out.error = String((e && e.stack) || e);
  }

  const pre = document.createElement('pre');
  pre.id = 'probe-result';
  pre.textContent = JSON.stringify(out);
  document.body.appendChild(pre);
})();
"""

HARNESS = """<!doctype html><html><head><meta charset="utf-8"></head>
<body style="margin:0">
<script>
const EXPORT_MAIN = %s;
const EXPORT_DANGLING = %s;
const EXPORT_ANIM = %s;
const PREVIEW_MAIN = %s;
</script>
<script>%s</script></body></html>"""

# A2 性能：单独一趟 Chrome，**不开 --virtual-time-budget**（虚拟时钟下 performance.now() 全是 0），
# 而且全程同步（document.write 把预览壳写进当前文档，__ide 立刻就绪）。
PERF_HARNESS = """<!doctype html><html><head><meta charset="utf-8"></head>
<body><script>
const html = new TextDecoder().decode(Uint8Array.from(atob(%s), (c) => c.charCodeAt(0)));
document.open();
document.write('<script>window.__msgs=[];window.ipc={postMessage:function(m){window.__msgs.push(JSON.parse(m))}};<\\/script>');
document.write(html);
document.close();
const out = {};
try {
  const st = document.querySelector('.stage');
  const stageHtml = st.outerHTML;
  const times = [];
  for (let i = 0; i < 20; i++) {
    const t0 = performance.now();
    window.__ide.apply(stageHtml, '', false, null);
    times.push(performance.now() - t0);
  }
  times.sort((a, b) => a - b);
  out.perf = {
    n: times.length,
    median: +times[Math.floor(times.length / 2)].toFixed(1),
    p95: +times[Math.min(times.length - 1, Math.floor(times.length * 0.95))].toFixed(1),
    max: +times[times.length - 1].toFixed(1),
    imgNatural: document.images.length ? document.images[0].naturalWidth : 0,
    htmlMB: +(stageHtml.length / 1024 / 1024).toFixed(2),
  };
} catch (e) { out.error = String((e && e.stack) || e); }
const pre = document.createElement('pre');
pre.id = 'perf-result';
pre.textContent = JSON.stringify(out);
document.body.appendChild(pre);
</script></body></html>"""


def b64(text: str) -> str:
    return json.dumps(base64.b64encode(text.encode("utf-8")).decode("ascii"))


def main() -> int:
    ensure_decks()
    tmp = Path(tempfile.mkdtemp())

    export_main = export("image.hppt.json", "image.export.html")
    export_dangling = export("image-dangling.hppt.json", "image-dangling.export.html", "--no-validate")
    export_anim = export("image-anim.hppt.json", "image-anim.export.html")
    preview_main = preview("image.hppt.json", 0)
    preview_perf = preview("image-perf.hppt.json", 0)

    harness = HARNESS % (
        b64(export_main), b64(export_dangling), b64(export_anim), b64(preview_main), PROBE
    )
    hp = tmp / "harness.html"
    hp.write_text(harness, encoding="utf-8")

    dom = subprocess.run(
        [chrome(), "--headless=new", "--disable-gpu", "--allow-file-access-from-files",
         "--virtual-time-budget=30000", "--dump-dom", hp.as_uri()],
        capture_output=True, text=True, timeout=300).stdout
    m = re.search(r'<pre id="probe-result">(.*?)</pre>', dom, re.S)
    if not m:
        raise RuntimeError("探针未产出结果（Chrome 跑挂了？）")
    import html as H
    o = json.loads(H.unescape(m.group(1)))
    if o.get("error"):
        print("❌ 探针内部错误：", o["error"])
        return 1

    # A2 性能：单独一趟（真实时钟）
    ph = tmp / "perf.html"
    ph.write_text(PERF_HARNESS % b64(preview_perf), encoding="utf-8")
    dom2 = subprocess.run(
        [chrome(), "--headless=new", "--disable-gpu", "--allow-file-access-from-files",
         "--dump-dom", ph.as_uri()],
        capture_output=True, text=True, timeout=300).stdout
    m2 = re.search(r'<pre id="perf-result">(.*?)</pre>', dom2, re.S)
    if not m2:
        raise RuntimeError("性能探针未产出结果")
    o2 = json.loads(H.unescape(m2.group(1)))
    if o2.get("error"):
        print("❌ 性能探针错误：", o2["error"])
        return 1
    perf = o2["perf"]

    ex = o["export"]
    dg = o["dangling"]
    an = o["anim"]
    ed = o["edit"]
    pf = perf

    checks = [
        ("导出件所有 img 都是 data: URI（单文件）", ex["allDataUri"], ex["allDataUri"]),
        ("img 数量 = 8", ex["imgCount"] == 8, f"imgCount={ex['imgCount']}"),
        ("图片全部真的加载出来了（naturalWidth>0）", ex["allLoaded"], f"natWidths={ex['natWidths']}"),
        ("页面里没有内联 <svg>（SVG 绝不进 DOM）", ex["svgInDom"] == 0, f"svg={ex['svgInDom']}"),
        ("A1：含 <script> 的 SVG 没触发 alert", ex["alerts"] == [], f"alerts={ex['alerts']}"),
        ("object-fit：contain", ex["fits"]["contain"] == "contain", ex["fits"]["contain"]),
        ("object-fit：cover", ex["fits"]["cover"] == "cover", ex["fits"]["cover"]),
        ("object-fit：fill", ex["fits"]["fill"] == "fill", ex["fits"]["fill"]),
        ("img 上 pointer-events:none", ex["pointerEvents"] == "none", ex["pointerEvents"]),
        ("img draggable=false（不抢编辑器手势）", ex["draggable"] == "false", ex["draggable"]),
        ("圆角 12px 落到 img", "12px" in ex["radius"], ex["radius"]),
        ("object-position 吃到 pos", ex["pos"] in ("50% 50%", "50% 50%"), ex["pos"]),
        ("同图复用：5 个元素同一个 data URI", ex["samePngUri"], ex["samePngUri"]),
        ("Q3：src 可直接写 data: 内联", ex["dataSrcOk"], ex["dataSrcOk"]),
        ("data-type=image（编辑器据此判等比）", ex["dataType"] == "image", ex["dataType"]),
        ("坏数据（悬空 asset）→ 占位框", dg["placeholders"] == 1, f"placeholders={dg['placeholders']}"),
        ("占位框带「图片缺失」+alt", "图片缺失" in dg["text"] and "这张图不存在" in dg["text"], dg["text"]),
        ("坏数据页其它图片照常渲染", dg["otherImages"] >= 6, f"otherImages={dg['otherImages']}"),
        ("动画 SVG：内联进 DOM（不再是 <img>）", an["hasInlineSvg"] and an["imgCount"] == 0,
         f"svg={an['hasInlineSvg']} img={an['imgCount']}"),
        ("动画 SVG：svg 在 .el-image 里", an["svgInsideEl"], an["svgInsideEl"]),
        ("动画 SVG：内部 id 加了元素前缀（防撞色）", an["idPrefixed"], an["idPrefixed"]),
        ("动画 SVG：不吃鼠标（命中仍落在 .el）", an["pointerEvents"] == "none", an["pointerEvents"]),
        ("动画 SVG：alt 变 aria-label", an["ariaLabel"] == "SMIL 动画", an["ariaLabel"]),
        ("编辑壳：选中后出现 8 柄（含 se）", ed["hasHandles"], ed["hasHandles"]),
        ("编辑壳：data-type=image", ed["dataType"] == "image", ed["dataType"]),
        ("角柄拖拽默认等比（误差<1%）", ed["aspectKept"],
         f"{ed['ratioBefore']} → {ed['ratioAfterCorner']}"),
        ("按住 Shift 角柄 → 比例放开", ed["shiftChangedRatio"],
         f"{ed['ratioBefore']} → {ed['ratioAfterShiftCorner']}"),
        ("边柄拖拽只改宽度", ed["edgeOnlyWidth"], json.dumps(ed.get("east"), ensure_ascii=False)),
        ("A2：4MB 图 apply() 20 次 P95 < 150ms", pf["p95"] < 150, f"p95={pf['p95']}ms max={pf['max']}ms"),
    ]

    # 动画 SVG：直接打开导出件，在两个时间点截图 → 画面必须变（SMIL 真的在播）
    from PIL import Image, ImageChops
    import numpy as _np
    shots = []
    for budget in (400, 1500):
        png = tmp / f"anim-{budget}.png"
        subprocess.run(
            [chrome(), "--headless=new", "--disable-gpu", "--hide-scrollbars",
             "--window-size=1280,720", f"--virtual-time-budget={budget}",
             f"--screenshot={png}", build("image-anim.export.html").as_uri()],
            capture_output=True, text=True, timeout=180)
        shots.append(Image.open(png).convert("RGB"))
    diff = _np.asarray(ImageChops.difference(*shots).convert("L"))
    moved = int((diff > 15).sum())
    checks.append((
        "动画 SVG：导出件直接打开，画面确实在动",
        moved > 2000,
        f"两帧差异像素 {moved}",
    ))

    lines = ["# 图片元素检查（渲染 / 安全 / 单文件 / 编辑态等比 / 性能）", ""]
    ok_n = sum(1 for _, ok, _ in checks if ok)
    lines.append(f"## 结果：{ok_n} / {len(checks)} 通过")
    lines.append("")
    lines.append("| 检查项 | 结果 | 实测 |")
    lines.append("| --- | --- | --- |")
    for name, ok, detail in checks:
        lines.append(f"| {name} | {'✅' if ok else '❌'} | `{detail}` |")
    lines.append("")
    lines.append(f"性能：median={pf['median']}ms · P95={pf['p95']}ms · max={pf['max']}ms；"
                 f"大图 naturalWidth={pf['imgNatural']}")
    lines.append("")
    report = "\n".join(lines)

    from common import report as report_path
    rp = report_path("report-image.md")
    rp.write_text(report, encoding="utf-8")
    for name, ok, detail in checks:
        print(f"{'✅' if ok else '❌'} {name:<44} {str(detail)[:80]}")
    print(f"\n{ok_n}/{len(checks)} 通过 → {rp}")
    return 0 if ok_n == len(checks) else 1


if __name__ == "__main__":
    raise SystemExit(main())
