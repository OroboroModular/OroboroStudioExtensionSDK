# Security and trust

Extensions are other people's code running inside a music program that holds someone's work.
This is what Studio promises its users, and so what you can rely on and must respect.

## The sandbox

- An extension is a WebAssembly module, run by an interpreter inside Studio. It has its own
  memory and can't see Studio's.
- Its only way out is the `oro` API. Studio refuses to load a module that imports anything
  else (WASI included).
- So an extension **cannot**: read or write files (beyond its package's `assets/` and its own
  stored values), open network connections, start programs, load native code, or read the
  clipboard.
- Its **devices** (the `audio` permission) run on Studio's audio thread, each in an instance of
  the module of its own: they get their block of sound and notes, their parameters and state,
  the transport, and nothing else (no requests, no messages, no files once they play, no clock
  but their frames). Their memory can't grow while they play. Each block has a fuel budget: a
  device that runs out or traps is bypassed for good and Studio says so; the rest plays on.
- Studio runs extensions on Windows, macOS and Linux, not on iPad.
- Each call has an instruction budget. A module that loops for ever or traps is stopped at
  once; Studio tells the user and carries on. The project is untouched.

## Permissions

Declared in the manifest, shown to the user before they switch the extension on, and enforced
on every request.

| Permission | Lets it | The worst it can do |
|---|---|---|
| (none) | Add commands, hear events, store 1 MB | Waste some CPU each frame |
| `ui` | Draw in its own views; get keys and the pointer while a view has them | Show something misleading in its own view. It can't draw over Studio, and never sees keys typed elsewhere |
| `project.read` | Read the project's structure | Learn track, device and clip names (and send them on, if it also has `session`) |
| `project.edit` | Run Studio's project tools | Change or empty the project. Every change is an undo step, and nothing is saved until the user saves |
| `session` | Send bytes to the same extension on other Studios in the session | Flood up to its rate limit; send bad data to its own other copies |
| `audio` | Devices in tracks' chains; set their parameters and state from their cards | Make a loud or unpleasant sound where the user put its device; use up to its fuel of every block |

## What Studio does not protect against

- **A malicious extension with `project.edit`** can wreck an open project (undoably).
- **CPU**: an extension may use up to its budget every frame until it is switched off.
- **Confusing views**: an extension's view could imitate a dialog. It gets no keys unless
  the user clicked into it, and Esc always returns the keyboard.
- **Review**: API 1 has no signing and no library of checked extensions. Users should install
  only what they trust. A signed library, as Oroboro Modular has for modules, is planned.

## Session messages

- A message carries the extension's id. A Studio delivers it only to that extension, and
  only if its user switched it on. Nobody receives an extension's messages unasked.
- Messages travel encrypted, as all session traffic does. A guest's messages go through the
  session's host, so the host's Studio could read them; Oroboro's relay can't.
- **Your extension must treat every message as hostile input.** It comes from another
  person's computer, running who knows what build of your extension. Check lengths, ranges
  and state before acting. A message must never be able to make your extension edit the
  project in a way its user didn't ask for.

## For extension authors

- Ask for the fewest permissions you can.
- Don't put secrets in a package: anyone can unzip it.
- State your licence in the manifest. If you include GPL code, your extension is GPL: ship its
  source (as Doom Deathmatch does, in the OroboroStudioExtensions repository).

## Reporting a problem

A way out of the sandbox is a security bug in Studio. Report it to Oroboro privately rather
than in public.
