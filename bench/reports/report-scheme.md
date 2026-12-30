# 外观方案（配色 + 样式覆盖）检查

## 结果：54 / 54 通过

| 检查项 | 结果 |
| --- | --- |
| 方案列表 | ✅ |
| 载入时的 data-theme（= theme.mode） | ✅ |
| T 键循环一圈 | ✅ |
| dark.bg | ✅ |
| dark.fg | ✅ |
| dark.accent | ✅ |
| dark.muted | ✅ |
| light.bg | ✅ |
| light.fg | ✅ |
| light.accent | ✅ |
| light.muted | ✅ |
| jbf-blue.bg | ✅ |
| jbf-blue.fg | ✅ |
| jbf-blue.accent | ✅ |
| jbf-blue.muted | ✅ |
| jbf-dark.bg | ✅ |
| jbf-dark.fg | ✅ |
| jbf-dark.accent | ✅ |
| jbf-dark.muted | ✅ |
| 科技蓝白：标题背景被覆盖成 none | ✅ |
| 科技蓝白：标题颜色 = 深蓝 | ✅ |
| 科技蓝白：卡片圆角 6px | ✅ |
| 科技蓝白：卡片去毛玻璃 | ✅ |
| 科技蓝白：正文字体含 Microsoft YaHei | ✅ |
| 暗色：标题仍是渐变 | ✅ |
| 无 theme.light 时仍输出亮色块 | ✅ |
| 亮色块含 base.light 的 4 色 | ✅ |
| 亮色的 6 变量都有来源（亮色块或 :root） | ✅ |
| 亮色的 --bg = base.light.bg | ✅ |
| dark：渐变铺在内层 span 上 | ✅ |
| dark：span 用 background-clip:text | ✅ |
| dark：span 文字填充透明（由渐变显色） | ✅ |
| dark：元素本身没有背景图（不是元素背景渐变） | ✅ |
| dark：元素本身背景色透明 | ✅ |
| jbf-blue：纯色标题，span 也没有渐变 | ✅ |
| jbf-blue：文字填充=纯色（非透明） | ✅ |
| deck 不写 h1-grad 时内置渐变类仍生效（span 规则存在） | ✅ |
| 纯色方案在 span 级压住内置渐变（jbf-blue 覆盖规则带 > .tx > span） | ✅ |
| 导出件嵌了 #theme-design 且含 4 套主题 | ✅ |
| dark: 设计原则 ≥3 条 | ✅ |
| dark: 配色原则 ≥3 条 + 图表 6 色 | ✅ |
| dark: 规范齐（画布/标题/正文/圆角/间距/禁用项） | ✅ |
| light: 设计原则 ≥3 条 | ✅ |
| light: 配色原则 ≥3 条 + 图表 6 色 | ✅ |
| light: 规范齐（画布/标题/正文/圆角/间距/禁用项） | ✅ |
| jbf-blue: 设计原则 ≥3 条 | ✅ |
| jbf-blue: 配色原则 ≥3 条 + 图表 6 色 | ✅ |
| jbf-blue: 规范齐（画布/标题/正文/圆角/间距/禁用项） | ✅ |
| jbf-dark: 设计原则 ≥3 条 | ✅ |
| jbf-dark: 配色原则 ≥3 条 + 图表 6 色 | ✅ |
| jbf-dark: 规范齐（画布/标题/正文/圆角/间距/禁用项） | ✅ |
| 各套约束确实不同（只有 jbf-blue 是纯色标题；蓝白无投影） | ✅ |
| light 的首页/尾页主标题也是渐变 | ✅ |
| jbf-blue 的首页/尾页主标题仍是纯色 | ✅ |
