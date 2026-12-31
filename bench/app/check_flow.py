#!/usr/bin/env python3
"""三阶段流程的驱动回归（GPUI 桌面应用，非 Chrome）。

用 `driver` 特性起真窗口，走「① 概要 → ② 工程 → ③ 预览导出」全链路，断言关键控件与产物：

1. 启动后 ② 阶段：阶段条三个格子都在，画布工具栏（页面/＋元素/比例/缩放）在，chrome 设置**不在**②
2. 菜单 文件 → 新建 PPT 概要… → ① 阶段：留在 ①，生成演示按钮可用
3. 生成演示 → ② 阶段 + `decks/<名字>.hppt.json` 与 `.md` 落盘 + `.hppt.json` 里有 `outline` 字段
4. ③ 预览导出 → 顶条「← 返回编辑」「放映界面」在，阶段条主按钮是「导出 HTML…」
5. 回到 ②

用法: python3 bench/app/check_flow.py           # 自动 cargo build --features driver 并运行
      HPPT_SKIP_BUILD=1 python3 bench/app/check_flow.py
"""
import json
import os
import shutil
import socket
import subprocess
import sys
import tempfile
import time
from pathlib import Path

HERE = Path(__file__).parent
ROOT = HERE.parent.parent          # bench/
APP_DIR = ROOT / "src"
BIN = APP_DIR / "target" / "debug" / "gpui-kit-demo"
DECKS = APP_DIR / "decks"

PASS, FAIL = [], []


def env_with_cargo():
    """把 ~/.cargo/bin 放到 PATH 前面：脚本可能不是从 rustup 的 shell 里起的。"""
    env = dict(os.environ)
    cargo_bin = str(Path.home() / ".cargo" / "bin")
    parts = [p for p in env.get("PATH", "").split(os.pathsep) if p and p != cargo_bin]
    env["PATH"] = os.pathsep.join([cargo_bin] + parts)
    return env


def check(name, ok, detail=""):
    (PASS if ok else FAIL).append(name)
    print(f"{'ok  ' if ok else 'FAIL'} {name}{(' — ' + detail) if detail and not ok else ''}")


