# Security Policy

## Supported versions

Until the first stable release, security fixes are developed against the latest code on the default branch. Supported release versions will be listed here after releases are published.

## Reporting a vulnerability

Please do not disclose suspected vulnerabilities in public issues or discussions.

Use GitHub's **Report a vulnerability** feature on the repository Security tab to submit a private report. Include a description and potential impact, affected commit/version/platform, safe reproduction steps, and any suggested mitigation.

The maintainers will acknowledge the report, investigate it, and coordinate a fix and disclosure. Please allow reasonable time for a response before public disclosure.

## Security design principles

- Keyboard input must never be used to collect or reconstruct typed text.
- Do not log key characters, application contents, or sensitive input.
- Request only the operating-system permissions required for the selected input backend.
- Keep audio and input processing local by default.
- Never commit credentials, signing keys, tokens, or personal data.
