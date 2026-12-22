/- LexLean 0.1 合成示例：不同条件或仅在有效期边界相接的规范不构成形式化冲突。
   本文件是人为构造的语言示例，不是对真实法律条文的断言。 -/

norm A_SeasonDuty where
  lawCode := "DEMO-ENV-001"
  title := "示例环境管理规范"
  article := "第五条"
  scope := "示例市"
  subject := "排污单位"
  action := "提交"
  object := "年度排放报告"
  condition := "重点排污单位"
  deontic := required
  valid := [2024-01-01, 2024-06-01)

norm B_SeasonExemption where
  lawCode := "DEMO-ENV-002"
  title := "示例环境管理规范"
  article := "第六条"
  scope := "示例市"
  subject := "排污单位"
  action := "提交"
  object := "年度排放报告"
  condition := "重点排污单位"
  deontic := exempt
  valid := [2024-06-01, 2025-01-01)

norm C_SmallEmitterBan where
  lawCode := "DEMO-ENV-003"
  title := "示例环境管理规范"
  article := "第七条"
  scope := "示例市"
  subject := "排污单位"
  action := "提交"
  object := "年度排放报告"
  condition := "一般排污单位"
  deontic := forbidden
  valid := [2024-01-01, ∞)

#check A_SeasonDuty
#audit
