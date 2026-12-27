# Graph Report - Voicemeeter-router  (2026-12-28)

## Corpus Check
- Corpus is ~29,996 words - fits in a single context window. You may not need a graph.

## Summary
- 178 nodes · 283 edges · 9 communities
- Extraction: 81% EXTRACTED · 19% INFERRED · 0% AMBIGUOUS · INFERRED: 55 edges (avg confidence: 0.86)
- Token cost: 171,774 input · 0 output

## Community Hubs (Navigation)
- Analyze & Clarify Skills
- Plan & Spec Templates
- Markdown Section Helper
- Workflow Step Definitions
- PowerShell Common Utilities
- Workflow Inputs & Gates
- Constitution & Task Phases
- Checklist & Implement Skills
- Feature Branch Naming

## God Nodes (most connected - your core abstractions)
1. `speckit-analyze skill` - 14 edges
2. `Project Constitution (constitution.md)` - 14 edges
3. `speckit-specify skill` - 12 edges
4. `speckit-checklist skill` - 11 edges
5. `speckit-implement skill` - 11 edges
6. `speckit-plan skill` - 11 edges
7. `steps` - 10 edges
8. `speckit-converge skill` - 10 edges
9. `speckit-tasks skill` - 10 edges
10. `Feature Specification Template` - 10 edges

## Surprising Connections (you probably didn't know these)
- `speckit-plan skill` --references--> `Implementation Plan Template`  [INFERRED]
  .claude/skills/speckit-plan/SKILL.md → .specify/templates/plan-template.md
- `speckit-specify skill` --references--> `Feature Specification Template`  [INFERRED]
  .claude/skills/speckit-specify/SKILL.md → .specify/templates/spec-template.md
- `speckit-tasks skill` --references--> `Tasks Template`  [INFERRED]
  .claude/skills/speckit-tasks/SKILL.md → .specify/templates/tasks-template.md
- `speckit-checklist skill` --references--> `Project Constitution (constitution.md)`  [EXTRACTED]
  .claude/skills/speckit-checklist/SKILL.md → .specify/memory/constitution.md
- `speckit-checklist skill` --references--> `Checklist Template`  [EXTRACTED]
  .claude/skills/speckit-checklist/SKILL.md → .specify/templates/checklist-template.md

## Import Cycles
- None detected.

## Hyperedges (group relationships)
- **Spec Kit command pipeline (specify -> clarify -> plan -> tasks -> analyze -> implement -> converge)** — _claude_skills_speckit_specify_skill_speckit_specify, _claude_skills_speckit_clarify_skill_speckit_clarify, _claude_skills_speckit_plan_skill_speckit_plan, _claude_skills_speckit_tasks_skill_speckit_tasks, _claude_skills_speckit_analyze_skill_speckit_analyze, _claude_skills_speckit_implement_skill_speckit_implement, _claude_skills_speckit_converge_skill_speckit_converge [INFERRED 0.85]
- **requirements.md checklist lifecycle (created by specify, re-validated by clarify, gated by implement)** — _claude_skills_speckit_specify_skill_spec_quality_checklist, _claude_skills_speckit_clarify_skill_spec_quality_checklist_revalidation, _claude_skills_speckit_implement_skill_checklist_status_gate [EXTRACTED 1.00]
- **Constitution governance enforcement across commands** — _claude_skills_speckit_constitution_skill_speckit_constitution, _claude_skills_speckit_analyze_skill_constitution_authority, _claude_skills_speckit_converge_skill_constitution_authority, _claude_skills_speckit_plan_skill_constitution_check_gate [INFERRED 0.85]
- **Spec Kit artifact pipeline: spec -> plan -> tasks -> checklist** — _specify_templates_spec_template, _specify_templates_plan_template, _specify_templates_tasks_template, _specify_templates_checklist_template [EXTRACTED 1.00]
- **Task phase ordering: Setup -> Foundational -> User Stories -> Polish** — _specify_templates_tasks_template_setup_phase, _specify_templates_tasks_template_foundational_phase, _specify_templates_tasks_template_user_story_phases, _specify_templates_tasks_template_polish_phase [EXTRACTED 1.00]
- **Constitution-driven quality gates** — _specify_memory_constitution, _specify_templates_plan_template_constitution_check, _specify_templates_plan_template_complexity_tracking, _specify_memory_constitution_governance [INFERRED 0.85]

## Communities (9 total, 0 thin omitted)

