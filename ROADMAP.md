# LawsLean Roadmap (v3 architecture phases)

Based on the "法条严谨性与冲突机械化审计系统 · 架构说明书" (L0–L7 layers).

| Phase | Version | Deliverable | Status | Acceptance |
|---|---|---|---|---|
| P0 | v1.2.0 | L0/L1: controlled legal DSL ingestion (`syntax → macro → elab`) producing `LawCore` Norm sets with `sourceRef`/`eId` | done (`src/ldsl.rs`, `lawcore dsl`) | one regulation parsed into Norms with eIds |
| P1 | v1.3.0 | L2 LawCore IR + default calculus + well-formedness kernel (reject cycles, cyclic DAG, dangling refs, unresolved interpRef) | done (`src/lawcore.rs`, v1.1.0) | kernel rejects malformed IR |
| P2 | v1.4.0 | L3.0 controlled-language normalization + L3.1 deterministic calibrator: vague terms → closed `DecidablePred` candidates | done (`src/calibrate.rs`, `lawcore calibrate`) | calibration JSON produced |
| P3 | v1.5.0 | L3.2 roundtrip closure + L3.3 redundant checks + L3.4 freeze; non-convergence → D5 | done (`src/roundtrip.rs`, `lawcore roundtrip`) | equivalence certs re-checkable; unconverged reports D5 |
| P4 | v1.6.0 | D1–D5 full certificate re-check + revision diff regression + LSP-style diagnostics | done (`src/diff.rs`, `lawcore diff`) | proof terms independently re-verified |
| P5 | v1.7.0 | Authoritative encoding source adapter (Akoma Ntoso-lite XML → LawCore) | done (`src/import.rs`, `lawcore import`) | L supplied by authoritative encoding |

Each phase is released as a GitHub tag + release (`v1.<n>.0`).
Rolling releases: v1.1.0, v1.2.0, v1.3.0, v1.4.0, v1.5.0, v1.6.0, v1.7.0.
