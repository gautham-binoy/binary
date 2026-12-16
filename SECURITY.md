# Security Policy

## Scope & Threat Model

**Binary** allows a paired Android device to execute configured dock items, shortcuts, media/workspace actions, and remote pointer/keyboard input on your Linux host.

- **Wi-Fi mode**: Binds a WebSocket server on port `57421` (`0.0.0.0`) intended for trusted local networks (LAN). Only enable the host service when on a trusted network, or turn the service **Off** from the Linux GUI / system tray when not in use.
- **USB AOA mode**: Communicates over a physical USB cable via Android Open Accessory.

## Reporting a Vulnerability

If you discover a security issue (for example, unintended command execution, buffer/framing bugs in USB AOA or WebSocket parsing, or privilege escalation in udev/desktop rules):

1. Please **do not** open a public issue with exploit details.
2. Contact the maintainer privately via GitHub Security Advisories (`Security -> Advisories -> Report a vulnerability`) on `gautham-binoy/binary`.
3. Include steps to reproduce, affected version/commit, and suggested remediation if known.