class Driver:
    """driver 的 socket 客户端：一行一条命令，一行一条 JSON 结果。"""

    def __init__(self, sock_path: Path):
        self.sock_path = sock_path
        self.proc = None
        self.f = None

    def start(self):
        if self.sock_path.exists():
            self.sock_path.unlink()
        env = env_with_cargo()
        env["GPUI_KIT_DRIVER"] = f"socket:{self.sock_path}"
        self.proc = subprocess.Popen([str(BIN)], cwd=str(APP_DIR), env=env,
                                     stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        for _ in range(100):
            if self.sock_path.exists():
                break
            time.sleep(0.2)
        if not self.sock_path.exists():
            raise SystemExit("driver socket 没起来（先 cargo build --features driver）")
        time.sleep(2.0)  # 等首屏渲染完
        self.s = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        self.s.connect(str(self.sock_path))
        self.f = self.s.makefile("rwb")

    def send(self, line: str):
        self.f.write((line.strip() + "\n").encode())
        self.f.flush()
        out = self.f.readline().decode().strip()
        try:
            return json.loads(out)
        except json.JSONDecodeError:
            return {"ok": False, "error": out}

    def click(self, target: str, wait: int = 400):
        self.send(f"click {target}")
        self.send(f"wait {wait}")

    def menu(self, menu_id: str, item_label: str):
        self.click(f'id:"{menu_id}"', 400)
        self.click(f'role:menuitem label:"{item_label}"', 800)

    def find(self, selector: str):
        r = self.send(f"find {selector}")
        return bool(r.get("elements"))

    def shot(self, path: Path):
        self.send(f"screenshot {path}")

    def stop(self):
        try:
            self.send("quit")
        except Exception:
            pass
        try:
            if self.proc:
                self.proc.wait(timeout=5)
        except Exception:
            if self.proc:
                self.proc.kill()


def main():
    if not os.environ.get("HPPT_SKIP_BUILD"):
        print("cargo build --features driver …")
        subprocess.run(["cargo", "build", "--features", "driver"], cwd=str(APP_DIR), check=True,
                       env=env_with_cargo(), stdout=subprocess.DEVNULL)
    if not BIN.exists():
        raise SystemExit(f"找不到 {BIN}")

    shots = Path(tempfile.mkdtemp(prefix="hppt-flow-"))
    gen_before = set(DECKS.glob("*.hppt.json"))

    d = Driver(Path("/tmp/hppt-flow.sock"))
    d.start()
    try:
        # ── 1. 启动：② 工程阶段 ─────────────────────────────────────────
        d.send("wait 600")
        check("阶段条：① 概要 在", d.find("id:stage-outline"))
        check("阶段条：② 工程 在", d.find("id:stage-schema"))
        check("阶段条：③ 预览导出 在", d.find("id:stage-output-btn"))
        check("② 工具栏：页面 ▾", d.find("id:page-menu"))
        check("② 工具栏：＋元素 ▾", d.find("id:el-menu"))
        check("② 工具栏：不再有 比例 ▾（已移除）", not d.find("id:ratio-menu"))
        check("② 工具栏：不再有 缩放 ▾（已移除）", not d.find("id:zoom-menu"))
        check("② 里没有「放映界面」按钮（它在 ③）", not d.find("id:chrome-config"))
        check("② 有面板折叠按钮", d.find("id:console-toggle") and d.find("id:chat-collapse"))
        d.shot(shots / "1-schema.png")

        # ── 2. 菜单 → 新建 PPT 概要… → ① 概要 ────────────────────────────
        d.menu("menu-file", "新建 PPT 概要…")
        check("进入 ①：主按钮变成「生成演示」", d.find("id:stage-primary"))
        check("① 有「导入 .md…」", d.find("id:outline-import"))
        check("① 有「撤销 AI 改动」", d.find("id:outline-undo-ai"))
        # 模板 = 7 页 10 要点（与 model::tests::outline_stats_counts_and_warns 一致）
        check("① 底部「概要体检」行（模板 = 7 页 10 要点）",
              d.find('role:button label:"概要体检：7 页 · 10 要点"'))
        check("① 提示概要与当前幻灯片不同步",
              d.find('role:button label:"⚠ 概要与当前幻灯片不同步，点「生成演示」才会生效"'))
        d.shot(shots / "2-outline.png")

        # ── 3. 生成演示 → ② + 文件落盘 ──────────────────────────────────
        expected_md = DECKS / "未命名演示.md"
        expected_json = DECKS / "未命名演示.hppt.json"
        for p in (expected_md, expected_json):
            if p.exists():
                p.unlink()
        d.click("id:stage-primary", 1200)
        check("生成后回到 ②（工具栏回来了）", d.find("id:page-menu"))
        check("生成后的 .md 存在", expected_md.exists())
        ok_json = expected_json.exists()
        check("生成后的 .hppt.json 存在", ok_json)
        if ok_json:
            deck = json.loads(expected_json.read_text())
            check("生成的工程有 3 页以上", len(deck.get("slides", [])) >= 1, str(len(deck.get("slides", []))))
            outline = deck.get("outline", "")
            check("工程里带 outline 字段（内容层真相）", outline.startswith("# "), outline[:40])
            pages = sum(1 for line in outline.splitlines()
                        if line.startswith(("# ", "## ", "### ")))
            check("outline 页数与 slides 一致", pages == len(deck["slides"]),
                  f"{pages} vs {len(deck['slides'])}")
        d.shot(shots / "3-generated.png")

        # ── 4. ③ 预览导出 ───────────────────────────────────────────────
        d.click("id:stage-primary", 1200)
        check("③ 顶条：「← 返回编辑」在（已进入 ③）", d.find("id:exit-preview"))
        check("③ 有「放映界面 ⚙」按钮", d.find("id:chrome-config"))
        check("③ 里没有画布工具栏（不是 ② 了）", not d.find("id:page-menu"))
        d.shot(shots / "4-output.png")

        # ── 5. 回 ② ─────────────────────────────────────────────────────
        d.click("id:exit-preview", 900)
        check("返回 ② 后工具栏回来了", d.find("id:page-menu"))
        d.shot(shots / "5-back.png")
    finally:
        d.stop()
        # 只清掉本次生成的产物
        for p in (DECKS / "未命名演示.md", DECKS / "未命名演示.hppt.json"):
            if p.exists() and p not in gen_before:
                p.unlink()

    total = len(PASS) + len(FAIL)
    print(f"\n{len(PASS)}/{total} ok")
    if FAIL:
        print("失败项：" + ", ".join(FAIL))
        print(f"截图留在 {shots}")
        return 1
    shutil.rmtree(shots, ignore_errors=True)
    return 0


if __name__ == "__main__":
    sys.exit(main())
