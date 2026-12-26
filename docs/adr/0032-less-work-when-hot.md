# ADR 0032: Engines do less when the system says that the computer is hot

Date: 2026-12-26. Status: accepted. Adds to how engines give way ([ADR 0029](0029-engines-give-way.md)).

## Context

Deep reviews of many games keep the processor busy for hours ([ADR 0031](0031-deep-reviews.md)). Half of the engines at a
low priority leave the computer cool enough most of the time, but not on a lap, in the sun, or with a fan full of dust.
NFR-SAFE-01 asks for less work when the system reports that it is too hot. The workspace forbids unsafe code.

## Decision

- **The system decides what is hot, not a temperature.** Each processor has another limit, and only the system knows
  when it slows the processor down.

  | System | What it says | Hot |
  | --- | --- | --- |
  | macOS | `NSProcessInfo.thermalState` | "Serious" or "critical", from which on Apple asks programs to do less |
  | Windows | [Thermal zones](https://learn.microsoft.com/en-us/windows-hardware/design/device-experiences/examples--requirements-and-diagnostics), read through WMI | A zone is throttled for thermal reasons |
  | Linux | Cooling devices, and the [counters of Intel's processors](https://docs.kernel.org/admin-guide/thermal/intel_thermal_throttle.html), both in `/sys` | The processor is held back to cool it, or was since the last look |

- **In the background one engine goes on** instead of half of them, as while the live analysis thinks. The others stop
  after the position that they are at.
- **The live analysis takes half of its threads.** A search that is running begins again with them, and the next ones
  begin with them.
- **A game that the player waits for still gets all engines**, because it takes a few seconds.
- **It counts for a minute after the last sign.** Otherwise the engines would heat the computer up again at once.
- **The system is asked at most every ten seconds, and only while engines work**, on a thread of its own. Nobody waits
  for its answer. If it can't tell, everything goes on as before.

## Alternatives

- **Reading temperatures:** `sysinfo` can, but on Windows only as an administrator, and nobody knows the limit.
- **Pausing the background:** the player would find their games as they were. One engine makes little heat.
- **Asking all the time:** a program that does nothing should not wake the processor.
- **Measuring how much slower the engines get:** the live analysis, another program and the power saver look the same.

## Consequences

- `wmi` is new on Windows. `objc2-foundation` was in the app on macOS already.
- AMD's processors protect themselves without telling Linux, so nothing changes there unless the computer's firmware has
  cooling devices for the processor.
- While the computer is hot, the reviews take longer than was said.
