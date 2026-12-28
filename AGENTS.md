# Project documentation

Keep the root README.md current as the project evolves. When changing user-facing
behavior, defaults, workflows, supported inputs, or exports, update the relevant
README sections and corresponding documents in docs/. Review documentation as
part of each implementation batch.

Use GitHub-compatible Markdown math. Prefer built-in math commands such as
`\mathrm{MAD}` and `\arg\max` over custom operator names.

For each significant project change, bump the pre-1.0 version in `Cargo.toml`
and keep it below `1.0.0`.
