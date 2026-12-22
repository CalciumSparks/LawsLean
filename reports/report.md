# LawsLean 法律文本严谨性与冲突候选验证报告

- 工具: `LawsLean` v1.1.0（Rust `1.100.1 (stable-x86_64-pc-windows-gnu)`）
- 算法/模式: `contextual-frame-v2` / schema `1.1`
- 7-Zip: `7-Zip 26.06 (x64) : Copyright (c) 1999-2026 Igor Pavlov : 2026-11-06 [D:\Program Files\7-Zip\7z.exe]`
- 命令: `lawslean verify --input C:\Users\wenyu\Documents\Dev\LawsLean --out C:\Users\wenyu\Documents\Dev\LawsLean\reports --seven-zip D:\Program Files\7-Zip\7z.exe`
- 生成时间（Unix 秒）: 1797430369

## 结论

- **数据严谨性**: 未通过（FAIL）；硬错误 61 条，告警/待复核 5465 条，重复主键组 18 组（按全量表计）。
- **规范冲突**: 未发现已证实冲突（NONE_VERIFIED）；已形式化证实冲突 0 条，未排除文本候选 0 组，已排除旧版误报 2 组，规则/规范已提供: false。
- **退出码**: `1`（0=通过；1=严谨性失败或已有证实冲突；2=输入/工具/归档阻塞）。

口径说明：数据严谨性只覆盖归档可读性、字段/类型、主键唯一性、跨表实例匹配、元数据与文本一致性及编号检查，不是对法律内容合法性的终局判断。冲突候选只从先重写得到的完整规范帧（列举框架/条件分支/自包含句）生成；仅字面义务词相反但语境不同的旧版误报列入“已排除的语境差异”，不计入候选或已证实冲突。

## 输入清单

| 类别 | 文件 | 字节 | SHA-256 |
|---|---|---:|---|
| 宪法法律 | C:\Users\wenyu\Documents\Dev\LawsLean\宪法法律_1752762086817.rar_2026-12-16 19_35_20.zip | 41317 | `2633297C5CF2283DE1E590BCC430BE6869239FD2BA0BC554CFE4221701F99CF9` |
| 法律法规 | C:\Users\wenyu\Documents\Dev\LawsLean\法律法规_1752761773276.rar_2026-12-16 19_35_11.zip | 4421867 | `03163390E7B3B13DD43C1E8B09737C172AEC8B4B3BF234BAA7CBED98BF282F90` |
| 行政法规 | C:\Users\wenyu\Documents\Dev\LawsLean\行政法规_1752761874946.rar_2026-12-16 19_34_54.zip | 4132386 | `0B463A9C7F3AFB046E691D851DA6A45BFCCB4D8E0E7DE97C76574B576A75A785` |
| 监察法规 | C:\Users\wenyu\Documents\Dev\LawsLean\监察法规_1752761950968.rar_2026-12-16 19_34_40.zip | 80075 | `2C6C5EBFA15E6208F87C3217404BD64FE4282EFE347D597F5DE67750DEA86A14` |
| 司法解释 | C:\Users\wenyu\Documents\Dev\LawsLean\司法解释_1752762016220.rar_2026-12-16 19_34_48.zip | 2107095 | `3B08B9852E04B2605F56BB3E73D0B93D580343774B3BF4FFDFAD03794C9660EC` |
| 地方性法规 | C:\Users\wenyu\Documents\Dev\LawsLean\地方性法规_1752761506157.rar_2026-12-16 20_05_01.zip | 147963906 | `3D55DEF6D77282E767806B5161CDFD75715821B58CB7F991C2C725FCB143E142` |

## 判定口径摘要

- 硬错误码：`E_JSON`（JSON 不可解析）、`E_SCHEMA`（字段/类型/必填值）、`E_DUPLICATE_KEY`（同文件同一 lawCode 多个实例/文档段）、`E_COVERAGE`（两表实例缺失或多余）、`E_METADATA`（14 个共通非文本字段不一致）、`E_TEXT_MISMATCH`（去标题和标点/空白归一后仍不同）、`E_ID_SEQUENCE`（段内 inDocumentID 非从 0 连续）。
- 文本归一：字面量 `\\n` 解码为换行，移除结构标题行（第…编/章/节），先比较去标题文本，再比较去全部空白及中英文标点文本；仅第二级相等记 `W_PUNCT_NORMALIZED`。
- 告警/待复核：段落/文章号不连续、日期格式或非法日期、字段间时序异常、标点归一。`status`/`isDeleted`/时间字段语义未给定，只统计不推断法律效力。
- 形式化优先：先把拆分段落重写为规范帧（列举整框、分情形条件分支、自包含句），再仅对完整规范帧比较规范剩余文本与道义极性；候选必须规范键相同且极性属于 required↔forbidden、required↔exempt、permitted↔forbidden。
- 冲突第二轴：`VERIFIED_RULE_CONFLICT` 仅来自 `--rules` 规则包或 `--lex` LexLean 规范的内核证明；`CONFLICT_CANDIDATE` 只来自通过上下文校验的规范帧；旧版句级误报进入 `suppressedCandidates`，不参与冲突状态。

## 全量统计

| 类别 | 完整行 | 拆分段落行 | 有效完整 | 有效拆分 | 唯一码(全量/拆分) | 重复键组(全量/拆分) | 去标题一致 | 仅标点一致 | 文本不一致 | 拆分段 | 拆分多出段 | 缺失拆分实例 | 规范单元 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 宪法法律 | 7 | 619 | 7 | 619 | 7/7 | 0/0 | 0 | 7 | 0 | 7 | 0 | 0 | 187 |
| 法律法规 | 692 | 57496 | 692 | 57496 | 679/679 | 13/13 | 449 | 242 | 1 | 692 | 0 | 0 | 37399 |
| 行政法规 | 757 | 43315 | 757 | 43315 | 757/757 | 0/0 | 702 | 55 | 0 | 757 | 0 | 0 | 29661 |
| 监察法规 | 1 | 525 | 1 | 525 | 1/1 | 0/0 | 0 | 1 | 0 | 1 | 0 | 0 | 634 |
| 司法解释 | 796 | 20303 | 796 | 20303 | 796/796 | 0/0 | 479 | 295 | 22 | 796 | 0 | 0 | 14910 |
| 地方性法规 | 22776 | 1493338 | 22776 | 1493338 | 22771/22771 | 5/5 | 18423 | 4351 | 2 | 22776 | 0 | 0 | 1041771 |
| **合计** | 25029 | 1615596 | 25029 | 1615596 | 25011/25011 | 18/18 | 20053 | 4951 | 25 | 25029 | 0 | 0 | 1124562 |

说明：重复 `lawCode` 会在全量遍和拆分遍各记一组 `E_DUPLICATE_KEY`，故报告中该错误 finding 数通常为重复键组数的两倍；`duplicate_key_groups` 只按全量表计不重复。

规范帧构建器统计：扫描句 2707821；产出规范单元 1124562（列举框架 62133、分情形分支单元 241209、自包含单元 821220）；上下文不完整未入索引 5080。

