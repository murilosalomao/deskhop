# deskhop

A software KVM written in Rust: share one mouse and keyboard across multiple computers over the local network.

Move your pointer past the edge of one screen and it continues on the next computer's screen. Keystrokes go to whichever machine the pointer is currently on, no matter which computer the physical keyboard is plugged into.

> **Status:** early development, Windows only. Two Windows machines can already share one mouse: the pointer crosses the screen edge into the other machine, and mouse movement, clicks and scrolling follow it. The keyboard does not follow the pointer yet (Phase 3.5).
>
> **Security warning:** there is no authentication or encryption yet (planned for Phase 4.3). The receiver injects whatever input arrives on its port, so anyone who can reach that port can control the machine. Only run it on a network you trust, and stop it when you are not using it.

## Goals

- Arrange screens freely (e.g. laptop + external monitor + a second laptop side by side).
- Pointer crosses screen edges seamlessly between machines.
- Keyboard input follows the pointer, including from a keyboard attached to any of the machines.
- Low latency on a LAN (target: under ~10 ms).
- Encrypted and authenticated transport.

## Design decisions

- **Transport: local network (TCP/UDP), not Bluetooth.** Bluetooth is for connecting a peripheral to a computer; between computers it has poor latency, awkward pairing, and OS limits on acting as a HID device.
- **Language: Rust.** Direct access to native OS APIs, no garbage-collector pauses, single small binary.
- **Windows first.** Development starts with two Windows machines. macOS support comes later (Phase 6), because it needs a real Mac to test and has extra permission requirements.
- **Layered architecture** so new platforms are cheap to add:
  - `deskhop-core`: the protocol (`Message`), screen geometry (`Layout`) and the pointer hand-off state machine (`Switcher`). No operating system calls, and unit tested.
  - `deskhop-platform`: everything that talks to the operating system: translating `rdev` events to messages, listing monitors, Windows Raw Input, placing the cursor. Windows only today; a trait to abstract it will come with macOS support (Phase 6).
  - `deskhop-app`: the window that shows the screens (the layout editor, Phase 3.4).

## Trying it

You need Rust and two Windows machines on the same network. On the machine that will be controlled (the receiver):

```powershell
cargo run -p deskhop-platform --example remote_receiver -- 0.0.0.0:4244
```

Windows Firewall will ask whether to allow it; allow the network type you are on. Then, on the machine that has the mouse (the sender), with the receiver's IP address:

```powershell
cargo run -p deskhop-platform --example edge_sender -- 192.168.1.50:4244
```

By default the receiver's screens are placed against the right side of the sender's screens: push the pointer against the right edge to cross, and against the left edge of the receiver's screen to come back. To place them elsewhere, add the position of their top-left corner on the sender's desktop, for example `192.168.1.50:4244 300,1080` to put them below a monitor that starts at (0, 0) and is 1080 pixels tall. Press **ScrollLock** at any time to force the pointer back (emergency exit); **Ctrl+C** stops the program.

Never run the sender against a receiver on the same machine: the receiver's injected events would be captured and sent again, forever.

The layout editor window does the same and lets you arrange the screens by dragging. With the receiver's address it connects, shows the real monitors of both machines, and the pointer crosses following the layout you drag, live:

```powershell
cargo run -p deskhop-app -- 192.168.1.50:4244
```

Without an address it opens as an offline preview. While testing, `DESKHOP_AUTO_EXIT_SECONDS` makes the program quit by itself after that many seconds, which also gives the mouse back if something goes wrong:

```powershell
$env:DESKHOP_AUTO_EXIT_SECONDS = "30"; cargo run -p deskhop-app -- 192.168.1.50:4244
```

## Development plan

Each step ends in something you can run and observe. Click a step to see its details.

Legend: ✅ done · 🟡 in progress · ⬜ planned

### Phase 1: Local capture and injection

<details>
<summary>✅ <s><b>1.1</b> Event logger</s></summary>

