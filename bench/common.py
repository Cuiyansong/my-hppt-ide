"""bench 脚本共用：Chrome 路径、参考样例路径、导出二进制。"""
import os
from pathlib import Path

HERE = Path(__file__).parent
ROOT = HERE.parent
FIXTURES = HERE / "fixtures"

CHROME_CANDIDATES = [
    "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
    "/Applications/Chromium.app/Contents/MacOS/Chromium",
    "/usr/bin/google-chrome",
    "/usr/bin/google-chrome-stable",
    "/usr/bin/chromium",
    "/usr/bin/chromium-browser",
]


def chrome() -> str:
    """Chrome 可执行文件（可用 CHROME 环境变量覆盖）"""
    env = os.environ.get("CHROME")
    if env:
        return env
    for c in CHROME_CANDIDATES:
        if Path(c).exists():
            return c
    raise SystemExit("找不到 Chrome，请设置环境变量 CHROME（如 CHROME=/usr/bin/google-chrome）")


def ref_html() -> Path:
    """参考样例 HTML（可用 HPPT_REF_HTML 覆盖；默认 chips 在 bench/fixtures/）"""
    env = os.environ.get("HPPT_REF_HTML")
    if env:
        return Path(env)
    for p in (FIXTURES / "reference-slide.html", Path("/tmp/ref-slide.html")):
        if p.exists():
            return p
    raise SystemExit("找不到参考样例：放一份到 bench/fixtures/reference-slide.html 或设置 HPPT_REF_HTML")


EXPORT_BIN = ROOT / "gpui-demo" / "target" / "debug" / "hppt-export"
