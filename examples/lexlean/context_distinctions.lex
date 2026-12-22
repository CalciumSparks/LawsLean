/- LexLean 0.1 原文重写示例：把本次核查的四个原法条规范先改写成形式化规范，再交给内核验证。
   lawCode/title/article 取自指定数据集；valid 起点按数据集 actionTime 填写，仅作形式化演示；
   status 字段含义未提供，不在示例中推断。原条文没有直接规定的主体/客体短语已尽量用原文列举内容表达。 -/

-- 一、《中华人民共和国担保法》第三十四条与第三十七条：两个不同的完整列举框架。
norm Guarantee_Art34_EnumFrame where
  lawCode := "MmM5MDlmZGQ2NzhiZjE3OTAxNjc4YmY1ZDg2ODAxYjM%3D"
  title := "中华人民共和国担保法"
  article := "第三十四条"
  scope := "全国"
  subject := "抵押人"
  action := "抵押"
  object := "第三十四条完整清单所列财产：(一)抵押人所有的房屋和其他地上定着物;(二)抵押人所有的机器、交通运输工具和其他财产;(三)抵押人依法有权处分的国有的土地使用权、房屋和其他地上定着物;(四)抵押人依法有权处分的国有的机器、交通运输工具和其他财产;(五)抵押人依法承包并经发包方同意抵押的荒山、荒沟、荒丘、荒滩等荒地的土地使用权;(六)依法可以抵押的其他财产"
  condition := "属于第三十四条引导句“下列财产可以抵押”所辖的完整列举清单"
  deontic := permitted
  valid := [1995-10-01, ∞)

norm Guarantee_Art37_EnumFrame where
  lawCode := "MmM5MDlmZGQ2NzhiZjE3OTAxNjc4YmY1ZDg2ODAxYjM%3D"
  title := "中华人民共和国担保法"
  article := "第三十七条"
  scope := "全国"
  subject := "抵押人"
  action := "抵押"
  object := "第三十七条完整清单所列财产：(一)土地所有权;(二)耕地、宅基地、自留地、自留山等集体所有的土地使用权,但本法第三十四条第(五)项、第三十六条第三款规定的除外;(三)学校、幼儿园、医院等以公益为目的的事业单位、社会团体的教育设施、医疗卫生设施和其他社会公益设施;(四)所有权、使用权不明或者有争议的财产;(五)依法被查封、扣押、监管的财产;(六)依法不得抵押的其他财产"
  condition := "属于第三十七条引导句“下列财产不得抵押”所辖的完整列举清单"
  deontic := forbidden
  valid := [1995-10-01, ∞)

-- 二、民事诉讼法司法解释第四百二十六条：同一问题的两种再审事由分支。
norm CPL_Art426_Art200Grounds_Branch where
  lawCode := "NDAyODgxZTQ1ZmZiMGMxMDAxNWZmYjU3ZDViYTAzNTc%3D"
  title := "最高人民法院关于适用《中华人民共和国民事诉讼法》的解释"
  article := "第四百二十六条"
  scope := "全国"
  subject := "当事人"
  action := "提起上诉"
  object := "作出的再审判决、裁定"
  condition := "小额诉讼案件;当事人以民事诉讼法第二百条规定的事由向原审人民法院申请再审;申请再审事由成立"
  deontic := forbidden
  valid := [2015-02-04, ∞)

norm CPL_Art426_ImproperProcedure_Branch where
  lawCode := "NDAyODgxZTQ1ZmZiMGMxMDAxNWZmYjU3ZDViYTAzNTc%3D"
  title := "最高人民法院关于适用《中华人民共和国民事诉讼法》的解释"
  article := "第四百二十六条"
  scope := "全国"
  subject := "当事人"
  action := "提起上诉"
  object := "作出的再审判决、裁定"
  condition := "小额诉讼案件;当事人以不应按小额诉讼案件审理为由向原审人民法院申请再审;理由成立"
  deontic := permitted
  valid := [2015-02-04, ∞)

#check Guarantee_Art34_EnumFrame
#check Guarantee_Art37_EnumFrame
#check CPL_Art426_Art200Grounds_Branch
#check CPL_Art426_ImproperProcedure_Branch
#audit