<sub><i>done on Nov. 21st, 2026</i></sub>

Using `rdev`, print every mouse move, click, scroll, and key press. *Done when:* events show up in the terminal.

</details>

<details>
<summary>✅ <s><b>1.2</b> Injection</s></summary>

<sub><i>done on Nov. 21st, 2026</i></sub>

A program that moves the mouse and types text by itself. *Done when:* it works reliably on Windows.

- Finding: the logger also sees events injected by our own program. The destination machine will need a way to ignore its own injected events, otherwise forwarding them back creates a feedback loop (Phase 3).
- Pending idea: read the current cursor position (needs the Win32 `GetCursorPos` call, i.e. `unsafe`). Done in 3.4c as `cursor_pos()`.

</details>

### Phase 2: Basic networking

<details>
<summary>✅ <s><b>2.1</b> TCP echo</s></summary>

<sub><i>done on Nov. 21st, 2026</i></sub>

Client and server using the standard library (`std::net`, blocking I/O with threads); one machine sends a text message, the other prints it. Verified between two Windows notebooks. `tokio`/async is deferred until there is a real need for it.

</details>

<details>
<summary>✅ <s><b>2.2</b> Event protocol</s></summary>

<sub><i>done on Nov. 22nd, 2026</i></sub>

A `Message` enum (MouseMove, Click, Scroll, Key) serialized with `serde`. `Message` covers mouse move, buttons, wheel, and keys (letters, digits, space), serialized as JSON lines. The core has its own `Key` and `MouseButton` types, so it does not depend on `rdev`; `deskhop-platform` translates between the two. Invalid messages are ignored instead of crashing the receiver.

- Follow-up: modifier keys (Shift, Ctrl, Alt) and the rest of the keyboard are not in the protocol yet.
- Follow-up: JSON is readable and fast enough for now; revisit a binary format (`bincode`) only if measurements show a need.

</details>

<details>
<summary>✅ <s><b>2.3</b> Raw remote control</s></summary>

<sub><i>done on Nov. 29th, 2026</i></sub>

Machine A captures events, machine B injects them, with a hotkey to toggle. No screen edges yet. *Milestone: one mouse controls two computers.*

`remote_sender` and `remote_receiver` examples: one mouse and keyboard controlling a second Windows notebook over Wi-Fi (clicks, drags, typing). ScrollLock toggles forwarding (starts OFF); superseded by `edge_sender` in 3.3. `TCP_NODELAY` and single-write messages keep movement smooth, and the network write runs on its own thread, fed by a channel, so a slow network cannot freeze the local input hook.

- Known limitation: coordinates are absolute, so the pointer is offset when the two screens have different resolutions (Phase 3.1).
- Follow-up: stuck input. If forwarding is turned off while a mouse button or key is held, the receiver never gets the release and keeps it pressed (reproduced with the left mouse button: the next movement becomes a drag). Fix: track pressed keys/buttons on the sender and send a release for each when forwarding turns off; the receiver should also release everything when the connection drops.
- Follow-up: the sender exits when the connection is lost; automatic reconnection comes in Phase 4.4.
- Follow-up: the channel between hook and network thread is unbounded. If the network stalls, stale mouse moves pile up; consider dropping old `MouseMove` messages (never key or button events).
- Never run the sender against a receiver on the same machine: the receiver's injected events would be captured and sent again, forever.

</details>

### Phase 3: Screen transitions (the core of the project)

<details>
<summary>✅ <s><b>3.1</b> Geometry discovery</s></summary>

<sub><i>done on Nov. 29th, 2026</i></sub>

Each machine reports its screen resolutions and positions. `Monitor` type and `Message::Hello` in the core; `list_monitors()` asks Windows for every monitor and its position on the virtual desktop (the first `unsafe` code, confined to one function); sender and receiver exchange a `Hello` right after connecting. Verified between two notebooks: 2 monitors (2560x1080 + 1920x1080, the second offset by 264 px) and 1 monitor (1366x768).

