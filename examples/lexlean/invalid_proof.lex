/- LexLean 0.1 反例：两条规范条件不同，显式定理声称冲突，内核必须拒绝。 -/

norm A_ConditionOne where
  lawCode := "DEMO-BAD-001"
  title := "示例规范"
  article := "第一条"
  scope := "全国"
  subject := "甲"
  action := "作为"
  object := "事项"
  condition := "条件一"
  deontic := required
  valid := [2024-01-01, ∞)

norm B_ConditionTwo where
  lawCode := "DEMO-BAD-002"
  title := "示例规范"
  article := "第二条"
  scope := "全国"
  subject := "甲"
  action := "作为"
  object := "事项"
  condition := "条件二"
  deontic := forbidden
  valid := [2024-01-01, ∞)

theorem FalseClaim : Conflict A_ConditionOne B_ConditionTwo := by deontic_conflict A_ConditionOne B_ConditionTwo
