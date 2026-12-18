---
name: gogo-windows-startup-costs
description: "Measured 2026-11-12 on the user's PC (RTX 4070): where a gogo program's start goes on Windows per wgpu backend; the example host uses wgpu's slow default; the renderer's shader costs 66 ms on DX12 at every start"
metadata:
  type: project
---

Startup on Windows, measured 2026-11-12 with a throwaway release probe, NO
window (wgpu 30.0.1, RTX 4070), ms, warm runs:

| backend | Instance::new | request_adapter | request_device | UiRenderer::new | sum |
|---|---|---|---|---|---|
| DX12 | 19 | 252 | 78 | 66 | 415 |
| Vulkan | 266 | 7 | 44 | 3 | 320 |
| GL | 182 | 0.4 | 100 | 4.5 | 288 |
| wgpu default (all) | 300 | 236 | 39 | 3 | 575 |

- First run after a cold start is slower: DX12 752, Vulkan 428, GL 431.
- `UiRenderer::new` (one shader, two pipelines) is 66 ms on DX12 EVERY
  start (the shader is compiled each time); 3-5 ms on Vulkan/GL once the
  driver has cached it, 65-80 ms the first time.
- `TextEngine::new` with one font: 0.3 ms. `load_system_fonts`: 21 ms (72
  families), not on the start path. A page start is ~0.1 ms: gogo-ui is not a startup cost.
- The user's own benchmark WITH a window (same day): winit+DX12 398,
  Vulkan 595, GL 329, CPU drawing 59, wgpu default 857. With a window DX12
  beats Vulkan (Claude's reading: Vulkan's swapchain), so DX12 is the pick
  on Windows.
- `examples/window` in the repo calls
  `InstanceDescriptor::new_without_display_handle()` and sets no backend =
  wgpu's default, the slowest row. FanRust's `headless::instance(None)`
  does the same on the PC unless WGPU_BACKEND is set.

FanRust itself, WITH its window (same day, the user asked for it): release
builds of `fanrust-desktop`, backend carried by the existing build switch
`FANRUST_BACKEND` (no source change; `--backend dx12|vulkan|gles` does the
same at run time). Median of 5 starts, ms on the app's own boot clock
(`FANRUST_BOOT ... at N ms` lines):

| build | window | gpu instance | gpu device | gpu pipelines | main up | first gpu frame |
|---|---|---|---|---|---|---|
| current code (wgpu default, ends on Vulkan) | 38 | 322 | 623 | 635 | 898 | 906 |
| DX12 | 38 | 59 | 377 | 465 | 487 | 508 |
| Vulkan | 39 | 277 | 342 | 353 | 612 | 620 |
| OpenGL | 39 | 210 | 335 | 348 | 381 | 396 |

- On Vulkan ~260 ms pass between "gpu adopted" and "main up" that DX12
  (22 ms) and OpenGL (32 ms) do not have (Claude's reading: the Vulkan
  swapchain). DX12 spends 88 ms on pipelines at every start (11-13 ms on
  the other two, cached by the driver).
- The first start of a freshly built exe is slower (953 / 952 / 568 ms;
  1256 for current code).
- The five programs are in `FanRust\build\startup\` (`fanrust_before`,
  `_default` = the same bytes, `_dx12`, `_vulkan`, `_opengl`), with
  `measure1.log`; scripts in that session's scratchpad are gone by now.
  Measuring recipe: start the exe with stderr to a file, wait for
  `FANRUST_BOOT first gpu frame`, then `CloseMainWindow()` (it closes
  cleanly).

**Why:** the user asked (2026-11-12) what gogo can do to start faster on a
PC after benchmarking SDL against winit.

DONE for FanRust the same day (user: "make directx default with fallback",
FanRust docs/DECISIONS.md D126): Windows starts on Direct3D 12 alone when no
backend is named (`starts_on_dx12_alone` in crates/shell/src/lib.rs; a named
backend, WGPU_BACKEND and `--shot` runs keep their start), and starts again
with every backend when that gives no GPU (`--dx12-refuse-test` checks it).
After: first frame 514 ms (922 before). The numbers are in FanRust
docs/PERF.md, "Boot on a Windows PC, per wgpu backend". The gogo example
host still uses wgpu's default.

**How to apply:** Claude's other suggestions, told to the user, NOT agreed:
(1) the gogo example host picks DX12 on Windows too; (2) keep the
renderer's shader compile off the path to the first frame, or compile it
faster or ahead of time; (3) show the window's background early, or a CPU
renderer for the draw list (also gives pictures with no GPU, tracker
FanRust/docs/todo-ai-dev.md AD9). Measure again before quoting these
numbers for another PC.

Index line before the index was compacted on 2026-11-22:
[gogo startup costs on Windows](gogo-windows-startup-costs.md) - measured 2026-11-12: wgpu default = slowest (the example host uses it), DX12 ~400 ms with a window, the renderer's shader = 66 ms on DX12 every start; gogo-ui itself ~0.1 ms; suggestions not agreed