- Finding: `rdev::display_size()` only reports the primary monitor, so the real monitor list needs the Win32 API.
- Later: handle changes after the connection is established, such as either machine changing its resolution or scaling, or adding/removing monitors. Likely approach: each side re-sends its monitor list (a new `Hello`/update message) when the OS signals a display change.

</details>

<details>
<summary>✅ <s><b>3.2</b> Fixed layout</s></summary>

<sub><i>done on Nov. 29th, 2026</i></sub>

Hard-coded `A | B`. Scope adjusted: the layout math lives in `deskhop-core` (`layout` module: `bounds`, `Layout::enter_remote`/`leave_remote`, unit tested, including a test that a crossing never bounces straight back), and the sender detects the crossing and prints `ENTER`/`LEAVE`. The real hand-off moved to 3.3, because it cannot work without relative movement and exclusive capture: Windows clamps the cursor at the screen edge, so absolute positions stop changing there.

- Decision: when the screens have different heights, the vertical position is clamped to the remote height (option B). Refine later: block crossing where the screens do not overlap (option A) or scale proportionally (option C).
- Finding: the low-level mouse hook can report positions outside any screen (for example `y` above the top of a monitor) when the pointer is pushed against an edge, so absolute hook coordinates are not fully reliable near edges.
- Limitation: only a layout with the remote machine to the right of the local one (lifted by 3.4d).

</details>

<details>
<summary>✅ <s><b>3.3</b> Exclusive capture and real hand-off</s></summary>

<sub><i>done on Nov. 29th, 2026</i></sub>

While control is on the other machine, lock the local pointer, suppress local events, and track relative movement to move the remote pointer. Verified between two notebooks: pushing the pointer against the right edge enters the receiver, the local pointer freezes, the mouse (movement, buttons, wheel) drives the remote pointer, and pushing back against the receiver's left edge returns to the local screen. ScrollLock is now only an emergency exit that forces the pointer back.

- How it works: `deskhop-core::switcher::Switcher` is a pure state machine (`local_moved` / `raw_moved` return an `Action`); the platform layer supplies the events: the input hook (`rdev::grab`, which swallows events) for the position at the edge, and Windows Raw Input (`watch_raw_mouse`) for relative movement; `set_cursor_pos` puts the local pointer back on return. The receiver is unchanged: it just receives absolute `MouseMove` positions in its own coordinates.
- Finding: when mouse events are swallowed, the hook keeps reporting the frozen position (it does not accumulate movement), so it cannot be used to measure relative movement. Raw Input keeps reporting real movement, even against a screen edge.
- Follow-up: sensitivity is a constant (`SENSITIVITY = 1.0`, raw counts to remote pixels). Make it configurable, and consider pointer acceleration.
- Follow-up: Raw Input also reports devices that send absolute positions (touch screens, remote desktop, some VMs); ignore those (check the absolute-movement flag).
- Follow-up: if the pointer is forced back (ScrollLock) or the connection drops while a button is held, the receiver keeps it pressed (same stuck-input problem as in 2.3).
- Follow-up: `edge_sender` duplicates the connection/handshake code of `remote_sender`; move it into the library. Done in 3.4e: `Session` in the platform layer.

</details>

<details>
<summary>🟡 <b>3.4</b> Layout editor (UI)</summary>

A window that shows every connected screen, like the Windows display settings: the local monitors stay fixed, the remote machine's monitors can be dragged (with snapping to edges), and small dots show the live pointer. Built with `egui`/`eframe` (pure Rust, immediate mode) in the same program as the sender: the window runs on the main thread while the input hook and Raw Input threads feed shared state.

