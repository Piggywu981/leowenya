# The driver's shader heap: reserving its address space

A NVIDIA driver setting, `0x001ABC0F`, is the number of bytes of virtual address
space the driver reserves up front for its shader heap. Its default is
`0x00000000`: the heap grows as shaders are handed to it. CNF-Larp's README sets
it to `0x40000000` (1 GiB) for both the game and the runtime that hosts it, to
keep the driver from growing the heap while a title is submitting at a high
frame rate.

This note records the setting and how to apply it. The 1 GiB figure is theirs;
nothing here has measured a frame time with it, so treat the size as their
report rather than a measurement of ours.

## What it changes

The driver keeps the shaders a process creates in a heap of its own. With the
default the heap is extended as the title's shaders arrive; that extension takes
the driver's own locks at a moment the runtime cannot choose, which is the
window the fork's README points at. Reserving the address space up front means
the extension has nothing left to do. Address space is not memory: the
reservation costs nothing until pages of it are used.

## How to apply it

The setting is per application, and the process that creates the device is the
runtime's, not the title's. So it has to be added for **both** executables.

1. NVIDIA Profile Inspector, v3.0.2.3 or newer
   (`https://github.com/Orbmu2k/nvidiaProfileInspector/releases`).
2. Top left, **new**, name the profile.
3. Beside the search box, click the sort icon (three horizontal bars), then tick
   every box so that the driver's unknown settings are shown.
4. Search for `0x001abc0f` and change `0x00000000` to `0x40000000`.
5. **Add application** (green button) → the title's own `.exe`.
6. **Add application** again → this runtime's `victory.exe`.
7. **Apply changes**.

Deleting the profile, or setting the value back to `0x00000000`, undoes it.

## Where it came from

CNF-Larp (`https://git.gtahub.st/recklessfish/CNF-Larp/`), its README's
"Important Steps", which cites the setting as NVIDIA-confirmed in the driver
release discussion at
`https://forums.guru3d.com/threads/610-88-whql-game-driver-available.461197/page-9`.
