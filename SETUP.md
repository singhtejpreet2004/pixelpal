# Getting PixelPal running

Two ways in. Pick based on whether you'd rather install an app or build one.

|  | [Install the app](#option-a--install-the-app-easiest) | [Build from source](#option-b--build-from-source) |
|---|---|---|
| Time | ~2 minutes | ~20 minutes the first time |
| You need | Apple Silicon Mac | Mac + Xcode tools + Rust + Node |
| Updates | wait for a new `.dmg` | `git pull && pnpm build` |
| Works on Intel Macs | no | yes |

---

## Before anything: you need Claude Code

**PixelPal is a companion to [Claude Code](https://claude.com/claude-code), the
command-line tool. It is not for the Claude desktop app.**

Everything that makes the pet *react* — parachuting in when a session starts,
thinking, working, celebrating, panicking — comes from Claude Code's hook
system, which the desktop app has no equivalent of. Without Claude Code
installed and signed in, PixelPal will launch, look adorable, and respond to
nothing at all.

Check you have it:

```bash
claude --version
```

If that prints a version, you're set. If it says "command not found", install
Claude Code first — PixelPal has nothing to mirror until you do.

---

## Option A — install the app (easiest)

1. Download `PixelPal_0.2.0_aarch64.dmg`.
2. Open it, drag **PixelPal** into **Applications**.
3. Launch it from Applications.

### If macOS refuses to open it

You'll likely see *"PixelPal cannot be opened because Apple cannot check it for
malicious software."*

That warning is honest and you should understand it rather than just clicking
past it: this app is signed with a self-signed certificate, not an Apple
Developer ID, because notarization requires a paid Apple membership. macOS
therefore cannot vouch for who built it. You are trusting the person who sent
it to you.

To open it anyway: **right-click PixelPal in Applications → Open → Open.**
macOS remembers the exception, and every launch after that is a normal
double-click.

> **Apple Silicon only.** The `aarch64` in the filename means Apple Silicon
> (M1/M2/M3/M4). On an Intel Mac, use Option B.

---

## Option B — build from source

Slower once, then arguably nicer: an app you compile yourself carries no
quarantine flag, so macOS never shows you the warning above at all.

### 1. Install the toolchain

```bash
xcode-select --install                                            # Apple's compilers
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh    # Rust
brew install node pnpm                                            # Node + pnpm
```

`xcode-select` opens a dialog and takes a few minutes. Rust asks you to pick an
option — press Enter for the default. Open a new terminal afterwards so `cargo`
is on your `PATH`.

### 2. Build it

```bash
git clone https://github.com/singhtejpreet2004/pixelpal.git
cd pixelpal
pnpm install
pnpm build
```

The first build compiles a few hundred Rust crates and takes a while. Later
builds are fast.

### 3. Install it

```bash
open target/release/bundle/dmg/
```

Drag **PixelPal** into **Applications** and launch it.

To run it in development mode instead, with hot-reloading:

```bash
pnpm dev
```

---

## First launch: THE HIRING PROCESS

The first time PixelPal opens, it runs a one-time onboarding flow. Take the two
minutes — it is the app introducing itself, and it explains each permission at
the moment it asks for it rather than in a wall of text up front.

1. **Boot screen** — click to start.
2. **The drop** — your new hire parachutes onto your real desktop.
3. **Casting call** — pick one of six characters. The rejected ones sulk.
4. **Paperwork** — four permission quests, described below. *Every one is
   skippable*, and each can be re-run later from the menu bar.
5. **Sparring** — a short interactive tutorial: poke it, press W, hit it, drag it.
6. **Graduation** — confetti, and it offers to open Claude Code for you.

### What each permission actually buys

| Quest | What it enables | If you skip it |
|---|---|---|
| **Watch the terminal** | Installs Claude Code hooks, so the pet mirrors your session | The pet never reacts to Claude. This is the main one. |
| **Give me a voice** | macOS notifications when Claude finishes or needs you | No banners; the bubble and animation still work |
| **Let me type** | Accessibility + Input Monitoring: the whip types into your session, and `W` works from any app | No prompt injection, no W quick-draw. The pet still gets hit. |
| **Link the MCP server** | Lets Claude talk *to* the pet — make it speak, change its mood, celebrate | Claude can't address the pet directly |

Nothing is asked for at launch, nothing is asked for twice, and **no data leaves
your machine** — there is no telemetry, no analytics, no network calls.

---

## Using it

- **Hover the pet** → three pixel buttons: change character, pick a weapon, system info.
- **Drag it** anywhere. Its position is remembered.
- **Poke it twice** quickly → it gets irritated.
- **Press `W`** → quick-draw a weapon. Press again to cycle. Auto-disarms after 5 seconds.
- **Click it while armed** → strike. Melee weapons type a demand into your live Claude Code session.
- **The menu bar** (your character's face) → show/hide, switch character, arm a weapon, mute, launch at login, re-run onboarding, quit.
- **⌥⌘P** → summon or hide the pet from anywhere.

There are also easter eggs. Try saying "please" to Claude, or shaking the pet.

---

## Troubleshooting

**The pet never reacts to Claude Code.**
Check the hooks installed: menu bar → *Claude Code* → the item should read
"Reinstall hooks", not "Install hooks…". Open *system info* from the hover
buttons — `HOOKS` should say `INSTALLED`. If it says `STALE — REINSTALL`, the
installed shim is older than the app; reinstall the hooks.

**"could not find the `claude` CLI"**
PixelPal looks in `~/.local/bin`, `~/.claude/local`, `~/.bun/bin`,
`/opt/homebrew/bin` and `/usr/local/bin`. If your `claude` lives somewhere else,
symlink it into one of those.

**The whip doesn't type anything.**
It needs either tmux, or Accessibility permission (quest 3). Without both, it
falls back to copying the demand to your clipboard so you can paste it. Check
*system info* and re-run the Accessibility quest from the menu bar.

**`W` does nothing.**
That needs Input Monitoring, granted alongside Accessibility in quest 3. Turn it
on from the menu bar: *Keyboard-aware (hop + W quick-draw)*.

**I want to see the onboarding again.**
Menu bar → *Claude Code* → *Run the hiring process again…*

**I want it gone.**
Menu bar → *Claude Code* → *Remove hooks*, then quit and drag the app to the
Trash. Its saved state lives in `~/Library/Application Support/PixelPal/` and
`~/.pixelpal/`; delete those to leave no trace.

---

## Reporting something broken

Much of this app cannot be covered by automated tests — permission dialogs,
keystroke injection, the global key tap and the overlay's rendering all need a
human. So bug reports are genuinely valuable. Please include:

- What you did, what you expected, what happened
- What *system info* says (the hover buttons → the `i` icon)
- Whether you granted or skipped each permission
- Your macOS version and whether you're on Apple Silicon or Intel
