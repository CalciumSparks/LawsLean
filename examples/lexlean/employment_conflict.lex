/- LexLean 0.1 合成示例：演示同规范键、相反义务极性与重叠有效期的内核验证。
   本文件是人为构造的语言示例，不是对真实法律条文的断言。 -/

norm R1_RecordDuty where
  lawCode := "DEMO-LABOR-001"
  title := "示例劳动保障规范"
  article := "第十条"
  scope := "示例省"
  subject := "用人单位"
  action := "保存"
  object := "工资支付台账"
  condition := "劳动关系存续期间"
  deontic := required
  valid := [2024-01-01, 2024-12-31)

norm R2_RecordBan where
  lawCode := "DEMO-LABOR-002"
  title := "示例劳动保障规范"
  article := "第二十条"
  scope := "示例省"
  subject := "用人单位"
  action := "保存"
  object := "工资支付台账"
  condition := "劳动关系存续期间"
  deontic := forbidden
  valid := [2024-06-01, ∞)

-- 显式证明项由内核重新检查；省略本定理时 #audit 阶段也会自动构造证明项并检查。
theorem R1_conflicts_R2 : Conflict R1_RecordDuty R2_RecordBan := by deontic_conflict R1_RecordDuty R2_RecordBan
#check R1_RecordDuty
#audit
