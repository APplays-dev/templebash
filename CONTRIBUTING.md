# Contributing to templebash

Thank you for helping. Bug reports, ideas, documentation fixes and code are all welcome. Everyone here follows the [Code of Conduct](CODE_OF_CONDUCT.md).

## Report a bug

1. Look through the [known limits](docs/known-limits.md) and the [open issues](https://github.com/imhasnainizhar/templebash/issues) first.
2. Open one issue for each bug.
3. Say which version you use (`templebash --version`), your system, and your shell.
4. Write the steps that show the bug, what you expected and what happened. A screenshot helps with anything you can see.

Remove keys, tokens and private paths from logs, settings and screenshots before you post them.

**Security problems:** do not put the details in a public issue. Open an issue that only says you found a security problem, and the maintainer will arrange a private way to send the rest.

## Suggest a feature

Open an issue and describe the problem before the solution. [rules/scope.md](rules/scope.md) lists what templebash leaves out on purpose, such as accounts, cloud sync, and AI features of its own.

For anything larger than a small fix, wait for a yes in the issue before you write the code.

## Labels

| Label | Meaning |
|---|---|
| `bug`, `enhancement`, `documentation`, `question` | What kind of issue it is |
| `severity: high`, `severity: medium`, `severity: low` | How much a bug hurts |
| `platform: linux`, `platform: windows`, `platform: macos` | It happens only on that system |
| `area: …` | The part of the app, such as `area: start screen` or `area: agents` |
| `good first issue`, `help wanted` | A good place to start |

The maintainer sets the labels.

## Set up

[Build from source](docs/install.md#build-from-source) lists what you need. Then:

```sh
cargo build --locked -p tb-app
./target/debug/templebash
```

[docs/architecture/overview.md](docs/architecture/overview.md) explains the crates. [rules/index.md](rules/index.md) lists what users can rely on.

## Rules for a pull request

1. **One subject.** Keep it small. Two fixes are two pull requests.
2. **Small commits.** Each one is a complete step that builds.
3. **Follow the rules in `rules/`.** If you change a behavior on purpose, change its rule in the same pull request.
4. **Test what you fix.** A bug fix comes with a test that fails without it. Test what a user can see, not how the code does it.
5. **Keep all three systems working.** Say which ones you tried by hand.
6. **No network code and no tracking.** templebash itself never goes online. Only the programs a user starts do.
7. **Never show or log secrets.** That includes the values of keys, headers and environment variables.
8. **No `unsafe` code.** The workspace forbids it.
9. **Explain a new dependency.** Say why it is needed. Its license must allow use in an MIT project.
10. **Update the documentation.** Add a line to [CHANGELOG.md](CHANGELOG.md) for a change users notice, and fix the page in `docs/` that describes it.

Run these before you open it. CI runs the same checks on Linux, Windows and macOS:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked --no-fail-fast
```

In the description, say what changes for the user and why, and link the issue. Add a screenshot if it changes how something looks.

## Using AI

Almost all of templebash is written by Claude, so code written with AI is welcome. The same rules apply to it:

- You are responsible for what you send. Run it, and be able to say what it changes and why.
- Say in the pull request that you used AI, and for what.
- Do not send bug reports that an AI wrote and you did not check.

### Let other agents review the work

You do not have to read every line yourself. A good way to work is to read the AI's summary for the overview, and let independent review agents check what the main agent made:

1. **Build.** The main agent writes the change and its tests, and runs the checks above.
2. **Review.** Start fresh agents that did not write the code. Give them the diff and the rules in `rules/`, and let them only read. One can look for bugs and security problems, another for code that is hard to maintain.
3. **Fix.** The main agent fixes what they find. Then run the checks again, and have the fixes reviewed too.
4. **Overview.** Read the summary: what changed, what was tested, what the reviewers found, and what is still open. Look at the code itself where the summary is unclear or the change is risky, such as anything that handles secrets or the user's files.

The reviewers must be separate from the main agent, because an agent that checks its own work tends to miss its own mistakes. Put the summary and the findings you did not fix in the pull request.

templebash is built this way, with Scico Mode from the [Scico plugin](https://github.com/imhasnainizhar/scico-plugin) for Claude Code: a Captain plans and hands out the work, agents build it, and separate read-only agents review it. You can use Scico or any other tool that keeps the reviewers independent.

## License

Your contribution is published under the [MIT License](LICENSE) of this project. Send only work that you have the right to share, including text art and images.
