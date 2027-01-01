# 005 — Fullscreen on Windows

Use desktop fullscreen on the primary monitor. The windowed and borderless options use a resizable client area with decorations enabled or disabled respectively. A resolution command returns to windowed mode.

During the RTX 3060 smoke test, switching to exclusive fullscreen via winit 0.30.13 failed with DISP_CHANGE_FAILED. The library asserted during the switch and again during cleanup, aborting the process. Desktop fullscreen avoids changing the physical monitor video mode. Revisit exclusive switching only with a recoverable backend and a monitor that supports the requested mode.
