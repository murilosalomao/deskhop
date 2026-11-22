# deskhop

A software KVM written in Rust: share one mouse and keyboard across multiple computers over the local network.

Move your pointer past the edge of one screen and it continues on the next computer's screen. Keystrokes go to whichever machine the pointer is currently on, no matter which computer the physical keyboard is plugged into.

> **Status:** planning. No code yet.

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
- **Two-layer architecture** so new platforms are cheap to add:
  - `deskhop-core`: protocol, networking, screen layout, edge-transition logic. OS-agnostic.
  - `deskhop-platform`: input capture and injection behind a Rust trait. Starts with a Windows implementation only.

## Development plan

Each step ends in something you can run and observe.

Legend: ✅ **DONE** · 🟡 **IN PROGRESS** · ⏭️ **SKIPPED**

### Phase 1: Local capture and injection
- ✅ **DONE 2026-11-21** ~~**1.1 Event logger.** Using `rdev`, print every mouse move, click, scroll, and key press. *Done when:* events show up in the terminal.~~
- ✅ **DONE 2026-11-21** ~~**1.2 Injection.** A program that moves the mouse and types text by itself. *Done when:* it works reliably on Windows.~~
  - Finding: the logger also sees events injected by our own program. The destination machine will need a way to ignore its own injected events, otherwise forwarding them back creates a feedback loop (Phase 3).
  - Pending idea: read the current cursor position (needs the Win32 `GetCursorPos` call, i.e. `unsafe`), to be done together with the platform trait.

### Phase 2: Basic networking
- ✅ **DONE 2026-11-21** ~~**2.1 TCP echo.** Client and server using the standard library (`std::net`, blocking I/O with threads); one machine sends a text message, the other prints it.~~ Verified between two Windows notebooks. `tokio`/async is deferred until there is a real need for it.
- 🟡 **IN PROGRESS** **2.2 Event protocol.** Define a `Message` enum (MouseMove, Click, Scroll, Key) and serialize it with `serde`.
  - ✅ **DONE 2026-11-21**: `Message` enum with `MouseMove` and `Text`, serialized as JSON lines; server decodes each line and ignores invalid ones (tested on localhost).
  - Pending: add click, scroll, and key variants; decide whether to switch from JSON to a binary format (`bincode`) if size or speed matters.
- **2.3 Raw remote control.** Machine A captures events, machine B injects them, with a hotkey to toggle. No screen edges yet. *Milestone: one mouse controls two computers.*

### Phase 3: Screen transitions (the core of the project)
- **3.1 Geometry discovery.** Each machine reports its screen resolutions and DPI scaling.
- **3.2 Fixed layout.** Hard-coded `A | B`. Crossing the right edge of A hands control to B, and vice versa.
- **3.3 Exclusive capture.** While control is on the other machine, lock the local pointer and suppress local events.
- **3.4 Keyboard follows mouse.** Keys go to the active machine, including from a keyboard plugged into the client (bidirectional communication).

### Phase 4: Daily-use features
- **4.1 Key remapping.** Configurable mappings and media keys.
- **4.2 Config file.** TOML layout supporting three or more screens, including external monitors.
- **4.3 Security.** TLS with `rustls` and pairing via code or pre-shared key.
- **4.4 Resilience.** Auto-reconnect, start on boot, run as a background service with a tray icon.

### Phase 5: Optional extras
- Shared clipboard (text, then images).
- Automatic discovery on the LAN (mDNS).
- Login screen and UAC support (privileged service).
- Drag and drop files between machines.

### Phase 6: macOS support
- Implement the platform trait with `CGEventTap` / `CGEventPost`.
- Handle Accessibility and Input Monitoring permissions.
- Cmd/Ctrl and Option/Alt mapping.
- Known limitation to document: Secure Input blocks key capture in password fields.

## Testing notes

- A VM can validate protocol, networking, and transition logic, but only if the hypervisor's mouse/keyboard integration is disabled and the VM uses bridged networking. Otherwise the hypervisor itself forwards input and hides bugs.
- The guest should log every received event with a timestamp so you can prove input arrived over the network.
- A second physical machine is the most reliable test setup.
- A VM cannot validate macOS-specific behavior.

## Risks to watch early

- **Latency.** Measure from step 2.3 onward.
- **Ghost cursor / flicker** when hiding or locking the local pointer (step 3.3 is the hardest).
- **Security.** Without authentication and encryption, anyone on the network could inject keystrokes.
- **Corporate machines.** Input hooks look like a keylogger to EDR/antivirus tools; check IT policy before running on a work computer.

## Prior art

- [Deskflow](https://github.com/deskflow/deskflow) / Synergy
- [Input Leap](https://github.com/input-leap/input-leap) (Barrier fork)
- Mouse Without Borders (Windows only)
- Logitech Flow (Logitech devices only)

## Credits and name

The name **deskhop** is borrowed from [DeskHop](https://github.com/hrvach/deskhop) by [hrvach](https://github.com/hrvach), an open source hardware project (Raspberry Pi Pico) that switches a keyboard and mouse between computers. Full credit for the name goes to that project.

This repository is unrelated to it: it is an independent, software-only implementation written in Rust, shares no code with it, and is not affiliated with or endorsed by its author. It is a personal learning project and is not published as a package.
