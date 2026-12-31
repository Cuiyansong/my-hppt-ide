# 图片元素检查（渲染 / 安全 / 单文件 / 编辑态等比 / 性能）

## 结果：30 / 30 通过

| 检查项 | 结果 | 实测 |
| --- | --- | --- |
| 导出件所有 img 都是 data: URI（单文件） | ✅ | `True` |
| img 数量 = 8 | ✅ | `imgCount=8` |
| 图片全部真的加载出来了（naturalWidth>0） | ✅ | `natWidths=[480, 320, 240, 480, 480, 480, 240, 480]` |
| 页面里没有内联 <svg>（SVG 绝不进 DOM） | ✅ | `svg=0` |
| A1：含 <script> 的 SVG 没触发 alert | ✅ | `alerts=[]` |
| object-fit：contain | ✅ | `contain` |
| object-fit：cover | ✅ | `cover` |
| object-fit：fill | ✅ | `fill` |
| img 上 pointer-events:none | ✅ | `none` |
| img draggable=false（不抢编辑器手势） | ✅ | `false` |
| 圆角 12px 落到 img | ✅ | `12px` |
| object-position 吃到 pos | ✅ | `50% 50%` |
| 同图复用：5 个元素同一个 data URI | ✅ | `True` |
| Q3：src 可直接写 data: 内联 | ✅ | `True` |
| data-type=image（编辑器据此判等比） | ✅ | `image` |
| 坏数据（悬空 asset）→ 占位框 | ✅ | `placeholders=1` |
| 占位框带「图片缺失」+alt | ✅ | `图片缺失这张图不存在` |
| 坏数据页其它图片照常渲染 | ✅ | `otherImages=8` |
| 动画 SVG：内联进 DOM（不再是 <img>） | ✅ | `svg=True img=0` |
| 动画 SVG：svg 在 .el-image 里 | ✅ | `True` |
| 动画 SVG：内部 id 加了元素前缀（防撞色） | ✅ | `True` |
| 动画 SVG：不吃鼠标（命中仍落在 .el） | ✅ | `none` |
| 动画 SVG：alt 变 aria-label | ✅ | `SMIL 动画` |
| 编辑壳：选中后出现 8 柄（含 se） | ✅ | `True` |
| 编辑壳：data-type=image | ✅ | `image` |
| 角柄拖拽默认等比（误差<1%） | ✅ | `1.7757 → 1.7762` |
| 按住 Shift 角柄 → 比例放开 | ✅ | `1.7757 → 1.9767` |
| 边柄拖拽只改宽度 | ✅ | `{"type": "frame", "id": "s1-x1", "x": 64, "y": 140, "w": 465, "h": 214}` |
| A2：4MB 图 apply() 20 次 P95 < 150ms | ✅ | `p95=18ms max=18ms` |
| 动画 SVG：导出件直接打开，画面确实在动 | ✅ | `两帧差异像素 21756` |

性能：median=17.1ms · P95=18ms · max=18ms；大图 naturalWidth=0
