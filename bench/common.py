"""bench 脚本共用：目录约定、Chrome 路径、参考样例路径、导出二进制。

目录约定（所有脚本都从这里取路径，不要在脚本里手写相对路径）：

  bench/
    common.py      这个文件
    run_all.py     唯一 CI 入口
    fixtures/      输入（参考样例 HTML）
    extract/       抽取脚本（fixtures → build/reference.json）
    decks/         生成器（build/reference.json → build/*.hppt.json）
    feature/       按 feature 归置的基准（feature/interaction/ 存 interact 的 deck + 导出，纳入 git）
    checks/        检查脚本（build/*.export.html → reports/report-*.md）
    app/           桌面应用流程回归（GPUI driver，手动跑）
    reports/       检查报告（纳入 git）
    build/         全部中间产物（忽略，每次 run_all 重建）
"""
import os
import sys
from pathlib import Path

HERE = Path(__file__).parent
ROOT = HERE.parent

FIXTURES = HERE / "fixtures"
EXTRACT_DIR = HERE / "extract"
DECKS_DIR = HERE / "decks"
CHECKS_DIR = HERE / "checks"
REPORTS_DIR = HERE / "reports"
BUILD_DIR = HERE / "build"
FEATURE_DIR = HERE / "feature"

# 子目录里的脚本共用：把 bench/ 放进 sys.path 后才能 `from common import ...`
if str(HERE) not in sys.path:
    sys.path.insert(0, str(HERE))


def build(*parts) -> Path:
    """build/ 下的路径（目录不存在时自动建）"""
    BUILD_DIR.mkdir(parents=True, exist_ok=True)
    return BUILD_DIR.joinpath(*parts)


def report(name: str) -> Path:
    """reports/ 下的路径（目录不存在时自动建）"""
    REPORTS_DIR.mkdir(parents=True, exist_ok=True)
    return REPORTS_DIR / name


def deck(name: str) -> Path:
    """build/ 下的 deck json 路径（生成器写、检查脚本读）"""
    return build(name)


def export_html(name: str) -> Path:
    """build/ 下的导出 HTML 路径"""
    return build(name)


def feature(*parts) -> Path:
    """feature/ 下的路径（按 feature 归置的基准，纳入 git）"""
    FEATURE_DIR.mkdir(parents=True, exist_ok=True)
    return FEATURE_DIR.joinpath(*parts)


def rel(p: Path) -> str:
    """相对仓库根的展示路径（写报告用）"""
    try:
        return str(Path(p).resolve().relative_to(ROOT))
    except ValueError:
        return str(p)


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
    """参考样例 HTML（可用 HPPT_REF_HTML 覆盖；默认在 bench/fixtures/）"""
    env = os.environ.get("HPPT_REF_HTML")
    if env:
        return Path(env)
    for p in (FIXTURES / "reference-slide.html", Path("/tmp/ref-slide.html")):
        if p.exists():
            return p
    raise SystemExit("找不到参考样例：放一份到 bench/fixtures/reference-slide.html 或设置 HPPT_REF_HTML")


EXPORT_BIN = ROOT / "src" / "target" / "debug" / "hppt-export"