- Prerequisite in the core: generalize `Layout`. Today the remote machine can only sit to the right, top-aligned. The new model places every monitor of both machines in one shared coordinate space, so the remote machine can be on any side and at any offset, and the pointer crosses between neighbouring *monitors* (this also settles the "option A" refinement of 3.2: no crossing where screens do not touch).
- ✅ ~~3.4a (U1): an egui window that draws the local monitors from `list_monitors`, scaled to fit. No network.~~ <sub><i>done on Nov. 29th, 2026</i></sub>
- ✅ ~~3.4b (U2): show the remote monitors and make them draggable, with snapping to the edges of the local monitors.~~ <sub><i>done on Nov. 29th, 2026</i></sub> The snapping logic is `snap_to_edges` in the core (pure and unit tested): it picks the nearest position that touches a local screen without overlapping any, aligning edges when they are close. The remote screen is still a fixed 1366x768 placeholder (it will come from the `Hello` message), and dragging does not change how the pointer crosses yet (3.4d).
- ✅ ~~3.4c (U3): draw the local pointer as a small dot, live.~~ <sub><i>done on Nov. 29th, 2026</i></sub> `cursor_pos()` in the platform layer (Win32 `GetCursorPos`) is queried every frame and drawn with the same coordinate conversion as the monitors; the window asks egui for a new frame every 16 ms so the dot keeps following the pointer.
  - Note: the window and `list_monitors` run in the same process, so their coordinates agree. If the Windows display scaling is not 100%, the sender's hook may see different coordinates than the window; check this when the two are integrated.
- ✅ ~~3.4d (U4)~~ <sub><i>done on Nov. 29th, 2026</i></sub> Verified between two notebooks, with the receiver to the right (the default), below a monitor, and across a gap where the screens do not touch (it does not cross there). Pushing slowly and quickly both cross, so relying on the hook's overshoot works. Generalize `Layout` and `Switcher` in the core, with unit tests, and make `edge_sender` use them. The remote screens get a position in the same coordinate space as the local ones; crossing becomes a geometric question: the pointer enters when its reported position (the hook reports the position the mouse *tried* to reach, past the edge) lands on a remote screen, and leaves when the remote pointer lands on a local screen. The remote machine can then be on any side and at any offset, with several monitors, and it can only be crossed into where the screens touch. The position of the remote screens comes from a command line argument for now.
- ✅ ~~3.4e: integrate the sender into `deskhop-app`, so dragging the remote screen in the window changes how the pointer crosses, live.~~ <sub><i>done on Nov. 29th, 2026</i></sub> Verified between two notebooks: crossing, coming back, ScrollLock, and moving the remote screen in the window all work. The sender logic moved into `Session` (`deskhop-platform`: handshake, network thread, input hook, raw mouse), shared by the window and the `edge_sender` example; the remote screens now come from the receiver's `Hello`. Changing the layout always puts the pointer back on the local machine. If the connection drops, the hook stops swallowing input instead of exiting.
  - Finding: the window library (`winit`) resets Windows' Raw Input registration when its event loop starts (it registers the mouse with `RIDEV_REMOVE`), which silenced our raw mouse observer when the connection was created before the window: the pointer entered the receiver, froze locally, and could not move or come back. The connection is now created after the window system is up.
  - Finding: the first version of the emergency exit lived only in the input hook, and it did not work inside the window. A thread that polls the ScrollLock key (`GetAsyncKeyState`) now gives the pointer back independently of the hook, and the log only showed that path firing, so the hook may not be seeing ScrollLock inside the window. Understand why before relying on the hook for the keyboard (3.5).
  - Safety net for tests: `DESKHOP_AUTO_EXIT_SECONDS`.
- 3.4f (U5): also show the remote pointer, and save the layout to a file (this also delivers part of 4.2).

</details>

<details>
<summary>⬜ <b>3.5</b> Keyboard follows mouse</summary>

Keys go to the active machine, including from a keyboard plugged into the receiver (bidirectional communication).