### Community 0 - "Analyze & Clarify Skills"
Cohesion: 0.09
Nodes (33): Constrained-Field Citation Check, Detection Passes (Duplication/Ambiguity/Underspecification/Constitution/Coverage/Inconsistency), Semantic Models (requirements inventory, task coverage mapping), Analysis Severity Assignment, Specification Analysis Report, speckit-analyze skill, Ambiguity & Coverage Taxonomy, Incremental Spec Integration (## Clarifications / Session) (+25 more)

### Community 1 - "Plan & Spec Templates"
Cohesion: 0.12
Nodes (18): Checklist Template, /speckit-checklist command, Implementation Plan Template, Plan Phase Outputs (research.md, data-model.md, quickstart.md, contracts/), Project Structure, /speckit-plan command, Technical Context, Feature Specification Template (+10 more)

### Community 2 - "Markdown Section Helper"
Cohesion: 0.13
Nodes (8): _anchor(), _link_labels(), _main(), replace_section(), SectionCandidate, SectionDiagnostic, SectionReplacementError, validate_section_selector()

### Community 3 - "Workflow Step Definitions"
Cohesion: 0.09
Nodes (22): args, any, requires, integrations, speckit_version, schema_version, steps, command (+14 more)

### Community 4 - "PowerShell Common Utilities"
Cohesion: 0.23
Nodes (16): ConvertTo-AsciiJson(), Find-SpecifyRoot(), Format-SpecKitCommand(), Get-CurrentBranch(), Get-FeaturePathsEnv(), Get-InvokeSeparator(), Get-NormalizedPriority(), Get-Python3Command() (+8 more)

### Community 5 - "Workflow Inputs & Gates"
Cohesion: 0.13
Nodes (15): inputs, integration, spec, speckit_review_plan_verdict, speckit_review_spec_verdict, default, prompt, type (+7 more)

### Community 6 - "Constitution & Task Phases"
Cohesion: 0.15
Nodes (10): Constitution Semantic Versioning (MAJOR/MINOR/PATCH), speckit-constitution skill, Sync Impact Report, Template Resolution Stack (resolve-template.ps1), Constitution Template, Checkpoint, Phase 2: Foundational (Blocking Prerequisites), Phase N: Polish & Cross-Cutting Concerns (+2 more)

### Community 7 - "Checklist & Implement Skills"
Cohesion: 0.20
Nodes (10): Append-Only Checklist Files (CHK### IDs), Dynamic Clarifying Questions (Q1-Q5), Requirement Quality Dimensions, speckit-checklist skill, Checklist Traceability Requirement (>=80% items referenced), Checklist Status Gate (read-only), Ignore File Verification, Phase-by-Phase Task Execution (TDD, [P] parallel) (+2 more)

### Community 8 - "Feature Branch Naming"
Cohesion: 0.39
Nodes (4): ConvertTo-AsciiLower(), ConvertTo-CleanBranchName(), ConvertTo-UnicodeWords(), Get-BranchName()

## Knowledge Gaps
- **26 isolated node(s):** `Specification Analysis Report`, `Semantic Models (requirements inventory, task coverage mapping)`, `Checklist Traceability Requirement (>=80% items referenced)`, `Dynamic Clarifying Questions (Q1-Q5)`, `Append-Only Checklist Files (CHK### IDs)` (+21 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 70 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `Project Constitution (constitution.md)` connect `Analyze & Clarify Skills` to `Plan & Spec Templates`, `Constitution & Task Phases`, `Checklist & Implement Skills`?**
  _High betweenness centrality (0.078) - this node is a cross-community bridge._
- **Are the 2 inferred relationships involving `speckit-specify skill` (e.g. with `Extension Hooks Protocol (.specify/extensions.yml)` and `Feature Specification Template`) actually correct?**
  _`speckit-specify skill` has 2 INFERRED edges - model-reasoned connections that need verification._
- **What connects `Specification Analysis Report`, `Semantic Models (requirements inventory, task coverage mapping)`, `Checklist Traceability Requirement (>=80% items referenced)` to the rest of the system?**
  _26 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `Analyze & Clarify Skills` be split into smaller, more focused modules?**
  _Cohesion score 0.08502024291497975 - nodes in this community are weakly interconnected._
- **Why does `speckit-specify skill` connect `Analyze & Clarify Skills` to `Plan & Spec Templates`, `Constitution & Task Phases`?**
  _High betweenness centrality (0.074) - this node is a cross-community bridge._
- **Should `Plan & Spec Templates` be split into smaller, more focused modules?**
  _Cohesion score 0.11857707509881422 - nodes in this community are weakly interconnected._
- **Why does `Feature Specification Template` connect `Plan & Spec Templates` to `Analyze & Clarify Skills`?**
  _High betweenness centrality (0.072) - this node is a cross-community bridge._