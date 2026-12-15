# TCL NXTPAPER 70 Pro

David's current phone, and the first target device for this app.

- Chip: MediaTek Dimensity 7300 (4 big Cortex-A78 cores at 2.5 GHz,
  4 small A55 cores)
- Graphics: Mali-G615 MC2
- RAM: 8 GB LPDDR4X, memory pipe about 34 GB/s
- Battery: 5,200 mAh, Android 16

## What it pushes

- Inference is a CPU story on this chip. llama.cpp's graphics paths
  target Adreno and desktop cards; on Mali the CPU wins, and there is
  no llama.cpp backend for MediaTek's NPU.
- 1B to 2B at Q4: roughly 10 to 20 tok/s (estimate).
- 4B at Q4 (2.71 GB file): roughly 5 to 9 tok/s (estimate; no direct
  benchmark of this exact chip was found, the range is set from the
  memory math and same-class chips).
- Ceiling: the 4B class. An 8B file plus context plus the app does
  not fit 8 GB with room to live.

## Notes

- Virtual RAM expansion does not help inference; it is storage-backed
  swap, far too slow for weights.
- The fit estimator in 02-model-store uses this page as its data
  source for this device.
