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

from common import CHECKS_DIR, DECKS_DIR, EXPORT_BIN, EXTRACT_DIR, HERE, REPORTS_DIR, ROOT

# 生成器（按顺序）：fixtures → build/reference.json → build/*.hppt.json
GENERATORS = [
    ("抽参考样例结构", EXTRACT_DIR / "extract_reference.py"),
    ("生成 25 页基准 deck", DECKS_DIR / "build_bench_deck.py"),
    ("生成逐页还原 deck", DECKS_DIR / "build_reference_deck.py"),
    ("生成步骤基准 deck", DECKS_DIR / "build_steps_deck.py"),
    ("生成交互基准 deck", DECKS_DIR / "build_s5_deck.py"),
    ("生成点击顺序 / hover deck", DECKS_DIR / "build_interact_deck.py"),
    ("生成图片基准 deck（png/svg/gif + 悬空版 + 性能版）", DECKS_DIR / "build_image_deck.py"),
]

# 需要导出的 deck：（deck json → 导出 HTML），路径相对 bench/
EXPORTS = [
    ("build/bench.hppt.json", "build/bench.export.html"),
    ("build/reference.hppt.json", "build/reference.export.html"),
    ("build/steps.hppt.json", "build/steps.export.html"),
    ("build/s5.hppt.json", "build/s5.export.html"),
    ("feature/interaction/interact.hppt.json", "feature/interaction/interact.export.html"),
    ("build/image.hppt.json", "build/image.export.html"),
    # 悬空 asset 的坏数据（过不了 validate）→ 用 --no-validate 渲染，验「占位框而不是崩」
    ("build/image-dangling.hppt.json", "build/image-dangling.export.html", ["--no-validate"]),
    ("build/image-perf.hppt.json", "build/image-perf.export.html"),
]

# 检查：脚本 → 报告文件（reports/ 下）
CHECKS = [
    ("参考样例对照（结构/chrome/快捷键/自动播放/点击分区）", "compare.py", "report.md"),
    ("步骤与过渡（S2）", "check_steps.py", "report-steps.md"),
    ("自动播放（S3）", "check_autoplay.py", "report-autoplay.md"),
    ("主题与防闪（S4）", "check_theme.py", "report-theme.md"),
    ("交互控件 + 触摸 + 回退（S5）", "check_s5.py", "report-s5.md"),
    ("点击顺序 + hover 效果", "check_interact.py", "report-interact.md"),
    ("逐页还原（25 页文本覆盖 + 像素差异）", "compare_pages.py", "report-pages.md"),
    ("预览编辑层（选中 / 拖拽 / 缩放后拖拽 / 平移）", "check_edit.py", ""),
    ("导出留边（16:9 / 4:3 × 6 种视口）", "check_letterbox.py", "report-letterbox.md"),
    ("导出目录面板滚动（25 / 60 页）", "check_outline.py", "report-outline.md"),
    ("动效（光源斜扫 / m-* 类 / 四条闸门）", "check_motion.py", "report-motion.md"),
    ("chrome / 渐变与参考对齐", "check_chrome.py", "report-chrome.md"),
    ("目录页 goto 跳转落点", "check_goto.py", "report-goto.md"),
    ("外观方案（配色 + 样式覆盖）", "check_scheme.py", "report-scheme.md"),
    ("图片元素（渲染 / 安全 / 单文件 / 等比缩放 / 性能）", "check_image.py", "report-image.md"),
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
            print(f"  {script.relative_to(HERE)!s:<40} {name}")
        print("检查:")
        for desc, script, report in CHECKS:
            print(f"  {'checks/' + script:<40} {desc} → reports/{report}")
        return 0

    env = dict(os.environ)
    # 本机/CI 上 Homebrew 的 cargo 可能排在 rustup 前面（版本过旧会编译失败）
    cargo_bin = Path.home() / ".cargo" / "bin"
    if cargo_bin.exists():
        env["PATH"] = f"{cargo_bin}{os.pathsep}{env.get('PATH', '')}"
    t_start = time.time()
    results = []

    # ── 1. 生成 deck ──
    print("① 重建基准 deck（bench/build/）")
    for desc, script in GENERATORS:
        code, out, dt = run([sys.executable, str(script)], cwd=HERE)
        ok = code == 0
        name = script.relative_to(HERE)
        print(f"  {'✅' if ok else '❌'} {name!s:<40} {dt:5.1f}s  {tail(out, 1)[:70]}")
        results.append((f"生成 · {name}", ok, dt, tail(out, 1) if not ok else ""))
        if not ok:
            return finish(results, t_start)

    # ── 2. 构建导出器（只需要 hppt-export 这个 bin）──
    if not os.environ.get("HPPT_SKIP_BUILD"):
        print("② 构建导出器 cargo build --bin hppt-export")
        code, out, dt = run(["cargo", "build", "--bin", "hppt-export"], cwd=ROOT / "src", env=env)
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
                        cwd=ROOT / "src", env=env)
    passed = "passed" in out
    ok = code == 0 and passed
    line = next((l for l in out.splitlines() if "test result" in l), tail(out, 1))
    print(f"  {'✅' if ok else '❌'} cargo test                   {dt:5.1f}s  {line.strip()[:70]}")
    results.append(("单元测试 · cargo test", ok, dt, line.strip()[:120] if not ok else line.strip()[:120]))
    if not ok:
        return finish(results, t_start)

    # ── 3. 重新导出全部基准 deck ──
    print("③ 重新导出基准 HTML（防止用旧产物比对）")
    print("  · 其余 deck → bench/build/，interact → bench/feature/interaction/")
    for item in EXPORTS:
        src, dst = item[0], item[1]
        extra = item[2] if len(item) > 2 else []
        code, out, dt = run([str(EXPORT_BIN), *extra, str(HERE / src), str(HERE / dst)], env=env)
        ok = code == 0
        print(f"  {'✅' if ok else '❌'} {src:<40} → {dst:<46} {tail(out, 1)[:30]}")
        results.append((f"导出 · {src}", ok, dt, tail(out, 2) if not ok else ""))
        if not ok:
            return finish(results, t_start)

    # ── 4. 跑检查 ──
    print("④ 回归检查")
    for desc, script, report in CHECKS:
        code, out, dt = run([sys.executable, str(CHECKS_DIR / script)], cwd=HERE, env=env, timeout=1800)
        report_path = REPORTS_DIR / report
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
    (REPORTS_DIR / "report-summary.md").write_text("\n".join(lines) + "\n", encoding="utf-8")

    print(f"\n{'✅ 全部通过' if not failed else f'❌ {len(failed)} 个步骤失败'} · {total:.0f}s → bench/reports/report-summary.md")
    return 0 if not failed else 1


if __name__ == "__main__":
    raise SystemExit(main())
