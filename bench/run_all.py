#!/usr/bin/env python3
"""一键回归（CI 入口）：重建基准 deck → 重新导出 → 跑 6 组检查 → 汇总

顺序很关键：**每次先重新导出，再比对** —— 以前踩过「导出的 HTML 是旧的、
对照结果假阳性」的坑（见 bench/README 的说明）。

用法:
  python3 bench/run_all.py              # 全跑
  python3 bench/run_all.py --list       # 只列步骤
  HPPT_SKIP_BUILD=1 python3 bench/run_all.py    # 跳过 cargo build（已构建过）
"""
import json
import os
import subprocess
import sys
import time
from pathlib import Path

from common import EXPORT_BIN, HERE, ROOT

# 生成器：reference.json → 各基准 deck
GENERATORS = [
    ("抽参考样例结构", "extract_reference.py"),
    ("生成 25 页基准 deck", "build_bench_deck.py"),
    ("生成逐页还原 deck", "build_reference_deck.py"),
    ("生成步骤基准 deck", "build_steps_deck.py"),
    ("生成交互基准 deck", "build_s5_deck.py"),
]

# 需要导出的 deck（脚本名 → 输出名）
EXPORTS = [
    ("bench.hppt.json", "bench.export.html"),
    ("reference.hppt.json", "reference.export.html"),
    ("steps.hppt.json", "steps.export.html"),
    ("s5.hppt.json", "s5.export.html"),
]

# 检查：脚本 → 报告文件 → 用于解析「N/M」的正则
CHECKS = [
    ("参考样例对照（结构/chrome/快捷键/自动播放/点击分区）", "compare.py", "report.md"),
    ("步骤与过渡（S2）", "check_steps.py", "report-steps.md"),
    ("自动播放（S3）", "check_autoplay.py", "report-autoplay.md"),
    ("主题与防闪（S4）", "check_theme.py", "report-theme.md"),
    ("交互控件 + 触摸 + 回退（S5）", "check_s5.py", "report-s5.md"),
    ("逐页还原（25 页文本覆盖 + 像素差异）", "compare_pages.py", "report-pages.md"),
    ("预览编辑层（选中 / 拖拽 / 缩放后拖拽 / 平移）", "check_edit.py", ""),
    ("导出留边（16:9 / 4:3 × 6 种视口）", "check_letterbox.py", "report-letterbox.md"),
    ("导出目录面板滚动（25 / 60 页）", "check_outline.py", "report-outline.md"),
    ("chrome / 渐变与参考对齐", "check_chrome.py", "report-chrome.md"),
    ("目录页 goto 跳转落点", "check_goto.py", "report-goto.md"),
    ("外观方案（配色 + 样式覆盖）", "check_scheme.py", "report-scheme.md"),
]


def run(cmd, cwd=None, env=None, timeout=1800):
    t0 = time.time()
    r = subprocess.run(cmd, cwd=cwd, env=env, capture_output=True, text=True, timeout=timeout)
    return r.returncode, (r.stdout or "") + (r.stderr or ""), time.time() - t0


def tail(text: str, n: int = 3) -> str:
    lines = [l for l in text.strip().splitlines() if l.strip()]
    return " / ".join(lines[-n:]) if lines else ""


