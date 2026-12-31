# Henchmen

**Every mastermind needs some.** Your AIs do the work, you give the orders.

One desktop window for the AI agents on your Mac: Claude Code, Codex, any model behind an
OpenAI-style address, and a model that runs on this Mac. You talk with them in one place, say what
each may do, let them work together, and make small models of your own.

A Tauri app: Rust behind a React window. For macOS 13 or later on Apple silicon. Experimental, and
made for one person on one machine.

![A chat: Codex has written a change in a copy of its own, and Claude asks before it runs the tests](docs/images/chat.webp)

| | |
|---|---|
| ![A model in training: its loss falls step by step](docs/images/train.webp) | ![What each plan and model used, by day](docs/images/usage.webp) |
| **Models**: train one of your own on this Mac | **Usage**: what each agent used |

The pictures show made-up data.

## What it does

| Part | What you get |
|---|---|
| **Chat** | Every agent in the same window, in the folder you choose. Pictures, PDF, Word, Excel and text can go along. Answers from the web carry a number after each fact, and every quote is looked up on its page. |
| **While it works** | Say something and it reads it at its next step, or keep it for after; change it or take it back until then. An agent that is not sure asks you, with choices. Hand the work to another agent in the middle, say no and what to do instead, and let an answer you corrected teach it for next time. When you press Stop, what was not read yet stays, and only you send it. When a plan is used up, the next agent on your list goes on in the same chat (*Settings*; nobody until you choose). |
| **Rules** | Changes and commands wait for your yes. A folder can be offline: its agents get no network and no tools from outside. |
| **Team** | Agents help each other, each with a role. Those that change files work alone in a copy of the repository; you see the change, then bring it in or leave it out. In a discussion they score each other without names. |
| **By itself** | *Schedule* runs work at a set time, or reminds you once. *Watch* follows feeds, numbers and pages without tokens. *Connections* reaches outside services: practice first, and when real each one waits for your yes. |
| **Tools** | MCP tools for Claude and Codex, all off until turned on. They run in a macOS sandbox, except the browser, which cannot start in one. |
| **Models** | Download an open model, add or take away layers, width and parts, train it on your own examples, let a bigger model teach it, compare the two, and look inside. Everything happens on this Mac. |
| **Voice** | Speak instead of typing (Chinese and English may be mixed), and have answers read aloud. |
| **Phone** | See what the agents do, allow or refuse, and write to them, over Tailscale. |
| **Resources, Usage** | What the memory, processor and disk went to, and what each agent used. |

**Guide**, in the app, explains each of them step by step.

## Run it

Needs Rust 1.95 or later, Node 20 or later with pnpm, and Xcode's command line tools.

```bash
cd app
pnpm install
pnpm dev       # the app, with hot reload
pnpm bundle    # Henchmen.app, in src-tauri/target/release/bundle/macos
```

The app is not signed with an Apple Developer ID.

Before 0.4.0 it had another name. The first start copies its data over, and the old folder stays.

Agents are added in the app, under **Team → Agents**. Claude Code and Codex use the login their own
command line has; another service needs its address and your key. The local model, voice and the
model studio are set up from their pages, which say how much they download.

## With Conduit

[Conduit](https://github.com/JieWei-114/Conduit) is the other half, and optional. It holds the notes,
tasks and skills the agents read, keeps their files, and does the searching on the web. The
**Conduit** page connects the two in four steps. What waits for you here then shows on Conduit's
Overview too; of an offline folder it says only that something waits.

## What leaves this Mac

- What you write to an agent goes to whoever runs it. The local model sends nothing.
- An agent that takes over reads what was said in the chat before: so does the company that runs it.
- A search sends its words to the search engines chosen in Conduit, and opens the pages found.
- Downloads of models, voices and tools.

Keys are shown to no agent. In an offline folder only the local model can work.

## Limits

- An added tool that has begun to act cannot be forced to undo it: Stop ends the tool.
- Messages that wait to be sent are kept in memory only. Henchmen asks before it closes while there are some.
- An agent on this Mac asks you in its answer, not with choices to press.
- The browser tool runs outside the sandbox.
- The sandbox of the other added tools closes the folders you closed, the offline ones and Henchmen's own
  data. It leaves the rest open: a tool can reach the internet, and read and write your other files.
- An added tool says itself which of its parts only read, and those are not asked about. One that
  says so wrongly changes things without your yes: add only tools you trust.
- Several helpers change files at the same time only with git 2.45 or later; with an older one they
  take turns.
- A project's own settings for Claude (`.claude/settings.json`) are read only if nothing in them could
  run a program or send the conversation elsewhere. Otherwise they are left out, and the chat says so.

## Tests

```bash
cd app
pnpm test                                   # the window
cargo test --manifest-path src-tauri/Cargo.toml   # the runtime, with stand-ins for agents and models
```

The model studio's program has tests of its own, on tiny models of random numbers. They need Apple
silicon and a Python with `mlx-lm`, such as the one the studio sets up for itself:

```bash
cd app/src-tauri/studio
"$HOME/Library/Application Support/dev.vey.henchmen/studio/env/bin/python" -B test_studio.py
```

## Where things are

```
app/src/             the window (React): chat, pages, studio
app/src-tauri/src/   the runtime (Rust): agents, rules, teams, tools, watch, phone
app/src-tauri/studio the model studio (Python, MLX)
app/src-tauri/tests  tests with stand-in agents
```

The first version, an Angular and FastAPI chat over Ollama, is in the history before the rewrite.

## License

[MIT](LICENSE)
