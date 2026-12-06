---
name: repository-maintenance
description: Maintain PATINGOG documentation, CI workflows, releases, and contributor experience.
---

# Repository maintenance skill

Use this skill when changing repository structure, GitHub Actions, development containers, documentation, or release processes.

## Workflow

1. Read the README, contributing guide, code of conduct, security policy, and relevant docs.
2. Keep workflows least-privilege and avoid exposing secrets in logs.
3. Pin action versions consistently and review third-party actions before introducing them.
4. Keep CI aligned with actual workspace targets and supported platforms.
5. Update contributor instructions when commands or project structure change.
6. Never claim that an artifact is a signed installer or production-ready package unless the workflow actually creates and verifies it.
