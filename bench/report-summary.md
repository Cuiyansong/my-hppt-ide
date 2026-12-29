# 回归汇总（bench/run_all.py）

- 总耗时：89s · 步骤 23 · 失败 0

| 步骤 | 结果 | 耗时 | 摘要 |
| --- | --- | --- | --- |
| 生成 · extract_reference.py | ✅ | 0.1s |  |
| 生成 · build_bench_deck.py | ✅ | 0.0s |  |
| 生成 · build_reference_deck.py | ✅ | 0.0s |  |
| 生成 · build_steps_deck.py | ✅ | 0.0s |  |
| 生成 · build_s5_deck.py | ✅ | 0.0s |  |
| 构建 · hppt-export | ✅ | 0.8s |  |
| 单元测试 · cargo test | ✅ | 0.3s | test result: ok. 20 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s |
| 导出 · bench.hppt.json | ✅ | 0.2s |  |
| 导出 · reference.hppt.json | ✅ | 0.0s |  |
| 导出 · steps.hppt.json | ✅ | 0.0s |  |
| 导出 · s5.hppt.json | ✅ | 0.0s |  |
| 参考样例对照（结构/chrome/快捷键/自动播放/点击分区） | ✅ | 5.1s | 结果：26 / 26 项一致 |
| 步骤与过渡（S2） | ✅ | 3.2s | 结果：30 / 30 通过 |
| 自动播放（S3） | ✅ | 2.4s | 结果：20 / 20 通过 |
| 主题与防闪（S4） | ✅ | 1.1s | 结果：17 / 17 通过 |
| 交互控件 + 触摸 + 回退（S5） | ✅ | 0.7s | 结果：31 / 31 通过 |
| 逐页还原（25 页文本覆盖 + 像素差异） | ✅ | 52.6s | - 平均文本覆盖：**100.0%** |
| 预览编辑层（选中 / 拖拽 / 缩放后拖拽 / 平移） | ✅ | 0.7s |  |
| 导出留边（16:9 / 4:3 × 6 种视口） | ✅ | 9.6s | 结果：12 / 12 通过 |
| 导出目录面板滚动（25 / 60 页） | ✅ | 1.9s | 结果：16 / 16 通过 |
| chrome / 渐变与参考对齐 | ✅ | 8.3s | 结果：19 / 19 通过 |
| 目录页 goto 跳转落点 | ✅ | 0.7s | 结果：7 / 7 通过 |
| 外观方案（配色 + 样式覆盖） | ✅ | 0.7s | 结果：25 / 25 通过 |
