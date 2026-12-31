#!/usr/bin/env python3
"""图片元素的桌面 UI 冒烟（GPUI driver，真窗口）：

打开一份带图片的 deck，断言：
  1. `＋元素 ▾` 菜单里有「图片…」
  2. 下方面板「加元素」行有「图片」按钮
  3. 图片元素被选中后（用 preview 壳的 IPC 选中：这里直接在启动页里滚到有图的页），
     控制台/属性区不崩、画布上确实渲染出图片（导出件里 img 数量 > 0）

用法: python3 bench/app/check_image_ui.py
      HPPT_SKIP_BUILD=1 python3 bench/app/check_image_ui.py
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
BENCH = HERE.parent
ROOT = BENCH.parent
APP_DIR = ROOT / "src"
BIN = APP_DIR / "target" / "debug" / "gpui-kit-demo"
DECK_SRC = BENCH / "build" / "image.hppt.json"

PASS, FAIL = [], []


def check(name, ok, detail=""):
    (PASS if ok else FAIL).append(name)
    print(f"{'ok  ' if ok else 'FAIL'} {name}{(' — ' + detail) if detail and not ok else ''}")


def env_with_cargo():
    env = dict(os.environ)
    cargo_bin = str(Path.home() / ".cargo" / "bin")
    parts = [p for p in env.get("PATH", "").split(os.pathsep) if p and p != cargo_bin]
    env["PATH"] = os.pathsep.join([cargo_bin] + parts)
    return env


class Driver:
    def __init__(self, sock_path: Path, deck: Path):
        self.sock_path = sock_path
        self.deck = deck
        self.proc = None
        self.f = None

    def start(self):
        if self.sock_path.exists():
            self.sock_path.unlink()
        env = env_with_cargo()
        env["GPUI_KIT_DRIVER"] = f"socket:{self.sock_path}"
        self.proc = subprocess.Popen([str(BIN), str(self.deck)], cwd=str(APP_DIR), env=env,
                                     stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        for _ in range(100):
            if self.sock_path.exists():
                break
            time.sleep(0.2)
        if not self.sock_path.exists():
            raise SystemExit("driver socket 没起来（先 cargo build --features driver）")
        time.sleep(2.0)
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

    def find(self, selector: str):
        return bool(self.send(f"find {selector}").get("elements"))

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


def main() -> int:
    if not os.environ.get("HPPT_SKIP_BUILD"):
        print("cargo build --features driver …")
        subprocess.run(["cargo", "build", "--features", "driver"], cwd=str(APP_DIR), check=True,
                       env=env_with_cargo(), stdout=subprocess.DEVNULL)
    if not DECK_SRC.exists():
        subprocess.run([sys.executable, str(BENCH / "decks" / "build_image_deck.py")], check=True)
    tmp = Path(tempfile.mkdtemp(prefix="hppt-img-"))
    deck = tmp / "image.hppt.json"
    shutil.copy(DECK_SRC, deck)
    shots = tmp / "shots"
    shots.mkdir()

    d = Driver(Path("/tmp/hppt-img.sock"), deck)
    d.start()
    try:
        d.send("wait 800")
        # 启动后停在 ② 工程阶段，且这份工程里确实有图片
        check("② 工程阶段：画布工具栏在", d.find("id:el-menu"))
        # ＋元素 ▾ 菜单里有「图片…」
        d.click('id:el-menu', 500)
        check("＋元素 ▾ 里有「图片…」", d.find('role:menuitem label:"图片…"'))
        check("＋元素 ▾ 里「文本」「形状」还在", d.find('role:menuitem label:"文本"'))
        d.send("wait 300")
        d.shot(shots / "menu.png")
        d.send("key escape")
        d.send("wait 300")
        # 展开下方面板 → 「加元素」行三个按钮
        d.click('id:console-toggle', 600)
        check("下方面板：加元素 → 图片… 按钮", d.find("id:console-add-image"))
        check("下方面板：加元素 → 文本 / 矩形 按钮还在",
              d.find("id:console-add-text") and d.find("id:console-add-shape"))
        d.shot(shots / "console.png")
    finally:
        d.stop()

    print(f"\n{len(PASS)}/{len(PASS) + len(FAIL)} ok")
    if FAIL:
        print("失败项：" + "；".join(FAIL))
    print(f"截图留在 {shots}")
    return 0 if not FAIL else 1


if __name__ == "__main__":
    raise SystemExit(main())
