# Benchmark & Execution-Evidence Notes (`tools/bench`)

These userspace scripts evaluate post-boot throughput and per-SM execution
coverage, complementing rather than replacing in-OS diagnostic readbacks
([`tools/ssdiag/README.md`](../ssdiag/README.md),
[`docs/faq.en.md#ssdiag`](../../docs/faq.en.md#ssdiag)).

## Evidence & Comparability Boundaries

- **Stock counts:** Different SKUs—even on the same silicon die—ship with
  different factory SM, memory, and power configurations. Only a verified
  active-SM increase above the same physical card's own stock baseline
  constitutes a core-count change; cross-SKU or cross-die differences do not
  evidence core recovery.
- **Enumeration vs. validated computation:** Pre-boot handoff logs do not
  establish in-OS retention, and topology readbacks, driver binding, reported
  SM counts, or bare SM-ID sightings show enumeration rather than defect-free
  execution. `cuda_sm_probe.py` verification
  ([#544](https://github.com/physicsdolphin/nv-uefi-unlocker/pull/544),
  [#658](https://github.com/physicsdolphin/nv-uefi-unlocker/pull/658)) checks
  per-launch SM coverage, block stability, and exact per-lane arithmetic,
  clearing `exceeds_baseline` whenever verification or optional
  restricted-stream control checks fail
  ([#658](https://github.com/physicsdolphin/nv-uefi-unlocker/pull/658)).
  **Limits:** passing at a card's stock SM count
  ([#544](https://github.com/physicsdolphin/nv-uefi-unlocker/pull/544))
  validates stock execution coverage rather than additional active cores, and
  per-launch coverage does not prove simultaneous full-chip residency or
  sustained soak stability.
- **Matched baseline comparability:** Valid throughput comparisons require
  before/after measurements on the same physical card, library/accumulator
  path, and power/clock envelope, using clock-normalized rates
  ([`docs/theoretical-uplift.en.md`](../../docs/theoretical-uplift.en.md)) when
  power limits constrain boost clocks. Post-unlock absolutes lacking a matched
  locked baseline, or runs across mismatched power profiles or modified
  configurations, do not establish valid multipliers.
- **Performance-only results:** Base unlock removes the issue-rate throttle on
  clamped Tensor paths while leaving unclamped FP32 SIMT at factory full rate
  ([`docs/faq.en.md#unlock-matrix`](../../docs/faq.en.md#unlock-matrix),
  [`docs/faq.en.md#gain`](../../docs/faq.en.md#gain)). Rising Tensor throughput
  with an essentially flat FP32 control evidences issue-rate unlock on existing
  stock SMs rather than recovered cores, and benchmark outputs without in-OS
  diagnostic readback or per-SM verification remain performance-only results.