### 状态分布（仅原始值计数，不映射法律含义）

- `1`: 17166
- `3`: 107
- `5`: 4849
- `7`: 1217
- `9`: 1690

### 日期格式/时序待复核计数

非零填充日期（按字段聚合）:
- `createTime`: 17186
- `modifiedTime`: 7798
时序异常（逐条列于 findings）:
- `action_lt_publish`: 77
- `create_gt_publish`: 26
- `modified_gt_publish`: 20
- 非法日期: 1

## 硬错误明细

| # | 代码 | 类别 | 法规 / lawCode | 条/款 | 行号 | 说明 | 证据摘要 |
|---:|---|---|---|---|---:|---|---|
| 1 | `E_DUPLICATE_KEY` | 法律法规 | 中华人民共和国粮食安全保障法 / `ZmY4MDgxODE4YzNjZTBlZDAxOGNiNGZkMmNhOTJlYzQ%3D` |  /  | 223 | full_file 中 lawCode 出现 2 次（主键不唯一） | `{"canonical_identical":true,"lines":[223,283],"occurrence_count":2,"raw_char_lengths":[9685,9685],"table":"full_file"}` |
| 2 | `E_DUPLICATE_KEY` | 法律法规 | 中华人民共和国粮食安全保障法 / `ZmY4MDgxODE4YzNjZTBlZDAxOGNiNGZkMmNhOTJlYzQ%3D` |  /  | 18531 | split_paragraph 中 lawCode 出现 2 个文档段（主键不唯一） | `{"canonical_identical_across_groups":"not_evaluated","group_count":2,"line_ranges":[[18531,18655],[23802,23926]],"table":"split_paragraph"}` |
| 3 | `E_DUPLICATE_KEY` | 法律法规 | 全国人民代表大会常务委员会关于授权澳门特别行政区对广东省珠海市拱北口岸东南侧相关陆地和海域实施管辖的决定 / `ZmY4MDgxODE4YzNjZTBlZDAxOGNiNjQ5ZDFjYjJlZTQ%3D` |  /  | 510 | full_file 中 lawCode 出现 2 次（主键不唯一） | `{"canonical_identical":true,"lines":[510,538],"occurrence_count":2,"raw_char_lengths":[531,531],"table":"full_file"}` |
| 4 | `E_DUPLICATE_KEY` | 法律法规 | 全国人民代表大会常务委员会关于授权澳门特别行政区对广东省珠海市拱北口岸东南侧相关陆地和海域实施管辖的决定 / `ZmY4MDgxODE4YzNjZTBlZDAxOGNiNjQ5ZDFjYjJlZTQ%3D` |  /  | 42175 | split_paragraph 中 lawCode 出现 2 个文档段（主键不唯一） | `{"canonical_identical_across_groups":"not_evaluated","group_count":2,"line_ranges":[[42175,42179],[44372,44376]],"table":"split_paragraph"}` |
| 5 | `E_DUPLICATE_KEY` | 法律法规 | 全国人民代表大会常务委员会关于完善和加强备案审查制度的决定 / `ZmY4MDgxODE4YzNjZTBlZDAxOGNiNmMyZDZkZTJmNDY%3D` |  /  | 95 | full_file 中 lawCode 出现 2 次（主键不唯一） | `{"canonical_identical":true,"lines":[95,544],"occurrence_count":2,"raw_char_lengths":[4304,4304],"table":"full_file"}` |
| 6 | `E_DUPLICATE_KEY` | 法律法规 | 全国人民代表大会常务委员会关于完善和加强备案审查制度的决定 / `ZmY4MDgxODE4YzNjZTBlZDAxOGNiNmMyZDZkZTJmNDY%3D` |  /  | 6929 | split_paragraph 中 lawCode 出现 2 个文档段（主键不唯一） | `{"canonical_identical_across_groups":"not_evaluated","group_count":2,"line_ranges":[[6929,6957],[44783,44811]],"table":"split_paragraph"}` |
| 7 | `E_DUPLICATE_KEY` | 法律法规 | 全国人民代表大会常务委员会关于修改《中华人民共和国慈善法》的决定 / `ZmY4MDgxODE4YzNjZTBlZDAxOGNiNzA3ZDExMTJmNzE%3D` |  /  | 122 | full_file 中 lawCode 出现 2 次（主键不唯一） | `{"canonical_identical":true,"lines":[122,531],"occurrence_count":2,"raw_char_lengths":[6071,6071],"table":"full_file"}` |
| 8 | `E_DUPLICATE_KEY` | 法律法规 | 全国人民代表大会常务委员会关于修改《中华人民共和国慈善法》的决定 / `ZmY4MDgxODE4YzNjZTBlZDAxOGNiNzA3ZDExMTJmNzE%3D` |  /  | 8316 | split_paragraph 中 lawCode 出现 2 个文档段（主键不唯一） | `{"canonical_identical_across_groups":"not_evaluated","group_count":2,"line_ranges":[[8316,8366],[43798,43848]],"table":"split_paragraph"}` |
| 9 | `E_DUPLICATE_KEY` | 法律法规 | 中华人民共和国刑法修正案(十二) / `ZmY4MDgxODE4YzNjZTMxZjAxOGNiNmE2YmM0MTJmNTU%3D` |  /  | 305 | full_file 中 lawCode 出现 2 次（主键不唯一） | `{"canonical_identical":true,"lines":[305,691],"occurrence_count":2,"raw_char_lengths":[1665,1665],"table":"full_file"}` |
| 10 | `E_DUPLICATE_KEY` | 法律法规 | 中华人民共和国刑法修正案(十二) / `ZmY4MDgxODE4YzNjZTMxZjAxOGNiNmE2YmM0MTJmNTU%3D` |  /  | 25887 | split_paragraph 中 lawCode 出现 2 个文档段（主键不唯一） | `{"canonical_identical_across_groups":"not_evaluated","group_count":2,"line_ranges":[[25887,25896],[57469,57478]],"table":"split_paragraph"}` |
| 11 | `E_DUPLICATE_KEY` | 法律法规 | 中华人民共和国公司法 / `ZmY4MDgxODE4YzkxMDhlYjAxOGNiNjkyMmY3NTBjMDc%3D` |  /  | 249 | full_file 中 lawCode 出现 2 次（主键不唯一） | `{"canonical_identical":true,"lines":[249,381],"occurrence_count":2,"raw_char_lengths":[32527,32527],"table":"full_file"}` |
| 12 | `E_DUPLICATE_KEY` | 法律法规 | 中华人民共和国公司法 / `ZmY4MDgxODE4YzkxMDhlYjAxOGNiNjkyMmY3NTBjMDc%3D` |  /  | 21025 | split_paragraph 中 lawCode 出现 2 个文档段（主键不唯一） | `{"canonical_identical_across_groups":"not_evaluated","group_count":2,"line_ranges":[[21025,21517],[32297,32789]],"table":"split_paragraph"}` |
| 13 | `E_DUPLICATE_KEY` | 法律法规 | 中华人民共和国国境卫生检疫法 / `ZmY4MDgxODE4ZDZhNDYzOTAxOTA1ZjFkN2NhNzJkMmQ%3D` |  /  | 553 | full_file 中 lawCode 出现 2 次（主键不唯一） | `{"canonical_identical":true,"lines":[553,639],"occurrence_count":2,"raw_char_lengths":[6970,6970],"table":"full_file"}` |
| 14 | `E_DUPLICATE_KEY` | 法律法规 | 中华人民共和国国境卫生检疫法 / `ZmY4MDgxODE4ZDZhNDYzOTAxOTA1ZjFkN2NhNzJkMmQ%3D` |  /  | 45875 | split_paragraph 中 lawCode 出现 2 个文档段（主键不唯一） | `{"canonical_identical_across_groups":"not_evaluated","group_count":2,"line_ranges":[[45875,45965],[53451,53541]],"table":"split_paragraph"}` |
| 15 | `E_DUPLICATE_KEY` | 法律法规 | 全国人民代表大会常务委员会关于修改《中华人民共和国会计法》的决定 / `ZmY4MDgxODE4ZDZhNDYzOTAxOTA1ZjQyMDgwYzJkNjM%3D` |  /  | 457 | full_file 中 lawCode 出现 2 次（主键不唯一） | `{"canonical_identical":true,"lines":[457,674],"occurrence_count":2,"raw_char_lengths":[2540,2540],"table":"full_file"}` |
| 16 | `E_DUPLICATE_KEY` | 法律法规 | 全国人民代表大会常务委员会关于修改《中华人民共和国会计法》的决定 / `ZmY4MDgxODE4ZDZhNDYzOTAxOTA1ZjQyMDgwYzJkNjM%3D` |  /  | 38439 | split_paragraph 中 lawCode 出现 2 个文档段（主键不唯一） | `{"canonical_identical_across_groups":"not_evaluated","group_count":2,"line_ranges":[[38439,38462],[56078,56101]],"table":"split_paragraph"}` |
| 17 | `E_DUPLICATE_KEY` | 法律法规 | 全国人民代表大会常务委员会关于授权国务院在海南自由贸易港暂时调整适用《中华人民共和国食品安全法》有关规定的决定 / `ZmY4MDgxODE4ZjE5N2NmMDAxOTA1ZjU1ZjAwNjM2ODU%3D` |  /  | 391 | full_file 中 lawCode 出现 2 次（主键不唯一） | `{"canonical_identical":true,"lines":[391,676],"occurrence_count":2,"raw_char_lengths":[384,384],"table":"full_file"}` |
| 18 | `E_DUPLICATE_KEY` | 法律法规 | 全国人民代表大会常务委员会关于授权国务院在海南自由贸易港暂时调整适用《中华人民共和国食品安全法》有关规定的决定 / `ZmY4MDgxODE4ZjE5N2NmMDAxOTA1ZjU1ZjAwNjM2ODU%3D` |  /  | 33286 | split_paragraph 中 lawCode 出现 2 个文档段（主键不唯一） | `{"canonical_identical_across_groups":"not_evaluated","group_count":2,"line_ranges":[[33286,33288],[56436,56438]],"table":"split_paragraph"}` |
| 19 | `E_DUPLICATE_KEY` | 法律法规 | 全国人民代表大会常务委员会关于实施渐进式延迟法定退休年龄的决定 / `ZmY4MDgxODE5MWRiMTA0NDAxOTFlYjI2MTQzMjA5MDk%3D` |  /  | 49 | full_file 中 lawCode 出现 2 次（主键不唯一） | `{"canonical_identical":true,"lines":[49,615],"occurrence_count":2,"raw_char_lengths":[1565,1565],"table":"full_file"}` |
| 20 | `E_DUPLICATE_KEY` | 法律法规 | 全国人民代表大会常务委员会关于实施渐进式延迟法定退休年龄的决定 / `ZmY4MDgxODE5MWRiMTA0NDAxOTFlYjI2MTQzMjA5MDk%3D` |  /  | 4020 | split_paragraph 中 lawCode 出现 2 个文档段（主键不唯一） | `{"canonical_identical_across_groups":"not_evaluated","group_count":2,"line_ranges":[[4020,4036],[52150,52166]],"table":"split_paragraph"}` |
| 21 | `E_DUPLICATE_KEY` | 法律法规 | 全国人民代表大会常务委员会关于修改《中华人民共和国统计法》的决定 / `ZmY4MDgxODE5MWRiNTUyMjAxOTFlYWRiMWNkOTA4ZDY%3D` |  /  | 117 | full_file 中 lawCode 出现 2 次（主键不唯一） | `{"canonical_identical":true,"lines":[117,470],"occurrence_count":2,"raw_char_lengths":[2851,2851],"table":"full_file"}` |
| 22 | `E_DUPLICATE_KEY` | 法律法规 | 全国人民代表大会常务委员会关于修改《中华人民共和国统计法》的决定 / `ZmY4MDgxODE5MWRiNTUyMjAxOTFlYWRiMWNkOTA4ZDY%3D` |  /  | 8111 | split_paragraph 中 lawCode 出现 2 个文档段（主键不唯一） | `{"canonical_identical_across_groups":"not_evaluated","group_count":2,"line_ranges":[[8111,8138],[39956,39983]],"table":"split_paragraph"}` |
| 23 | `E_DUPLICATE_KEY` | 法律法规 | 全国人民代表大会常务委员会关于在中华人民共和国成立七十五周年之际授予国家勋章和国家荣誉称号的决定 / `ZmY4MDgxODE5MWRiNTUyMjAxOTFlYmIwMGI0OTA5MDE%3D` |  /  | 172 | full_file 中 lawCode 出现 2 次（主键不唯一） | `{"canonical_identical":true,"lines":[172,448],"occurrence_count":2,"raw_char_lengths":[536,536],"table":"full_file"}` |
| 24 | `E_DUPLICATE_KEY` | 法律法规 | 全国人民代表大会常务委员会关于在中华人民共和国成立七十五周年之际授予国家勋章和国家荣誉称号的决定 / `ZmY4MDgxODE5MWRiNTUyMjAxOTFlYmIwMGI0OTA5MDE%3D` |  /  | 12870 | split_paragraph 中 lawCode 出现 2 个文档段（主键不唯一） | `{"canonical_identical_across_groups":"not_evaluated","group_count":2,"line_ranges":[[12870,12874],[37816,37820]],"table":"split_paragraph"}` |
| 25 | `E_DUPLICATE_KEY` | 法律法规 | 中华人民共和国反洗钱法 / `ZmY4MDgxODE5MjdiMmQxYTAxOTMwYzg0YjFjOTZkOGI%3D` |  /  | 156 | full_file 中 lawCode 出现 2 次（主键不唯一） | `{"canonical_identical":false,"lines":[156,282],"occurrence_count":2,"raw_char_lengths":[11215,11217],"table":"full_file"}` |
| 26 | `E_DUPLICATE_KEY` | 法律法规 | 中华人民共和国反洗钱法 / `ZmY4MDgxODE5MjdiMmQxYTAxOTMwYzg0YjFjOTZkOGI%3D` |  /  | 11550 | split_paragraph 中 lawCode 出现 2 个文档段（主键不唯一） | `{"canonical_identical_across_groups":"not_evaluated","group_count":2,"line_ranges":[[11550,11669],[23682,23801]],"table":"split_paragraph"}` |
| 27 | `E_TEXT_MISMATCH` | 法律法规 | 中华人民共和国民族区域自治法 / `MmM5MDlmZGQ2NzhiZjE3OTAxNjc4YmY2MGQzZjAyNjc%3D` |  / 0 | 3026 | 全量与拆分文本在标点归一后仍在字符 0 处分歧 | `{"first_diff_char":0,"full_context":"序言中华人民共和国是全国各族人民共同缔造的统一的多民族国家民族区域自治是中国共产","full_line":39,"full_normalized_chars":8401,"full_raw_chars":9468,"occurrence":0,"split_context":"中华人民共和国是全国各族人民共同缔造的统一的多民族国家民族区域自治是中国共产党运","split_line_end":3163…` |
| 28 | `E_TEXT_MISMATCH` | 司法解释 | 最高人民法院关于审理军队、武警部队、政法机关移交、撤销企业和与党政机关脱钩企业相关纠纷案件若干问题的规定 / `NDAyODgxZTQ1ZmZiYmU0MTAxNWZmY2FhOTIxZDExZGE%3D` |  / 0 | 8380 | 全量与拆分文本在标点归一后仍在字符 108 处分歧 | `{"first_diff_char":108,"full_context":"国公司法中华人民共和国民事诉讼法中华人民共和国企业破产法试行的有关规定作如下规定一移交撤销脱钩企业债务纠纷的处理第一条军队武警部队政法机关和党政机关开办的企业以","full_line":332,"full_normalized_chars":1313,"full_raw_chars":1487,"occurrence":0,"split_context":"国公司法中华人民共和国民事诉讼法中华人民…` |
| 29 | `E_TEXT_MISMATCH` | 司法解释 | 最高人民法院关于行政诉讼证据若干问题的规定 / `NDAyODgxZTQ1ZmZiYmU0MTAxNWZmYzNlZDYwZTA3ZTA%3D` |  / 0 | 3133 | 全量与拆分文本在标点归一后仍在字符 63 处分歧 | `{"first_diff_char":63,"full_context":"华人民共和国行政诉讼法以下简称行政诉讼法等有关法律规定结合行政审判实际制定本规定一举证责任分配和举证期限第一条根据行政诉讼法第三十二条和第四十三条的规定被告对作","full_line":117,"full_normalized_chars":8454,"full_raw_chars":9829,"occurrence":0,"split_context":"华人民共和国行政诉讼法以下简称行政诉讼法等…` |
| 30 | `E_TEXT_MISMATCH` | 司法解释 | 最高人民法院关于审理证券市场因虚假陈述引发的民事赔偿案件的若干规定 / `NDAyODgxZTQ1ZmZiYmU0MTAxNWZmYzRlMTI5ZTA5NTQ%3D` |  / 0 | 9418 | 全量与拆分文本在标点归一后仍在字符 117 处分歧 | `{"first_diff_char":117,"full_context":"中华人民共和国民事诉讼法等法律法规的规定结合证券市场实际情况和审判实践制定本规定一一般规定第一条本规定所称证券市场因虚假陈述引发的民事赔偿案件以下简称虚假陈述证","full_line":392,"full_normalized_chars":4234,"full_raw_chars":4838,"occurrence":0,"split_context":"中华人民共和国民事诉讼法等法律法规的规定…` |
| 31 | `E_TEXT_MISMATCH` | 司法解释 | 最高人民法院关于审理与企业改制相关的民事纠纷案件若干问题的规定 / `NDAyODgxZTQ1ZmZiYmU0MTAxNWZmYzUwYmJjMTA5OWM%3D` |  / 0 | 16200 | 全量与拆分文本在标点归一后仍在字符 101 处分歧 | `{"first_diff_char":101,"full_context":"华人民共和国合同法中华人民共和国民事诉讼法等法律法规的规定结合审判实践制定本规定一案件受理第一条人民法院受理以下平等民事主体间在企业产权制度改造中发生的民事纠纷","full_line":699,"full_normalized_chars":3021,"full_raw_chars":3413,"occurrence":0,"split_context":"华人民共和国合同法中华人民共和国民事诉讼…` |
| 32 | `E_TEXT_MISMATCH` | 司法解释 | 最高人民法院关于审理企业破产案件指定管理人的规定 / `NDAyODgxZTQ1ZmZiYmU0MTAxNWZmYzc4N2RiMTBkYTQ%3D` |  / 0 | 16439 | 全量与拆分文本在标点归一后仍在字符 62 处分歧 | `{"first_diff_char":62,"full_context":"法顺利进行促进管理人制度的完善和发展根据中华人民共和国企业破产法的规定制定本规定一管理人名册的编制第一条人民法院审理企业破产案件应当指定管理人除企业破产法和本规","full_line":707,"full_normalized_chars":4770,"full_raw_chars":5452,"occurrence":0,"split_context":"法顺利进行促进管理人制度的完善和发展根据中…` |
| 33 | `E_TEXT_MISMATCH` | 司法解释 | 最高人民法院关于审理企业破产案件若干问题的规定 / `NDAyODgxZTQ1ZmZiYmU0MTAxNWZmYzdhYWJjODBkY2I%3D` |  / 0 | 19440 | 全量与拆分文本在标点归一后仍在字符 87 处分歧 | `{"first_diff_char":87,"full_context":"讼法规范对企业破产案件的审理结合人民法院审理企业破产案件的实际情况特制定以下规定一关于企业破产案件管辖第一条企业破产案件由债务人住所地人民法院管辖债务人住所地指","full_line":779,"full_normalized_chars":10798,"full_raw_chars":12475,"occurrence":0,"split_context":"讼法规范对企业破产案件的审理结合人民法…` |
| 34 | `E_TEXT_MISMATCH` | 司法解释 | 最高人民法院关于审理期货纠纷案件若干问题的规定 / `NDAyODgxZTQ1ZmZiYmU0MTAxNWZmYzdmMDkxYjBlMmQ%3D` |  / 0 | 16307 | 全量与拆分文本在标点归一后仍在字符 86 处分歧 | `{"first_diff_char":86,"full_context":"法等有关法律行政法规的规定结合审判实践经验对审理期货纠纷案件的若干问题制定本规定一一般规定第一条人民法院审理期货纠纷案件应当依法保护当事人的合法权益正确确定其应","full_line":704,"full_normalized_chars":5707,"full_raw_chars":6399,"occurrence":0,"split_context":"法等有关法律行政法规的规定结合审判实践经验…` |
| 35 | `E_TEXT_MISMATCH` | 司法解释 | 关于审理票据纠纷案件若干问题的规定 / `NDAyODgxZTQ1ZmZiYmU0MTAxNWZmYzg1OWNhNDBlOTg%3D` |  / 0 | 1660 | 全量与拆分文本在标点归一后仍在字符 102 处分歧 | `{"first_diff_char":102,"full_context":"法及其他有关法律的规定结合审判实践现对人民法院审理票据纠纷案件的若干问题规定如下一受理和管辖第一条因行使票据权利或者票据法上的非票据权利而引起的纠纷人民法院应当","full_line":44,"full_normalized_chars":6567,"full_raw_chars":7460,"occurrence":0,"split_context":"法及其他有关法律的规定结合审判实践现对人民…` |
| 36 | `E_TEXT_MISMATCH` | 司法解释 | 最高人民法院关于严格执行案件审理期限制度的若干规定 / `NDAyODgxZTQ2MDA1MjMwZDAxNjAwNTgzYmY4NjA0Y2E%3D` |  / 0 | 12912 | 全量与拆分文本在标点归一后仍在字符 70 处分歧 | `{"first_diff_char":70,"full_context":"和海事诉讼特别程序法的有关规定现就人民法院执行案件审理期限制度的有关问题规定如下一各类案件的审理执行期限第一条适用普通程序审理的第一审刑事公诉案件被告人被羁押的","full_line":554,"full_normalized_chars":3170,"full_raw_chars":3633,"occurrence":0,"split_context":"和海事诉讼特别程序法的有关规定现就人民法院…` |
| 37 | `E_TEXT_MISMATCH` | 司法解释 | 最高人民法院关于人民法院办理海峡两岸送达文书和调查取证司法互助案件的规定 / `NDAyODgxZTQ2MDA1MjMwZDAxNjAwNWI0ZmQyNDA3OTY%3D` |  / 0 | 1383 | 全量与拆分文本在标点归一后仍在字符 106 处分歧 | `{"first_diff_char":106,"full_context":"司法互助工作事项的顺利实施结合各级人民法院开展海峡两岸司法互助工作实践制定本规定一总则第一条人民法院依照协议办理海峡两岸民事刑事行政诉讼案件中的送达文书和调查取","full_line":37,"full_normalized_chars":5062,"full_raw_chars":5565,"occurrence":0,"split_context":"司法互助工作事项的顺利实施结合各级人民法院…` |
| 38 | `E_TEXT_MISMATCH` | 司法解释 | 最高人民法院关于民事诉讼证据的若干规定 / `NDAyODgxZTQ2MDAwZTI3OTAxNjAwMTRhYjI4ZjAxODE%3D` |  / 0 | 1772 | 全量与拆分文本在标点归一后仍在字符 90 处分歧 | `{"first_diff_char":90,"full_context":"民事诉讼法以下简称民事诉讼法等有关法律的规定结合民事审判经验和实际情况制定本规定一当事人举证第一条原告向人民法院起诉或者被告提出反诉应当附有符合起诉条件的相应的","full_line":47,"full_normalized_chars":8138,"full_raw_chars":9379,"occurrence":0,"split_context":"民事诉讼法以下简称民事诉讼法等有关法律的规定…` |
| 39 | `E_TEXT_MISMATCH` | 司法解释 | 最高人民法院关于适用简易程序审理民事案件的若干规定 / `NDAyODgxZTQ2MDAwZTI3OTAxNjAwMWI5NDE2NzA5ZmI%3D` |  / 0 | 3892 | 全量与拆分文本在标点归一后仍在字符 70 处分歧 | `{"first_diff_char":70,"full_context":"事案件根据中华人民共和国民事诉讼法的有关规定结合民事审判经验和实际情况制定本规定一适用范围第一条基层人民法院根据中华人民共和国民事诉讼法第一百四十二条规定审理简","full_line":158,"full_normalized_chars":3866,"full_raw_chars":4373,"occurrence":0,"split_context":"事案件根据中华人民共和国民事诉讼法的有关规…` |
| 40 | `E_TEXT_MISMATCH` | 司法解释 | 最高人民法院关于适用《中华人民共和国民法典》时间效力的若干规定 / `ZmY4MDgwODE3N2U3NTdhYzAxNzgwMDU2MWQ1NDFhYmI%3D` |  / 0 | 4049 | 全量与拆分文本在标点归一后仍在字符 61 处分歧 | `{"first_diff_char":61,"full_context":"典等法律规定就人民法院在审理民事纠纷案件中有关适用民法典时间效力问题作出如下规定一一般规定第一条民法典施行后的法律事实引起的民事纠纷案件适用民法典的规定民法典施","full_line":161,"full_normalized_chars":2387,"full_raw_chars":2647,"occurrence":0,"split_context":"典等法律规定就人民法院在审理民事纠纷案件中…` |
| 41 | `E_TEXT_MISMATCH` | 司法解释 | 最高人民法院关于证券纠纷代表人诉讼若干问题的规定 / `ZmY4MDgwODE3NzdkMDdjNTAxNzdjY2UyNWEyZDUzODY%3D` |  / 0 | 2077 | 全量与拆分文本在标点归一后仍在字符 118 处分歧 | `{"first_diff_char":118,"full_context":"国民事诉讼法中华人民共和国证券法等法律的规定结合证券市场实际和审判实践制定本规定一一般规定第一条本规定所指证券纠纷代表人诉讼包括因证券市场虚假陈述内幕交易操纵市","full_line":65,"full_normalized_chars":5225,"full_raw_chars":5910,"occurrence":0,"split_context":"国民事诉讼法中华人民共和国证券法等法律的规…` |
| 42 | `E_TEXT_MISMATCH` | 司法解释 | 最高人民法院关于民事诉讼证据的若干规定 / `ZmY4MDgwODE3NzdkMGM5NDAxNzdjY2QyOWQ4OTRkZWQ%3D` |  / 0 | 7319 | 全量与拆分文本在标点归一后仍在字符 90 处分歧 | `{"first_diff_char":90,"full_context":"民事诉讼法以下简称民事诉讼法等有关法律的规定结合民事审判经验和实际情况制定本规定一当事人举证第一条原告向人民法院起诉或者被告提出反诉应当提供符合起诉条件的相应的","full_line":276,"full_normalized_chars":11189,"full_raw_chars":12914,"occurrence":0,"split_context":"民事诉讼法以下简称民事诉讼法等有关法律…` |
| 43 | `E_TEXT_MISMATCH` | 司法解释 | 最高人民法院关于审理军队、武警部队、政法机关移交、撤销企业和与党政机关脱钩企业相关纠纷案件若干问题的规定 / `ZmY4MDgxODE3OTlkZjQwMDAxNzlhYmU1NTQ2ZTEwNmI%3D` |  / 0 | 19148 | 全量与拆分文本在标点归一后仍在字符 105 处分歧 | `{"first_diff_char":105,"full_context":"共和国公司法中华人民共和国民事诉讼法中华人民共和国企业破产法的有关规定作如下规定一移交撤销脱钩企业债务纠纷的处理第一条军队武警部队政法机关和党政机关开办的企业以","full_line":769,"full_normalized_chars":976,"full_raw_chars":1101,"occurrence":0,"split_context":"共和国公司法中华人民共和国民事诉讼法中华人…` |
| 44 | `E_TEXT_MISMATCH` | 司法解释 | 最高人民法院关于审理票据纠纷案件若干问题的规定 / `ZmY4MDgxODE3OTlkZjQwMDAxNzlhYmU3ZDkzZjEwODE%3D` |  / 0 | 7698 | 全量与拆分文本在标点归一后仍在字符 102 处分歧 | `{"first_diff_char":102,"full_context":"法及其他有关法律的规定结合审判实践现对人民法院审理票据纠纷案件的若干问题规定如下一受理和管辖第一条因行使票据权利或者票据法上的非票据权利而引起的纠纷人民法院应当","full_line":284,"full_normalized_chars":6528,"full_raw_chars":7411,"occurrence":0,"split_context":"法及其他有关法律的规定结合审判实践现对人…` |
| 45 | `E_TEXT_MISMATCH` | 司法解释 | 最高人民法院关于审理与企业改制相关的民事纠纷案件若干问题的规定 / `ZmY4MDgxODE3OTlkZjQwMDAxNzlhYzAxZDAxNjEwZjM%3D` |  / 0 | 13028 | 全量与拆分文本在标点归一后仍在字符 90 处分歧 | `{"first_diff_char":90,"full_context":"民所有制工业企业法中华人民共和国民事诉讼法等法律法规的规定结合审判实践制定本规定一案件受理第一条人民法院受理以下平等民事主体间在企业产权制度改造中发生的民事纠纷","full_line":563,"full_normalized_chars":2839,"full_raw_chars":3204,"occurrence":0,"split_context":"民所有制工业企业法中华人民共和国民事诉讼法…` |
| 46 | `E_TEXT_MISMATCH` | 司法解释 | 最高人民法院关于适用简易程序审理民事案件的若干规定 / `ZmY4MDgxODE3OTlkZjQwMDAxNzliMWFkMmM1OTFhZTQ%3D` |  / 0 | 13325 | 全量与拆分文本在标点归一后仍在字符 63 处分歧 | `{"first_diff_char":63,"full_context":"公正及时审理民事案件根据中华人民共和国民事诉讼法的有关规定结合审判实践制定本规定一适用范围第一条基层人民法院根据民事诉讼法第一百五十七条规定审理简单的民事案件适","full_line":577,"full_normalized_chars":3802,"full_raw_chars":4302,"occurrence":0,"split_context":"公正及时审理民事案件根据中华人民共和国民事…` |
| 47 | `E_TEXT_MISMATCH` | 司法解释 | 最高人民法院关于审理期货纠纷案件若干问题的规定 / `ZmY4MDgxODE3OTlkZjYxNDAxNzlhYmVkOWNlYjE5Nzc%3D` |  / 0 | 19210 | 全量与拆分文本在标点归一后仍在字符 75 处分歧 | `{"first_diff_char":75,"full_context":"法等有关法律行政法规的规定结合审判实践经验对审理期货纠纷案件的若干问题制定本规定一一般规定第一条人民法院审理期货纠纷案件应当依法保护当事人的合法权益正确确定其应","full_line":772,"full_normalized_chars":5717,"full_raw_chars":6397,"occurrence":0,"split_context":"法等有关法律行政法规的规定结合审判实践经验…` |
| 48 | `E_TEXT_MISMATCH` | 司法解释 | 最高人民法院关于审理证券市场虚假陈述侵权民事赔偿案件的若干规定 / `ZmY4MDgxODE4MWNkZDdhNzAxODFkMjkzMGZkMTIyNWE%3D` |  / 0 | 138 | 全量与拆分文本在标点归一后仍在字符 116 处分歧 | `{"first_diff_char":116,"full_context":"券法中华人民共和国公司法中华人民共和国民事诉讼法等法律规定结合审判实践制定本规定一一般规定第一条信息披露义务人在证券交易场所发行交易证券过程中实施虚假陈述引发的","full_line":8,"full_normalized_chars":6254,"full_raw_chars":7019,"occurrence":0,"split_context":"券法中华人民共和国公司法中华人民共和国民事诉…` |
| 49 | `E_TEXT_MISMATCH` | 司法解释 | 最高人民法院关于审理行政赔偿案件若干问题的规定 / `ZmY4MDgxODE4MWNkZDdhNzAxODFkN2VmZDkxMDQyMGE%3D` |  / 0 | 13452 | 全量与拆分文本在标点归一后仍在字符 125 处分歧 | `{"first_diff_char":125,"full_context":"华人民共和国国家赔偿法以下简称国家赔偿法等法律规定结合行政审判工作实际制定本规定一受案范围第一条国家赔偿法第三条第四条规定的其他违法行为包括以下情形一不履行法定","full_line":584,"full_normalized_chars":3945,"full_raw_chars":4522,"occurrence":0,"split_context":"华人民共和国国家赔偿法以下简称国家赔偿法…` |
| 50 | `E_DUPLICATE_KEY` | 地方性法规 | 天津市人民代表大会常务委员会关于加强新时代检察机关法律监督工作的决定 / `ZmY4MDgxODE4YzI0ZGE5ZTAxOGM2NjJiZGE3NzAyYWU%3D` |  /  | 9717 | full_file 中 lawCode 出现 2 次（主键不唯一） | `{"canonical_identical":true,"lines":[9717,16653],"occurrence_count":2,"raw_char_lengths":[3885,3885],"table":"full_file"}` |
| 51 | `E_DUPLICATE_KEY` | 地方性法规 | 天津市人民代表大会常务委员会关于加强新时代检察机关法律监督工作的决定 / `ZmY4MDgxODE4YzI0ZGE5ZTAxOGM2NjJiZGE3NzAyYWU%3D` |  /  | 638717 | split_paragraph 中 lawCode 出现 2 个文档段（主键不唯一） | `{"canonical_identical_across_groups":"not_evaluated","group_count":2,"line_ranges":[[638717,638741],[1091846,1091870]],"table":"split_paragraph"}` |
| 52 | `E_DUPLICATE_KEY` | 地方性法规 | 无锡市海绵城市建设管理条例 / `ZmY4MDgxODE4YzI0ZGY1ODAxOGNhM2U4NzgzOTM4Zjc%3D` |  /  | 14906 | full_file 中 lawCode 出现 2 次（主键不唯一） | `{"canonical_identical":true,"lines":[14906,18940],"occurrence_count":2,"raw_char_lengths":[4351,4351],"table":"full_file"}` |
| 53 | `E_DUPLICATE_KEY` | 地方性法规 | 无锡市海绵城市建设管理条例 / `ZmY4MDgxODE4YzI0ZGY1ODAxOGNhM2U4NzgzOTM4Zjc%3D` |  /  | 978405 | split_paragraph 中 lawCode 出现 2 个文档段（主键不唯一） | `{"canonical_identical_across_groups":"not_evaluated","group_count":2,"line_ranges":[[978405,978470],[1241618,1241683]],"table":"split_paragraph"}` |
| 54 | `E_DUPLICATE_KEY` | 地方性法规 | 福州市全域治水条例 / `ZmY4MDgxODE4ZTc1MGJjNjAxOGYwYTNhN2NmMDZmNmE%3D` |  /  | 9828 | full_file 中 lawCode 出现 2 次（主键不唯一） | `{"canonical_identical":true,"lines":[9828,17405],"occurrence_count":2,"raw_char_lengths":[7973,7973],"table":"full_file"}` |
| 55 | `E_DUPLICATE_KEY` | 地方性法规 | 福州市全域治水条例 / `ZmY4MDgxODE4ZTc1MGJjNjAxOGYwYTNhN2NmMDZmNmE%3D` |  /  | 645750 | split_paragraph 中 lawCode 出现 2 个文档段（主键不唯一） | `{"canonical_identical_across_groups":"not_evaluated","group_count":2,"line_ranges":[[645750,645852],[1141666,1141768]],"table":"split_paragraph"}` |
| 56 | `E_DUPLICATE_KEY` | 地方性法规 | 河北省乡镇人民代表大会条例 / `ZmY4MDgxODE5MjdmMDkzMTAxOTNkMjUwZjhjZDFkZDI%3D` |  /  | 13224 | full_file 中 lawCode 出现 2 次（主键不唯一） | `{"canonical_identical":true,"lines":[13224,20182],"occurrence_count":2,"raw_char_lengths":[5879,5879],"table":"full_file"}` |
| 57 | `E_DUPLICATE_KEY` | 地方性法规 | 河北省乡镇人民代表大会条例 / `ZmY4MDgxODE5MjdmMDkzMTAxOTNkMjUwZjhjZDFkZDI%3D` |  /  | 869532 | split_paragraph 中 lawCode 出现 2 个文档段（主键不唯一） | `{"canonical_identical_across_groups":"not_evaluated","group_count":2,"line_ranges":[[869532,869597],[1322997,1323062]],"table":"split_paragraph"}` |
| 58 | `E_DUPLICATE_KEY` | 地方性法规 | 海南自由贸易港进境环境安全准入管理若干规定 / `ZmY4MDgxODE5MjdmMTI3NjAxOTM5OWU3MTI0YTI0YjI%3D` |  /  | 8844 | full_file 中 lawCode 出现 2 次（主键不唯一） | `{"canonical_identical":true,"lines":[8844,14119],"occurrence_count":2,"raw_char_lengths":[3230,3230],"table":"full_file"}` |
| 59 | `E_DUPLICATE_KEY` | 地方性法规 | 海南自由贸易港进境环境安全准入管理若干规定 / `ZmY4MDgxODE5MjdmMTI3NjAxOTM5OWU3MTI0YTI0YjI%3D` |  /  | 581252 | split_paragraph 中 lawCode 出现 2 个文档段（主键不唯一） | `{"canonical_identical_across_groups":"not_evaluated","group_count":2,"line_ranges":[[581252,581295],[927390,927433]],"table":"split_paragraph"}` |
| 60 | `E_TEXT_MISMATCH` | 地方性法规 | 吉林省实施《中华人民共和国各级人民代表大会常务委员会监督法》办法 / `NDAyOGFiY2M2MTI3Nzc5MzAxNjEyN2QzM2ViZDEyNzQ%3D` | 第一条 / 0 | 937007 | 全量与拆分文本在标点归一后仍在字符 296 处分歧 | `{"first_diff_char":296,"full_context":"法第六条常务委员会行使监督职权的情况向本级人民代表大会报告接受监督并向社会公开第二章听取和审议人民政府人民法院和人民检察院的专项工作报告第七条常务委员会每年选择","full_line":14267,"full_normalized_chars":8140,"full_raw_chars":9196,"occurrence":0,"split_context":"法第六条常务委员会行使监督职权的情况…` |
| 61 | `E_TEXT_MISMATCH` | 地方性法规 | 深圳经济特区环境噪声污染防治条例 / `NDAyOGFiY2M2MTI3Nzc5MzAxNjEyODc1NTg3NTMzNDA%3D` | 第一条 / 0 | 752807 | 全量与拆分文本在标点归一后仍在字符 968 处分歧 | `{"first_diff_char":968,"full_context":"声纠纷调解工作第九条鼓励和支持环境噪声污染防治的科学研究和先进防治技术的推广应用第十章市环保部门应当会同规划交通建设公安市场监督等有关部门根据人居环境建设要求和","full_line":11428,"full_normalized_chars":11056,"full_raw_chars":12718,"occurrence":0,"split_context":"声纠纷调解工作第九条鼓励和支持环…` |

