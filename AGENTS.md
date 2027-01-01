## graphify

This project has a knowledge graph at graphify-out/ with god nodes, community structure, and cross-file relationships.

When the user types `/graphify`, use the installed graphify skill or instructions before doing anything else.

Rules:
- When graphify-out/graph.json exists, run `graphify query "<question>"` before your first grep, search or source-file read for a codebase question, and put this rule in every subagent prompt that explores code. Read raw files only for lines the graph or an earlier read already located. Use `graphify path "<A>" "<B>"` for relationships and `graphify explain "<concept>"` for focused concepts. When the answer is under a Markdown heading, `graphify section "<heading>"` prints that section's text, so the .md need not be opened. These return a scoped subgraph, usually much smaller than GRAPH_REPORT.md or raw grep output.
- Dirty graphify-out/ files are expected after hooks or incremental updates; dirty graph files are not a reason to skip graphify. Only skip graphify if the task is about stale or incorrect graph output, or the user explicitly says not to use it.
- If graphify-out/wiki/index.md exists, use it for broad navigation instead of raw source browsing.
- Read graphify-out/GRAPH_REPORT.md only for broad architecture review or when query/path/explain do not surface enough context.
- After changing project code or documents, use the Graphify skill with `. --update` to refresh the local, gitignored graph.
- In a new worktree, graphify-out/.graphify_root is missing on purpose. Run Step 1 of the Graphify skill before `. --update`, so that it scans that worktree and not the main folder.

## Ponytail

Use the installed Ponytail skill in full mode for coding tasks in this project unless the user selects another mode.

## Roles

Claude does both, in two separate sessions: the builder, and a reviewer that starts without the builder's conversation. You are the reviewer only if your task says so; otherwise you are the
builder.

**Builder**
- Writes the spec, plan, tasks, code and the tests that go with the code.
- Fixes what the reviewer reports. Never weakens or deletes a reviewer's test just to make it pass; if they disagree, the user decides.
- Is the only one that runs the app or tests against Voicemeeter, and asks the user first.

**Reviewer**
- Runs speckit-analyze after the tasks are written, and reviews the finished branch.
- Reads the spec before the code. Writes a failing test for each real gap.
- Writes the test cases before the code for anything that can open or mute the microphone, runs with administrator rights, or could damage the settings file.
- Does not change app code in a review. Never starts, closes or restarts the app, and never runs the preview or `live_*` tests.

**Both**
- Only one session changes files in a folder at a time. Commit before handing over, once the user has agreed to the commit.
- A direct request from the user counts more than these roles.

## Feature loop

When the user asks to "run the loop" for a feature whose spec is ready, the builder coordinates and starts the reviewer as a Claude worker through Orca (`orca skills get orchestration`) in the same worktree:

1. The builder runs speckit-plan and speckit-tasks.
2. The reviewer runs speckit-analyze and reports. It changes nothing.
3. The builder fixes the findings and the reviewer checks again, at most 3 rounds. If something serious is still open, ask the user.
4. Stop. Continue only when the user agrees.
5. The reviewer writes the test cases for the risky parts named under "Reviewer". The builder then runs speckit-implement.
6. The reviewer checks the result against the spec and adds missing tests. The builder fixes, at most 3 rounds.
7. Stop. The user decides about the commit and the PR.