- 3.5a: extend the protocol with modifiers and more keys (Shift, Ctrl, Alt, Enter, Backspace, arrows...).
- 3.5pre: before swallowing the keyboard, find out why the input hook did not see ScrollLock inside the window (see the findings of 3.4e), and keep an emergency exit that does not depend on the hook (the ScrollLock polling thread).
- 3.5b: while the pointer is remote, the hook swallows and forwards the keyboard. The emergency key (ScrollLock, configurable since many laptops lack it) is always the first thing the hook checks, before anything is swallowed or forwarded, and is never sent to the receiver; it forces the pointer back to this machine. Ctrl+Alt+Del and a lost connection are further ways out.
- 3.5c: track pressed keys/buttons on the sender and send a release for each when the pointer returns (fixes the stuck-input follow-ups of 2.3 and 3.3).
- 3.5d: the reverse direction: a keyboard plugged into the receiver. The receiver captures its keys and sends them up the same connection (including the emergency key).

</details>

### Phase 4: Daily-use features

<details>
<summary>⬜ <b>4.1</b> Key remapping</summary>

Configurable mappings and media keys.

</details>

<details>
<summary>⬜ <b>4.2</b> Config file</summary>

TOML layout supporting three or more screens, including external monitors. (Saving the layout from the editor, 3.4f, already covers the basic case.)

</details>

<details>
<summary>⬜ <b>4.3</b> Security</summary>

TLS with `rustls` and pairing via code or pre-shared key.

</details>

<details>
<summary>⬜ <b>4.4</b> Resilience</summary>

Auto-reconnect, start on boot, run as a background service with a tray icon.

</details>

### Phase 5: Optional extras

<details>
<summary>⬜ <b>5.x</b> Ideas</summary>

- Shared clipboard (text, then images).
- Automatic discovery on the LAN (mDNS).
- Login screen and UAC support (privileged service).
- Drag and drop files between machines.

</details>

### Phase 6: macOS support

<details>
<summary>⬜ <b>6.x</b> macOS port</summary>

- Implement the platform trait with `CGEventTap` / `CGEventPost`.
- Handle Accessibility and Input Monitoring permissions.
- Cmd/Ctrl and Option/Alt mapping.
- Known limitation to document: Secure Input blocks key capture in password fields.

</details>

## Testing notes

- A VM can validate protocol, networking, and transition logic, but only if the hypervisor's mouse/keyboard integration is disabled and the VM uses bridged networking. Otherwise the hypervisor itself forwards input and hides bugs.
- The guest should log every received event with a timestamp so you can prove input arrived over the network.
- A second physical machine is the most reliable test setup.
- A VM cannot validate macOS-specific behavior.

## Risks and known limitations

- **Security.** Without authentication and encryption (Phase 4.3), anyone on the network who can reach the receiver can inject keystrokes and mouse input.
- **Locking yourself out.** While the pointer is on the other machine, local input is swallowed. The keyboard is still local today, and ScrollLock always forces the pointer back; keep an emergency exit in every step that swallows more input (see 3.5b).
- **Latency.** Measured by feel so far (smooth over Wi-Fi); a real measurement is still to do.
- **Corporate machines.** Input hooks look like a keylogger to EDR/antivirus tools; check IT policy before running on a work computer.

## Prior art

- [Deskflow](https://github.com/deskflow/deskflow) / Synergy
- [Input Leap](https://github.com/input-leap/input-leap) (Barrier fork)
- Mouse Without Borders (Windows only)
- Logitech Flow (Logitech devices only)

## License

[MIT](LICENSE).

## Credits and name

The name **deskhop** is borrowed from [DeskHop](https://github.com/hrvach/deskhop) by [hrvach](https://github.com/hrvach), an open source hardware project (Raspberry Pi Pico) that switches a keyboard and mouse between computers. Full credit for the name goes to that project.

This repository is unrelated to it: it is an independent, software-only implementation written in Rust, shares no code with it, and is not affiliated with or endorsed by its author. It is a personal learning project and is not published as a package.