## 告警与待复核汇总

| 代码 | 数量 | 说明 |
|---|---:|---|
| `W_ARTICLE_GAP` | 345 | 见 findings.csv；高体积格式告警在 JSON/统计中聚合计数 |
| `W_ARTICLE_NONMONOTONIC` | 36 | 见 findings.csv；高体积格式告警在 JSON/统计中聚合计数 |
| `W_DATE_CHRONOLOGY` | 123 | 见 findings.csv；高体积格式告警在 JSON/统计中聚合计数 |
| `W_INVALID_DATE` | 1 | 见 findings.csv；高体积格式告警在 JSON/统计中聚合计数 |
| `W_PARAGRAPH_SEQUENCE` | 9 | 见 findings.csv；高体积格式告警在 JSON/统计中聚合计数 |
| `W_PUNCT_NORMALIZED` | 4951 | 见 findings.csv；高体积格式告警在 JSON/统计中聚合计数 |

日期格式非零填充告警（按归档/字段聚合，不逐行进入 findings）:

- 宪法法律: createTime=7, modifiedTime=1
- 法律法规: createTime=486, modifiedTime=209
- 行政法规: createTime=538, modifiedTime=330
- 监察法规: createTime=1
- 司法解释: createTime=464
- 地方性法规: createTime=15690, modifiedTime=7258