def main() -> int:
    argv = sys.argv[1:]
    if "--list" in argv:
        print("生成器:")
        for name, script in GENERATORS:
            print(f"  {script:<26} {name}")
        print("检查:")
        for desc, script, report in CHECKS:
            print(f"  {script:<24} {desc} → {report}")
        return 0

    env = dict(os.environ)
    # 本机/CI 上 Homebrew 的 cargo 可能排在 rustup 前面（版本过旧会编译失败）
    cargo_bin = Path.home() / ".cargo" / "bin"
    if cargo_bin.exists():
        env["PATH"] = f"{cargo_bin}{os.pathsep}{env.get('PATH', '')}"
    t_start = time.time()
    results = []

    # ── 1. 生成 deck ──
    print("① 重建基准 deck")
    for desc, script in GENERATORS:
        code, out, dt = run([sys.executable, str(HERE / script)], cwd=HERE)
        ok = code == 0
        print(f"  {'✅' if ok else '❌'} {script:<26} {dt:5.1f}s  {tail(out, 1)[:70]}")
        results.append((f"生成 · {script}", ok, dt, tail(out, 1) if not ok else ""))
        if not ok:
            return finish(results, t_start)

    # ── 2. 构建导出器（只需要 hppt-export 这个 bin）──
    if not os.environ.get("HPPT_SKIP_BUILD"):
        print("② 构建导出器 cargo build --bin hppt-export")
        code, out, dt = run(["cargo", "build", "--bin", "hppt-export"], cwd=ROOT / "gpui-demo", env=env)
        ok = code == 0
        print(f"  {'✅' if ok else '❌'} cargo build                  {dt:5.1f}s  {tail(out, 1)[:70]}")
        results.append(("构建 · hppt-export", ok, dt, tail(out, 2) if not ok else ""))
        if not ok:
            return finish(results, t_start)
    else:
        print("② 跳过构建（HPPT_SKIP_BUILD=1）")

    # ── 2b. Rust 单元测试（不需要 Chrome，最快）──
    print("②ᵇ Rust 单元测试 cargo test")
    code, out, dt = run(["cargo", "test", "--bin", "hppt-export", "--quiet"],
                        cwd=ROOT / "gpui-demo", env=env)
    passed = "passed" in out
    ok = code == 0 and passed
    line = next((l for l in out.splitlines() if "test result" in l), tail(out, 1))
    print(f"  {'✅' if ok else '❌'} cargo test                   {dt:5.1f}s  {line.strip()[:70]}")
    results.append(("单元测试 · cargo test", ok, dt, line.strip()[:120] if not ok else line.strip()[:120]))
    if not ok:
        return finish(results, t_start)

    # ── 3. 重新导出全部基准 deck ──
    print("③ 重新导出基准 HTML（防止用旧产物比对）")
    for src, dst in EXPORTS:
        code, out, dt = run([str(EXPORT_BIN), str(HERE / src), str(HERE / dst)], env=env)
        ok = code == 0
        print(f"  {'✅' if ok else '❌'} {src:<22} → {dst:<24} {tail(out, 1)[:40]}")
        results.append((f"导出 · {src}", ok, dt, tail(out, 2) if not ok else ""))
        if not ok:
            return finish(results, t_start)

    # ── 4. 跑检查 ──
    print("④ 回归检查")
    for desc, script, report in CHECKS:
        code, out, dt = run([sys.executable, str(HERE / script)], cwd=HERE, env=env, timeout=1800)
        report_path = HERE / report
        summary = ""
        if report and report_path.exists():
            for line in report_path.read_text(encoding="utf-8").splitlines():
                if "## 结果" in line or "平均文本覆盖" in line:
                    summary += line.replace("#", "").strip() + " · "
        ok = code == 0
        print(f"  {'✅' if ok else '❌'} {script:<24} {dt:6.1f}s  {summary.strip(' ·')[:80]}")
        results.append((desc, ok, dt, (tail(out, 2) if not ok else summary.strip(" · "))))
    return finish(results, t_start)


def finish(results, t_start) -> int:
    failed = [r for r in results if not r[1]]
    total = time.time() - t_start

    lines = [
        "# 回归汇总（bench/run_all.py）\n",
        f"- 总耗时：{total:.0f}s · 步骤 {len(results)} · 失败 {len(failed)}\n",
        "| 步骤 | 结果 | 耗时 | 摘要 |",
        "| --- | --- | --- | --- |",
    ]
    for name, ok, dt, note in results:
        lines.append(f"| {name} | {'✅' if ok else '❌'} | {dt:.1f}s | {note or ''} |")
    if failed:
        lines.append("\n## 失败步骤\n")
        for name, _, _, note in failed:
            lines.append(f"- **{name}**：{note}")
    (HERE / "report-summary.md").write_text("\n".join(lines) + "\n", encoding="utf-8")

    print(f"\n{'✅ 全部通过' if not failed else f'❌ {len(failed)} 个步骤失败'} · {total:.0f}s → bench/report-summary.md")
    return 0 if not failed else 1


if __name__ == "__main__":
    raise SystemExit(main())
