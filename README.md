# LawsLean

LawsLean 是一个以 **Rust** 为构建与验证核心、面向中文法律文本的 **形式化优先（formalization-first）** 验证器：

1. 先把拆分后的原始法条段落重写成结构化的规范帧（列举整框、分情形条件分支、自包含句）；
2. 只在完整规范帧之间比较规范剩余文本与道义极性，生成未排除候选；
3. 旧版句级字面误报进入“已排除的语境差异（非冲突）”清单，不参与候选与矛盾结论；
4. 内置受 Lean 4 启发的 **LexLean** 法律形式化语言及内核，可对原文重写后的规范给出机器检查的冲突证明；
5. 以 **L0–L7 分层架构**（Akoma Ntoso 溯源 → 受控 DSL → LawCore IR → 标定 → 判定 → 消解 → 极小内核 → 报告）交付 `rigorous / defective / rejected` 三态 `AuditResult` 与 D1–D5 缺陷类。

当前版本：**v1.7.0**（RoadMap P0–P5 全部完成，滚动发布见 [GitHub Releases](https://github.com/CalciumSparks/LawsLean/releases)）。License：MIT（见 [LICENSE](LICENSE)）。

## 当前真实数据运行结论（全量语料，v1.7.0）

```text
rigor=FAIL (hard_errors=61, warnings/reviews=5465) | conflict=NONE_VERIFIED (verified=0, candidates=0, suppressed=2) | exit=1
```

- **数据严谨性：未通过（FAIL）**：61 条硬错误 = 36 条 `E_DUPLICATE_KEY`（全量遍与拆分遍各 18 组）+ 25 条 `E_TEXT_MISMATCH`；与 v1.0 完全一致。
- **规范冲突：未发现已证实冲突，也未留下未排除候选（NONE_VERIFIED）**：`verifiedConflicts=0`、`candidateGroups=0`；另有 `suppressedGroups=2` 旧版误报经语境重写后排除。
- 全量数据计数：完整 25,029 行、拆分段落 1,615,596 行、唯一 `lawCode` 25,011、去标题一致 20,053、仅标点一致 4,951、残余文本不一致 25（司法解释 22、地方性法规 2、法律法规 1）。
- 构建器统计：扫描句 2,707,821；形成规范单元 1,124,562（列举框架 62,133、分情形分支单元 241,209、自包含单元 821,220）；上下文不完整未入索引 5,080。
- 告警/待复核 5,465 条：`W_PUNCT_NORMALIZED` 4,951、`W_PARAGRAPH_SEQUENCE` 9、`W_ARTICLE_GAP` 345、`W_ARTICLE_NONMONOTONIC` 36、`W_DATE_CHRONOLOGY` 123、`W_INVALID_DATE` 1。

### 两处旧版候选的核查与排除

| 旧版候选 | 新版排除代码 | 原文核查与形式化结论 |
|---|---|---|
| 《担保法》第三十四条第(六)项“依法可以抵押的其他财产” ↔ 第三十七条第(六)项“依法不得抵押的其他财产” | `DIFFERENT_ENUMERATION_FRAME` | 第三十四条引导句为“下列财产可以抵押:”并辖(一)至(六)项；第三十七条引导句为“下列财产不得抵押:”并辖另一组(一)至(六)项。“其他财产”只在各自清单内回指。重写为两个完整列举框架后，规范键包含不同清单内容，键不同，不是候选或矛盾。 |
| 民诉法解释第四百二十六条内“可以上诉” ↔ “不得上诉” | `DIFFERENT_CASE_BRANCH` | 该条先规定以民事诉讼法第二百条规定事由申请再审的案件，再审判决、裁定不得上诉；再规定以不应按小额诉讼案件审理为由申请再审的案件，再审判决、裁定可以上诉。重写为两个带不同前提条件的分情形规范后，条件不同，属于同一问题的两种情况分类讨论，不是矛盾。 |

两案均保留在 `reports/report.md`、`reports/report.json` 的 `suppressedCandidates` 与 `reports/suppressed_candidates.csv` 中，含原句、条/款、行号、各自上下文、形式化后规范键与排除解释；`candidates` 和 `candidates.csv` 为空（无未排除候选）。

### 原法条的形式化重写示例

- [examples/lexlean/context_distinctions.lex](examples/lexlean/context_distinctions.lex)：把上述《担保法》第三十四/三十七条与民诉法解释第四百二十六条重写为四个 LexLean `norm` 声明（来源字段取自数据集，`valid` 起点按 `actionTime`，不对 `status` 含义作推断）。
- 内核检查结果（[reports/lex_context_distinctions.json](reports/lex_context_distinctions.json)）：`status=NONE_VERIFIED, norms=4, conflicts=0, exit=0`。
- 其他 LexLean 示例：`employment_conflict.lex`（合成冲突，内核证实，exit 1）、`scoped_consistent.lex`（合成无冲突，exit 0）、`invalid_proof.lex`（错误证明被内核拒绝，exit 2）。

完整产物：[reports/report.md](reports/report.md)、[reports/report.json](reports/report.json)、[reports/findings.csv](reports/findings.csv)、[reports/candidates.csv](reports/candidates.csv)、[reports/suppressed_candidates.csv](reports/suppressed_candidates.csv)。

## 快速开始

环境：**WSL Fedora Linux**（本机 Fedora 45，Rust 1.100）。推荐将工作副本放在 Fedora 的 Linux 文件系统（如 `~/dev/LawsLean`）以获得更好的编译与数据扫描性能；Windows 挂载目录 `/mnt/c` 可用但 I/O 较慢。安装 Fedora 的 Rust 工具链与 7-Zip 命令行工具后，在 WSL 项目目录执行：

```bash
# Fedora 依赖：bsdtar（解内层 RAR 与 ZIP）；7zip 仅作备选的 ZIP 工具
sudo dnf install -y rust cargo bsdtar 7zip

# 测试、release 构建、全量验证
./scripts/lawslean.sh test
./scripts/lawslean.sh build
./scripts/lawslean.sh verify --input . --out reports

# LexLean 示例
cargo run --release --locked -- lex check examples/lexlean/context_distinctions.lex --json-out reports/lex_context_distinctions.json
cargo run --release --locked -- lex check examples/lexlean/employment_conflict.lex
```

归档层按能力选择工具：ZIP 与 RAR 各自使用支持对应格式的可执行文件（优先 `7zz`/`7z`，其次 `bsdtar`；ZIP 还可回退 `unzip`，RAR 可回退 `unrar`），不再假设单一 7-Zip 通吃两种格式。`--seven-zip`/`LAWSLEAN_7Z` 指定优先工具；若无 RAR 解码能力，自动回退到 `bsdtar`。

## CI/CD 与滚动 Release

- `.github/workflows/ci.yml`：push / PR / tag 触发 `cargo build --locked`、`cargo test --locked` 与 release 构建。
- `.github/workflows/release.yml`：推送 `v*` 标签时构建并产出 `lawslean-<tag>-x86_64-unknown-linux-gnu.tar.gz`，随 `LICENSE`、`README.md` 自动创建 GitHub Release。
- 滚动发布：`v1.1.0`（基线）→ `v1.2.0`（P0 L1 DSL）→ `v1.3.0`（P1 LawCore）→ `v1.4.0`（P2 标定）→ `v1.5.0`（P3 Roundtrip）→ `v1.6.0`（P4 Diff）→ `v1.7.0`（P5 XML 导入）。路线与验收见 [ROADMAP.md](ROADMAP.md)。

### 新内核全语料解析

```bash
./target/release/lawslean kernel parse --input . --json-out reports/kernel_parse_report.json
```

`kernel parse` 用共享内核（`kernel.rs`）解析六个归档的全部 `split_paragraph` 行（含 `article` 为空的前言/批复类记录）：经规范帧抽取得到五维规范键（`scope=location`、`subject=情态词前主语`、`action=情态词后谓语`、`object=枚举完整清单/条件`）、道义极性与 `actionTime`/`expiryTime` 半开有效期；对每一组“同主体+同谓语、反极性、适用范围重叠”的配对调用内核 `adjudicate` 给出**确定性裁决**：`Verdict::Conflict`（同键 + 反极性 + 有效期重叠）或带固定优先级的 `ExclusionReason`（`DIFFERENT_SCOPE` → `DIFFERENT_SUBJECT` → `DIFFERENT_ACTION` → `DIFFERENT_OBJECT` → `DIFFERENT_CONDITION` → `NON_OPPOSING_DEONTIC` → `DISJOINT_VALIDITY`）。适用范围重叠由 `scope_overlaps` 判定：同名、空值、全国规则（`全国/国家/中国/中华人民共和国`）与任意地方重叠，或两者同属一个省级行政区（地名-省级映射表 `src/admin_scope.tsv`，3380 个无歧义区划名，如 西安市⊂陕西省、深圳市⊂广东省）。2026-12-22 Fedora 实测：6 个归档、1,615,596 行（含 43,935 条空条号行）、929,564 个入索引规范单元、929,462 个唯一规范键、裁决配对 595 组：已证实冲突 0、`DIFFERENT_SCOPE` 400、`DIFFERENT_CONDITION` 158、`DIFFERENT_OBJECT` 37、非法有效期 0，结果见 `reports/kernel_parse_report.json`。

**抽取器四项扩展**（`src/lexicon.rs` + `src/extract.rs` 的 `build_structured`）：

1. **同义谓词归一**：`交纳→缴纳`、`缴付/缴交→缴纳`、`拒收→拒绝接收`、`拒付→拒绝支付`、`呈报/上报→报送`、`检举/控告/揭发→举报`、`知悉→知道`、`准许→批准`。
2. **否定词内嵌**：谓语以否定前缀开头且非词汇化（`不动产/不可抗力/未成年/无偿/…` 等白名单保护）、非并列结构时，剥离前缀并翻转道义极性（`可以不予公示`→`exempt 公示`、`应当不低于`→`forbidden 低于`、`可以拒绝检查`→`exempt 检查`）。
3. **但书条件**：`除X外/以外/之外…`（含句中形式）与`…但是/但X除外` 拆出例外并记为条件标记 `非:X`；`…，但[独立情态]…` 拆为主句前提条件 + 从属规范句。
4. **法条交叉引用**：`第二百零七条` 等中文数字条号规范为 `第207条`（对 subject/condition/object 统一归一，便于跨文档比对）。

> 内核与抽取缺陷修正记录（2026-12-22）：① 情态词扫描由朴素子串匹配改为带边界与否定识别的扫描器，修复“所有权/有权机关”误判为 `有权`（permitted）、“不应当/不可以”误判为 required/permitted、“无权”漏判等问题；② 枚举框架改用完整清单作 `object`，避免“下列财产可以/不得抵押”这类清单不同的误配；③ 分支上下文仅对指代开头的句子绑定，避免跨文档条件被截断文本拆散；④ 内核新增 `prove_conflict_scoped`、按行政区划包含关系的 `scope_overlaps` 与全维度确定性裁决 `adjudicate`，不再保留“待复核候选”，每个反极性配对都得到冲突证明或明确排除原因码。

### L6 `lawcore audit`：AuditResult 三态契约与 D1–D5 缺陷

```bash
./target/release/lawslean lawcore audit \
  --core examples/lawcore/clean_core.json \
  --calibration examples/lawcore/clean_calibration.json \
  --json-out reports/lawcore_audit.json
```

按架构说明书 §1/§4，系统只输出三种合法形态：

- `rigorous`：无缺陷；带冻结解释集 `L`（`Interpretation` 含 `roundtripCertified`、`nliDrift`、`quorumModels`、`sourceEids`）与 `CalibrationEvidence`，附 `proofTerm`。空 `L` 不得空洞通过（§8.4）。
- `defective`：每条 `Defect` 带 `kind`（D1–D5）、eIds、message、evidence。
- `rejected`：畸形 IR / 未解析 `interpRef`（L6 拒收）。

D1–D5：`D1` 悬空引用/未定义术语；`D2` 无优先级多例外重叠（default calculus `⊗`）；`D3` 跨解释分叉；`D4` 义务–禁止/许可–禁止不可同时满足（kernel 证的 `Conflict`）；`D5` 标定漂移/未收敛。kernel 签核 `kernel_sign_off` 拒绝无 eId 的 defect、空 `L` 的 rigorous、未认证解释。

示例 fixture：`examples/lawcore/clean_core.json`（含 `defeats` 的例外，默认 calculus 唯一化解 → `rigorous`，退出码 0）、`examples/lawcore/defective_core.json`（同键 required/forbidden 无优先级 → `defective` D2+D4，退出码 1）。`--pending-d5 <eid>` 标记未收敛标定项。

### RoadMap Phase CLI（P0–P5）

```bash
# P0 L1 受控法律 DSL：norm 声明 → LawCore JSON（sourceRef/eId/优先级/例外/interpRef）
./target/release/lawslean lawcore dsl examples/lawcore/report_duty.ldsl --json-out core.json
# P2 L3.0/L3.1 标定：模糊词（合理/及时/严重/…）→ 封闭 DecidablePred 候选（未冻结）
./target/release/lawslean lawcore calibrate core.json --json-out cal.json
# P3 L3.2/L3.4 roundtrip 闭环：修复绑定 + 冻结 + 等价证书；空集/未收敛 → D5
./target/release/lawslean lawcore roundtrip core.json --calibration cal.json --max-iters 3
# P5 权威编码源适配：Akoma Ntoso-lite XML → LawCore
./target/release/lawslean lawcore import examples/lawcore/sample_act.xml --json-out act.json
# P4 修订回归 diff：两版 LawCore 的 added/removed/changed
./target/release/lawslean lawcore diff old.json new.json
```

- `dsl` 语法：`norm <Ident> where` + 缩进 `field := value`（`eid/version/authority/effectiveFrom/effectiveTo/scope/subject/action/object/condition/deontic/priorityOver/defeats/interpRef`），`--` 与 `/- … -/` 注释；诊断带 1 基行号。
- `calibrate`：`VAGUE_TERMS` 27 个中文法律模糊词，键 `vague:{term}@{eid}`，绑定 `closed({term})`，`roundtripCertified=false`。
- `roundtrip`：`close_roundtrip` 迭代修复（T1/T2/T3 stage）→ 证书 `equivalent=true`；`nliDrift` 阈值 0.5；未收敛/空集报 `D5CalibrationDrift` 并保持未冻结。
- `import`：手写 XML 扫描器解析 `<act><article>`，属性继承 `version/authority`，缺 `<deontic>`/`eId` 报错。
- `diff`：按 norm id 比对，输出 `NormChange{id,kind,eids,detail}`（added/removed/changed），有变化退出码 1。

### 退出码

| 码 | 含义 |
|---:|---|
| 0 | 数据严谨性 PASS 且无已证实冲突（允许未排除候选；`--fail-on candidates` 可改为 1）；`lawcore audit` 为 `rigorous` |
| 1 | 数据严谨性 FAIL 或存在已证实形式化冲突，或 `--fail-on candidates` 且候选非空；`lawcore audit` 为 `defective`/`rejected` |
| 2 | 输入/参数/工具/归档/规则包/LexLean 语法或类型错误阻塞或无效 |

## 项目结构

```text
Cargo.toml / Cargo.lock / rust-toolchain.toml
src/
  main.rs         CLI 参数处理
  lib.rs          verify 编排、规则包/LexLean 接入、报告写出
  model.rs        Finding/Severity/Meta/Rule/Report/Statistics 兼容模型
  normalize.rs    原文归一与中文法条结构识别
  schema.rs       JSONL 边界校验与日期解析
  archive.rs      ZIP/RAR 发现、校验和与按格式能力解析的归档工具
  jsonl.rs        复用缓冲的 JSONL 行读取（BOM/CRLF/非法 UTF-8 逐行容错）
  extract.rs      逐句规范帧抽取纯函数（列举框架/分情形分支/自包含/不完整上下文）
  lexicon.rs      抽取器词法归一（同义谓词、否定内嵌翻转、但书/对比子句拆分、条号规范化）
  audit.rs        两遍流式审计与规范帧构建接入
  conflict.rs     候选索引与语境差异审计
  corpus.rs       共享内核全语料解析（kernel parse）
  kernel.rs       共享可信内核：规范键、道义极性、半开区间、冲突证明
  lawcore.rs      L2 LawCore IR：Norm（sourceRef/priority/defeats/interpRef）、良构性拒收、default calculus 唯一解/⊗
  ldsl.rs         L1 受控法律 DSL：syntax→macro→elab 编译为 LawCore（诊断带行号）
  calibrate.rs    L3.0/L3.1 确定性标定器：模糊词 → 封闭 DecidablePred 候选
  roundtrip.rs    L3.2/L3.4 Roundtrip 闭环：修复 + 冻结 + 等价证书；未收敛 → D5
  import.rs       L5 权威编码源适配：Akoma Ntoso-lite XML → LawCore
  diff.rs         P4 修订回归：两版 LawCore 的 added/removed/changed
  audit_result.rs L6 AuditResult 三态（rigorous/defective/rejected）、D1–D5 缺陷、标定证书与 kernel 签核
  lawcore_cli.rs  `lawcore audit` CLI：AuditResult JSON 写出
  phase_cli.rs    `lawcore dsl|calibrate|roundtrip|import|diff` CLI 接线
  rules.rs        规则包评估与规范化冲突结果
  lexlang.rs      LexLean 解析、类型检查与内核证明检查
  report.rs       JSON/Markdown/CSV 报告
.github/workflows/ ci.yml（push/PR/tag 构建+测试）、release.yml（tag → 构建 + 归档 + GitHub Release）
scripts/          lawslean.sh（Fedora/WSL）
tests/            audit_fixture.rs / rules_fixture.rs / report_contract.rs / lexlang_cli.rs / lawcore_audit_cli.rs / phase_cli.rs
examples/lexlean/ 四个 .lex 示例（合成冲突/无冲突/错误证明/原文语境区分重写）
examples/lawcore/ clean_core.json / clean_calibration.json / defective_core.json / report_duty.ldsl / sample_act.xml / drift_calibration.json
ROADMAP.md        RoadMap P0–P5 状态与验收
target/release/lawslean Fedora release 构建产物
reports/          全量报告、排除项 CSV 与 LexLean JSON 结果
```

## 形式化优先流程（v1.1 核心设计，延续至 v1.7）

```text
原法条拆分段落（split_paragraph.jsonl，先解码字面 \n）
        │
        ▼  阶段 A：规范重写器（replace sentences with complete normative frames）
┌──────────────────────────────────────────────────────────────┐
│ ① 列举框架 EnumerationFrame：引导句（冒号前）+ 全部列举项 → 一个规范单元 │
│ ② 分情形分支 CaseBranchFrame：强条件句开启新分支，条件上下文+结论句组成键 │
│ ③ 自包含句 SelfContainedClause：无上下文依赖的独立单义务词句       │
│ ④ 上下文不完整 IncompleteContext：指代结论无前提 → 不进入候选索引    │
└──────────────────────────────────────────────────────────────┘
        │
        ▼  阶段 B：形式化规范键与道义极性
rest_key = 规范化条件/清单剩余文本；deontic ∈ {required,forbidden,permitted,exempt}
        │
        ▼  阶段 C：候选判定（只对完整规范帧；旧版句级索引仅用于排除审计）
规范键完全相同 && 极性属于 required↔forbidden / required↔exempt / permitted↔forbidden
        │
        ├─ 旧版句级匹配成立但正式规范键不同 → SuppressedCandidate（非冲突）
        └─ 正式规范键相同 → Candidate（仍需人工复核）
```

### 规范重写规则

- **列举框架**：段落冒号前引导句含 `下列/以下/如下` 且冒号后从首个非空白字符开始出现 `(一)`/`（一）`/`1.` 等边界列表项时，整段重写为一个列举框架。极性只取引导句的唯一义务词类型；键为去掉条号前缀与框架义务词后的“引导句+全部列表项”。列举项不再单独入候选索引，避免“其他财产”等回指项脱离清单被错误配对。内部交叉引用（如“第(五)项”）不当作新列表项。
- **分情形分支**：非列举段落按句切分。当前分支已有规范句且新句含强条件起始标记（`以…为由`、`如果`、`若`、`凡`、`对于`、`因…`、`有下列情形`）时开启新分支并清空前序上下文。
- **条件上下文绑定**：每个单极性规范句的 `rest_key = normalize(本分支前序最多3句去义务词文本，最多400字符) + U+001F + normalize(本句去条号前缀并去掉全部义务词)`。因此第四百二十六条的“可以上诉”句键含“不应按小额诉讼案件审理为由”分支上下文，“不得上诉”句键含“民事诉讼法第二百条规定的事由/申请再审事由成立”分支上下文，二者键不同。
- **自包含句**：分支首句且无前序上下文、非指代开头；完整条件+结论在同一句中的规范仍可跨文档匹配（正向测试覆盖）。
- **指代不完整**：无前序上下文且以 `作出的/该/其/前款/上述/本条/其他/据此/因此/此` 开头的结论句不形成规范键，报 `INCOMPLETE_CONTEXT` 旧版排除项。

### 已排除项原因代码

| 代码 | 含义 |
|---|---|
| `DIFFERENT_ENUMERATION_FRAME` | 两侧为不同列举框架/列举清单（担保法两案） |
| `DIFFERENT_CASE_BRANCH` | 同一法律同一条/款的不同条件分支（民诉法解释第四百二十六条案） |
| `DIFFERENT_CONDITION_CONTEXT` | 跨句/跨文档条件上下文不同 |
| `INCOMPLETE_CONTEXT` | 指代性结论缺少必要前文上下文 |
| `DIFFERENT_SCOPE_FRAME` | 其他不同适用框架/范围 |

排除项不计入 `conflict.status`：有未排除候选才可能是 `CANDIDATES_ONLY`；无未排除候选且无已证实冲突即 `NONE_VERIFIED`。

## 数据严谨性与告警口径（保持 v1.0 判定不变）

### 硬错误（任一出现 → rigor=FAIL）

| 代码 | 触发条件 |
|---|---|
| `E_JSON` | JSON 行不可解析、非 UTF-8、为空或非对象 |
| `E_SCHEMA` | 必需字段缺失/类型不符，或 `lawCode/title/text/status/inDocumentID` 为空 |
| `E_DUPLICATE_KEY` | 同一文件内同一 `lawCode` 多实例（全量按组一条；拆分按文档段组一条，列出所有行区间） |
| `E_COVERAGE` | 全量 occurrence 在拆分表缺失，或拆分表存在无对应/多于全量的文档段 |
| `E_METADATA` | 配对的 14 个共通非文本字段任一不等；拆分段内后续行与首行元数据不一致也计入 |
| `E_TEXT_MISMATCH` | 两表文本统一归一后仍不同 |
| `E_ID_SEQUENCE` | 拆分段内 `inDocumentID` 不是从 0 连续 +1 |

文本归一：字面 `\n` 解码为换行 → 按行删除 `第…编/章/节` 纯结构标题（章/节/编后空白不计入 50 字标题上限）→ 去标题比较 → 再去全部 Unicode 空白和中英文标点比较；仅第二级相等记 `W_PUNCT_NORMALIZED`。

### 告警/待复核（review）

`W_PUNCT_NORMALIZED`、`W_PARAGRAPH_SEQUENCE`、`W_ARTICLE_GAP`、`W_ARTICLE_NONMONOTONIC`、`W_INVALID_DATE`、`W_DATE_CHRONOLOGY`；非零填充日期按字段聚合（`createTime` 17,186、`modifiedTime` 7,798）；缺失可选日期只计数；`status`/`isDeleted` 只统计不映射法律含义。

### 全量真实结果

| 类别 | 完整行 | 拆分段落行 | 唯一码(全量/拆分) | 重复键组(全量/拆分) | 去标题一致 | 仅标点一致 | 文本不一致 | 规范单元 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| 宪法法律 | 7 | 619 | 7/7 | 0/0 | 0 | 7 | 0 | 187 |
| 法律法规 | 692 | 57,496 | 679/679 | 13/13 | 449 | 242 | 1 | 37,399 |
| 行政法规 | 757 | 43,315 | 757/757 | 0/0 | 702 | 55 | 0 | 29,661 |
| 监察法规 | 1 | 525 | 1/1 | 0/0 | 0 | 1 | 0 | 634 |
| 司法解释 | 796 | 20,303 | 796/796 | 0/0 | 479 | 295 | 22 | 14,910 |
| 地方性法规 | 22,776 | 1,493,338 | 22,771/22,771 | 5/5 | 18,423 | 4,351 | 2 | 1,041,771 |
| **合计** | **25,029** | **1,615,596** | **25,011/25,011** | **18/18** | **20,053** | **4,951** | **25** | **1,124,562** |

说明：规范单元 = 列举框架单元 + 分情形分支单元 + 自包含单元（三类互斥，合计 1,124,562 与 `report.json.statistics.totals.clausesScanned` 一致）；另有 5,080 个上下文不完整单元未入索引。

硬错误分布：`E_DUPLICATE_KEY` 36（法律法规 26、地方性法规 10）、`E_TEXT_MISMATCH` 25（司法解释 22、地方性法规 2、法律法规 1）。重复键中《中华人民共和国反洗钱法》两条全量载荷规范化后不同（原始长度 11215/11217），其余 17 组规范化文本相同。

## LexLean 形式化验证语言

LexLean 0.1 借鉴 Lean 4 的“声明 + 类型化命题 + 证明项 + 小型可信内核”，把类型核心替换为法律规范特有的五维规范键、道义极性与半开有效期间。

### 核心对象与语法

```lex
-- 行注释
/- 跨行块注释 -/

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

theorem R1_conflicts_R2 : Conflict R1_RecordDuty R2_RecordBan := by deontic_conflict R1_RecordDuty R2_RecordBan
#check R1_RecordDuty
#audit
```

- `norm`：带来源引用的规范常量（类型化声明）；字段 `lawCode/title/article` 来源，`scope/subject/action/object/condition` 五维规范键，`deontic ∈ required|forbidden|permitted|exempt`，`valid := [start, end)`（日期或 `∞`/`*` 无界）。
- `Conflict R1 R2`：命题即类型；`theorem ... := by deontic_conflict R1 R2` 构造证明项 `ProofTerm::DeonticConflict`；校验器另自动为每对冲突规范构造并内核检查证明项。
- `#check` 名称检查；`#audit` 自动证明搜索。

### 规范键与内核规则

1. `KEY(R) = normalize(scope) ‖ normalize(subject) ‖ normalize(action) ‖ normalize(object) ‖ normalize(condition)`，normalize 去 Unicode 空白与中英文标点。
2. 冲突极性对仅：`required↔forbidden`、`required↔exempt`、`permitted↔forbidden`；`required↔permitted`、`forbidden↔exempt` 不判冲突。
3. 有效期 `[s1,e1)` 与 `[s2,e2)` 相交 iff `max(s1,s2) < min(e1,e2)`；边界相接不算相交。

```text
WF-NORM      norm 必需字段存在、类型正确、来源与规范键合法、deontic 合法、validFrom ≤ validTo
SAME-KEY     KEY(R1) = KEY(R2)
DEONTIC-OPP  (deontic(R1), deontic(R2)) 属于三组冲突对
OVERLAP      max(start1,start2) < min(end1,end2)   -- 半开区间
CONFLICT-I   SAME-KEY ∧ DEONTIC-OPP ∧ OVERLAP  ⇒  Conflict R1 R2
PROOF-CHECK  证明项 DeonticConflict{p,q} 的结论必须与声明类型 Conflict(R1,R2) 逐项一致，并重新满足 CONFLICT-I
```

内核不信任语法分析器的意图：若定理声称冲突但规范键不同、极性不相对或区间不重叠，则输出 `[kernel] ... rejected by kernel`，状态 `INVALID`、退出码 2，不产生已证实冲突。

### LexLean 实测输出

```text
context_distinctions.lex（真实条文重写示例） -> status=NONE_VERIFIED | norms=4 | conflicts=0 | exit=0
employment_conflict.lex（合成冲突）          -> status=VERIFIED_CONFLICT | norms=2 | conflicts=1 | exit=1
  R1_RecordDuty vs R2_RecordBan | required_vs_forbidden | overlap 2024-06-01 .. 2024-12-31
scoped_consistent.lex（合成无冲突）           -> status=NONE_VERIFIED | norms=3 | conflicts=0 | exit=0
invalid_proof.lex（错误证明）                 -> status=INVALID | diagnostics=1 | exit=2
  [kernel] theorem FalseClaim rejected by kernel: ... do not have the same canonical normative key
```

接入语料验证：

```bash
cargo run --release --locked -- verify --input . --out work/lex_verify_demo --lex examples/lexlean/employment_conflict.lex
# rigor=FAIL (hard_errors=61, warnings/reviews=5465) | conflict=VERIFIED_CONFLICT (verified=1, candidates=0, suppressed=2) | exit=1
```

### 与 Lean 4 的对应

| Lean 4 概念 | LexLean 对应 |
|---|---|
| 声明常量 `def/axiom` | `norm` 规范声明（带来源与类型化字段） |
| 命题即类型 `Prop` | `Conflict R1 R2` 命题类型 |
| 证明项 `term : Proposition` | `ProofTerm::DeonticConflict` |
| `by tactic` 证明脚本 | `by deontic_conflict R1 R2`（只构造内核认识的原语证明项） |
| 小型可信内核 | `kernel_check_proof`：按规范键/极性/区间规则检查 |
| `#check/#eval` 命令 | `#check` 名称检查、`#audit` 自动证明搜索 |
| 依赖类型索引 | 规范键索引 `Norm`，两规范名索引 `Conflict` |

局限：无通用归纳类型/递归函数/策略语言；但书与例外必须显式写进 `condition/scope/object` 或拆成新规范；语言不自动推断默示例外、位阶、特别法优先或目的解释，因此“内核证实”仅指形式化规范之间的关系，不替代法律解释。

## 可选规则包 `--rules`

字段与 LexLean `norm` 对应：`id, source{lawCode,title,article}, scope, subject, action, object, condition, deontic, validFrom, validTo`；冲突判定与 LexLean 内核相同（同规范键 + 冲突极性对 + 半开区间相交）。非法字段/日期/`validFrom > validTo` 为阻塞错误（退出码 2）。

## 输出文件与报告字段（schema 1.1）

- `report.json`：`schemaVersion="1.1"`、`algorithmVersion="contextual-frame-v2"`、`rigor{status,hardErrorCount,warningCount,reviewCount,duplicateKeyGroups,codeCounts}`、`conflict{status,verifiedConflicts,candidateGroups,rulesSupplied,suppressedGroups,suppressedReasons}`、`statistics{byArchive,totals}`（新增 `sentencesScanned/enumerationFrames/caseFrames/selfContainedUnits/incompleteContextUnits`）、`findings[]`、`candidates[]`、`suppressedCandidates[]`（含 `reasonCode/leftFormalKey/rightFormalKey/leftContext/rightContext/explanation`）、`ruleConflicts[]`、`blockers[]`。
- `report.md`：结论、输入、口径、全量统计、硬错误明细、告警汇总、未排除候选表、**已排除的语境差异（非冲突）**表、已证实形式化冲突表、复现命令。
- `findings.csv`、`candidates.csv`、`suppressed_candidates.csv` 均为 UTF-8 BOM，后者含形式化规范键与排除解释。
- `reports/lex_*.json`：LexLean `lex check` 的机器可读结果。

## 测试与验证记录

- Fedora 45 / Rust 1.100 的 `cargo test --locked`：**139 项**全部通过（库单元 117、集成 22）。
- RoadMap P0–P5（v1.2.0–v1.7.0）：`lawcore dsl`（L1 DSL）、`lawcore calibrate`（L3 标定）、`lawcore roundtrip`（L3.2 闭环）、`lawcore import`（P5 XML 适配）、`lawcore diff`（P4 修订回归）全部实现并 CLI 端到端验证；`examples/lawcore/` 含各 Phase 示例夹具。
- 内核全量确定性裁决（2026-12-22，`reports/kernel_parse_report.json`）：同主题反极性配对 595 组，已证实冲突 0、排除项 `DIFFERENT_SCOPE` 400 / `DIFFERENT_CONDITION` 158 / `DIFFERENT_OBJECT` 37；无“待复核候选”，每组均给出冲突证明或排除原因码。
- Fedora 45 真实全量验证（2026-12-22，`bsdtar` 解 RAR5）：`rigor=FAIL (hard_errors=61, warnings/reviews=5465)`、`conflict=NONE_VERIFIED (verified=0, candidates=0, suppressed=2)`，与 Windows 基线逐项一致；`--lex examples/lexlean/employment_conflict.lex` 时 `conflict=VERIFIED_CONFLICT (verified=1)`。
- 本轮 Rust 重构：抽出共享可信内核 `kernel.rs`（规则包与 LexLean 共用规范键/极性/半开区间冲突证明）、逐句规范抽取与索引存储分离、复用缓冲的 JSONL 读取器、按格式能力解析的归档工具层（ZIP/RAR 各自选择 `7z`/`bsdtar`/`unzip`/`unrar`）；报告格式与算法版本仍为 schema 1.1 / contextual-frame-v2。
- 正向对照：两个独立自包含段落的相反极性句仍检出候选；同一完整清单+相反引导义务词仍检出候选；同一条件上下文+相反极性仍检出候选。
- 反向对照：不同列举框架→`DIFFERENT_ENUMERATION_FRAME` 排除；同条不同条件分支→`DIFFERENT_CASE_BRANCH` 排除；指代无上下文→`INCOMPLETE_CONTEXT` 排除；错误 LexLean 证明→内核拒绝。
- 真实全量运行退出码 1（严谨性 FAIL），报告数字与 v1.0 数据基线逐项一致；六份 ZIP 运行前后 SHA-256 一致，`lean4` HEAD `308313e2895922a4349941e6f29e5871dab11e55` 且工作树干净。

## 已知边界

- 规范帧重写是保守的、可审计的机器重写：只处理可识别的列举框架/分情形条件分支/自包含句；上下文不完整（5,080 个单元）不入候选索引，不冒充冲突。
- 列举框架/分支上下文算法是确定性的句法-语境规则，不替代法律解释；未排除候选仍只标为待人工复核，不写成已证实矛盾。
- 数据字段 `status`、`isDeleted`、时间字段语义仍以“未给定”处理，只统计和提示，不推断法律效力。