示例待复核条目（最多每代码 3 条）:

- `W_ARTICLE_GAP` 中华人民共和国宪法修正案 / 第一百二十三条 行 Some(600): 文章号跳号: 52 -> 123
- `W_PUNCT_NORMALIZED` 中华人民共和国宪法修正案 /  行 Some(617): 全量与拆分文本仅在标点/空白归一后一致，已按标点差异告警
- `W_PUNCT_NORMALIZED` 中华人民共和国宪法修正案 /  行 Some(610): 全量与拆分文本仅在标点/空白归一后一致，已按标点差异告警
- `W_PUNCT_NORMALIZED` 中华人民共和国宪法修正案 /  行 Some(268): 全量与拆分文本仅在标点/空白归一后一致，已按标点差异告警
- `W_ARTICLE_GAP` 中华人民共和国兵役法 / 第四十七条 行 Some(7440): 文章号跳号: 45 -> 47
- `W_ARTICLE_GAP` 中华人民共和国农民专业合作社法 / 第五十五条 行 Some(51892): 文章号跳号: 53 -> 55
- `W_ARTICLE_NONMONOTONIC` 中华人民共和国兵役法 / 第四十五条 行 Some(7439): 文章号非递增: 46 -> 45
- `W_DATE_CHRONOLOGY` 国务院关于鼓励华侨和香港澳门同胞投资的规定 /  行 Some(404): createTime 晚于 publishTime（字段语义未给定，供人工复核）
- `W_DATE_CHRONOLOGY` 合理化建议和技术改进奖励条例 /  行 Some(33): modifiedTime 晚于 publishTime（字段语义未给定，供人工复核）
- `W_DATE_CHRONOLOGY` 防治船舶污染海洋环境管理条例 /  行 Some(116): modifiedTime 晚于 publishTime（字段语义未给定，供人工复核）
- `W_ARTICLE_NONMONOTONIC` 最高人民法院关于审理民间借贷案件适用法律若干问题的规定 / 第十四条 行 Some(14843): 文章号非递增: 52 -> 14
- `W_ARTICLE_NONMONOTONIC` 深圳经济特区城市园林条例 / 第二十一条 行 Some(875258): 文章号非递增: 38 -> 21
- `W_INVALID_DATE` 宁夏回族自治区商品交易市场管理条例 /  行 Some(17948): createTime 无法解析为有效日期: 996-2-14 (invalid date syntax: 996-2-14)
- `W_PARAGRAPH_SEQUENCE` 新疆维吾尔自治区人民代表大会议事规则 / 第五十四条 行 Some(925340): 同一 article '第五十四条' 内 paragraph 未连续递增: 前值 Some(0)，当前 0
- `W_PARAGRAPH_SEQUENCE` 玉树藏族自治州人民代表大会及其常务委员会立法程序规定 / 第二条 行 Some(724672): 同一 article '第二条' 内 paragraph 未连续递增: 前值 Some(0)，当前 0
- `W_PARAGRAPH_SEQUENCE` 云南省红河哈尼族彝族自治州建水历史文化名城保护管理条例 / 第十三条 行 Some(208158): 同一 article '第十三条' 内 paragraph 未连续递增: 前值 Some(0)，当前 0

## 候选冲突（CONFLICT_CANDIDATE，待人工复核，不是已证实矛盾）

未发现通过完整规范帧/条件上下文校验的候选。

## 已排除的语境差异（非冲突，不计入候选或已证实冲突）

以下条目来自旧版句级字面匹配；正式规范帧重写后因列举框架或条件分支不同而排除：

| # | 原因代码 | 左侧形式化规范键 | 右侧形式化规范键 | 左侧引用与原句 | 右侧引用与原句 | 左侧条件/引导上下文 | 右侧条件/引导上下文 | 排除理由 |
|---:|---|---|---|---|---|---|---|---|
| 1 | `DIFFERENT_CASE_BRANCH` | `当事人以不应按小额诉讼案件审理为由向原审人民法院申请再审的人民法院受理理由成立的裁定再审组成合议庭审理作出的再审判决裁定当事人上诉` | `对小额诉讼案件的判决裁定当事人以民事诉讼法第二百条规定的事由向原审人民法院申请再审的人民法院受理申请再审事由成立的裁定再审组成合议庭进行审理作出的再审判决裁定当事人上诉` | 最高人民法院关于适用《中华人民共和国民事诉讼法》的解释 \| 第四百二十六条 / 0 / 行 18288 \| 作出的再审判决、裁定,当事人可以上诉 | 最高人民法院关于适用《中华人民共和国民事诉讼法》的解释 \| 第四百二十六条 / 0 / 行 18288 \| 作出的再审判决、裁定,当事人不得上诉 | 当事人以不应按小额诉讼案件审理为由向原审人民法院申请再审的,人民法院应当受理 理由成立的,应当裁定再审,组成合议庭审理 | 对小额诉讼案件的判决、裁定,当事人以民事诉讼法第二百条规定的事由向原审人民法院申请再审的,人民法院应当受理 申请再审事由成立的,应当裁定再审,组成合议庭进行审理 | 同文档同条/款的不同条件分支：左侧（作出的再审判决、裁定,当事人可以上诉）前提上下文“当事人以不应按小额诉讼案件审理为由向原审人民法院申请再审的,人民法院应当受理 理由成立的,应当裁定再审,组成合议庭审理”；右侧（作出的再审判决、裁定,当事人不得上诉）前提上下文“对小额诉讼案件的判决、裁定,当事人以民事诉讼法第二百条规定的事由向原审人民法院申请再审的,人民法院应当受理 申请再审事由成立的,应当裁定再审,组成合议庭进行审理”。两侧属于同一问题的分情形规定，补全各自条件后规范键不同，不构成候选。 |
| 2 | `DIFFERENT_ENUMERATION_FRAME` | `下列财产抵押一抵押人所有的房屋和其他地上定着物二抵押人所有的机器交通运输工具和其他财产三抵押人依法有权处分的国有的土地使用权房屋和其他地上定着物四抵押人依法有权处分的国有的机器交通运输工具和其他财产五抵押人依法承包并经发包方同意抵押的荒山荒沟荒丘荒滩等荒地的土地使用权六依法抵押的…` | `下列财产抵押一土地所有权二耕地宅基地自留地自留山等集体所有的土地使用权但本法第三十四条第五项第三十六条第三款规定的除外三学校幼儿园医院等以公益为目的的事业单位社会团体的教育设施医疗卫生设施和其他社会公益设施四所有权使用权不明或者有争议的财产五依法被查封扣押监管的财产六依法抵押的其…` | 中华人民共和国担保法 \| 第三十四条 / 0 / 行 18257 \| (六)依法可以抵押的其他财产 | 中华人民共和国担保法 \| 第三十七条 / 0 / 行 18264 \| (六)依法不得抵押的其他财产 | 第三十四条 下列财产可以抵押: | 第三十七条 下列财产不得抵押: | 两侧位于不同列举框架：左侧引导“第三十四条 下列财产可以抵押:”（6个列举项），右侧引导“第三十七条 下列财产不得抵押:”（6个列举项）；“其他财产”等列举项只在各自清单内回指，按完整引导句+清单重写后规范剩余文本不同，属于不同适用框架，不构成候选。 |

## 已证实形式化冲突（--rules / --lex）

已证实冲突 0 条。规则包已提供: false。默认运行未提供形式化规则包；这不等于法律上不存在冲突。

## 复现命令

```powershell
powershell -ExecutionPolicy Bypass -File .\scripts\bootstrap-rust.ps1
powershell -ExecutionPolicy Bypass -File .\scripts\test.ps1
powershell -ExecutionPolicy Bypass -File .\scripts\build.ps1
powershell -ExecutionPolicy Bypass -File .\scripts\verify.ps1
```

规则包示例与字段定义见 README.md。
