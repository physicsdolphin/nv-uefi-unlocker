from __future__ import annotations

import csv
import json
import re
import statistics
from pathlib import Path


ROOT = Path(r"E:\Workspace\nVidia_UEFI_Unlock")
EV = ROOT / "deploy" / "evidence" / "quadro-opengl-ab-20270102"
WORKLOADS = [
    "baseline_flat_tris",
    "smooth_lines_960k",
    "polymode_wire_640k",
    "twosided_lit_640k",
    "cad_twosided_smooth_wire",
]


def read_text(path: Path) -> str:
    blob = path.read_bytes()
    if blob.startswith((b"\xff\xfe", b"\xfe\xff")):
        return blob.decode("utf-16", errors="replace")
    return blob.decode("utf-8-sig", errors="replace")


def parse_ssdiag(path: Path) -> dict:
    result: dict = {}
    for line in read_text(path).splitlines():
        s = line.strip()
        match = re.search(
            r"SS: FEAT_PLM=(\S+)\s+SS0=(\S+)\s+SS1=(\S+)\s+READOUT_1=(\S+)", s
        )
        if match:
            result["feat_plm"], result["ss0"], result["ss1"], result["readout_1"] = (
                match.groups()
            )
        if s.startswith("QUADRO "):
            q = re.search(r"QUADRO (\S+)=(\S+).*READOUT_0 (\S+)=(\S+)", s)
            if q:
                result["quadro_offset"], result["quadro"] = q.group(1), q.group(2)
                result["quadro_readout_offset"], result["quadro_readout"] = (
                    q.group(3),
                    q.group(4),
                )
        if s.startswith("RECONF="):
            result["reconf"] = re.search(r"RECONF=\[([^\]]+)\]", s).group(1).split(", ")
            result["ovr"] = re.search(r"OVR=\[([^\]]+)\]", s).group(1).split(", ")
        if s.startswith("total: "):
            result["tpc_line"] = s
            m = re.search(r"(\d+)/(\d+) TPC active = (\d+)/(\d+) SM", s)
            if m:
                (
                    result["tpc_active"],
                    result["tpc_total"],
                    result["sm_active"],
                    result["sm_total"],
                ) = (int(v) for v in m.groups())
        if s.startswith("VERDICT "):
            result["verdict"] = s
        if s.startswith("CANARY:"):
            result["canary"] = s
        if s.startswith("GPC0 "):
            result["gpc0_line"] = s
    return result


def parse_cuda(path: Path) -> dict:
    text = read_text(path)
    result: dict = {}
    m = re.search(r"^driver_sm_count=(\d+)", text, re.M)
    if m:
        result["driver_sm_count"] = int(m.group(1))
    m = re.search(r"^distinct_smid_count=(\d+)\s+range=(\S+)", text, re.M)
    if m:
        result["distinct_smid_count"] = int(m.group(1))
        result["smid_range"] = m.group(2)
    return result


def stat_block(values: list[float]) -> dict:
    return {
        "n": len(values),
        "runs": values,
        "mean": round(statistics.mean(values), 3),
        "median": round(statistics.median(values), 3),
        "stdev_sample": round(statistics.stdev(values), 3) if len(values) > 1 else None,
        "cv_pct": round(statistics.stdev(values) / statistics.mean(values) * 100.0, 3)
        if len(values) > 1
        else None,
        "min": min(values),
        "max": max(values),
        "range": round(max(values) - min(values), 3),
    }


def parse_phase(phase: str) -> dict | None:
    phase_dir = EV / phase
    runs = sorted(phase_dir.glob("bench-run*.json"))
    if not runs:
        return None
    payloads = []
    for path in runs:
        payloads.append(json.loads(read_text(path)))
    if not payloads:
        return None
    renderers = sorted({p.get("renderer") for p in payloads})
    versions = sorted({p.get("version") for p in payloads})
    fbos = sorted({p.get("fbo") for p in payloads})
    tris = sorted({p.get("tris") for p in payloads})
    workloads = {}
    for name in WORKLOADS:
        fps = [float(p[name]["fps"]) for p in payloads if name in p]
        ms = [float(p[name]["ms_per_frame"]) for p in payloads if name in p]
        mprims = [float(p[name]["mprims_per_s"]) for p in payloads if name in p]
        workloads[name] = {
            "fps": stat_block(fps),
            "ms_per_frame": stat_block(ms),
            "mprims_per_s": stat_block(mprims),
        }
    gpu_errors = None
    errors_path = phase_dir / "gpu-errors.txt"
    if errors_path.exists():
        m = re.search(r"^gpu_error_events=(\d+)", read_text(errors_path), re.M)
        if m:
            gpu_errors = int(m.group(1))
    return {
        "status": "complete",
        "boot": json.loads(read_text(phase_dir / "boot.json")),
        "benchmark_runs": len(payloads),
        "renderer": renderers,
        "opengl_version": versions,
        "fbo": fbos,
        "tris_per_batch": tris,
        "state_pre": parse_ssdiag(phase_dir / "ssdiag-pre.txt"),
        "state_post": parse_ssdiag(phase_dir / "ssdiag-post.txt"),
        "cuda_pre": parse_cuda(phase_dir / "cuda-sm-pre.txt"),
        "cuda_post": parse_cuda(phase_dir / "cuda-sm-post.txt"),
        "gpu_error_events": gpu_errors,
        "workloads": workloads,
        "raw_files": [p.name for p in runs],
    }


unlocked = parse_phase("unlocked")
stock = parse_phase("stock")
comparison = {"status": "pending_stock_phase" if stock is None else "complete"}
if unlocked is not None and stock is not None:
    comparison["status"] = "complete"
    comparison["workloads"] = {}
    for name in WORKLOADS:
        u = unlocked["workloads"][name]["fps"]
        s = stock["workloads"][name]["fps"]
        comparison["workloads"][name] = {
            "unlocked_mean_fps": u["mean"],
            "stock_mean_fps": s["mean"],
            "mean_speedup": round(u["mean"] / s["mean"], 2),
            "unlocked_median_fps": u["median"],
            "stock_median_fps": s["median"],
            "median_speedup": round(u["median"] / s["median"], 2),
            "unlocked_over_stock_pct": round((u["mean"] / s["mean"] - 1.0) * 100.0, 1),
        }

analysis = {
    "title": "RTX 3090 24 GB GA102 — upstream OpenGL Quadro-path A/B (unlocked vs factory stock)",
    "date": "2027-01-02",
    "protocol": {
        "benchmark_script": "bench_opengl_quadro.py",
        "benchmark_script_source": "https://github.com/hawtmale-oss/ga102-3080ti-research/blob/main/benchmarks/bench_opengl_quadro.py",
        "benchmark_script_sha256": "84e16f594d8b72b5fc29da372c50fddad9125fac40317a513163297d7db59070",
        "benchmark_script_unmodified": True,
        "fbo": "1920x1080",
        "tris": 640000,
        "line_primitives": 960000,
        "warmup_frames_per_workload": 5,
        "timed_iterations_per_workload": 30,
        "process_runs_per_phase": 5,
        "targeted_workloads": [
            "smooth_lines_960k",
            "twosided_lit_640k",
            "cad_twosided_smooth_wire",
        ],
        "control_workloads": [
            "baseline_flat_tris",
            "polymode_wire_640k",
        ],
        "control_note": "baseline_flat_tris is an aliased flat-triangle control; polymode_wire_640k was already QUADRO in the GA102 stock readout and is a control for the poly-mode path.",
    },
    "published_reference": {
        "source": "repo/nv-uefi-unlocker-main/docs/evidence/tu106-1f07/quadro-409654-20261229/README.md and release notes 2.3.0-rc6",
        "ga102_rtx3080ti_reference": {
            "GL_LINE_SMOOTH": 27.95,
            "GL_LIGHT_MODEL_TWO_SIDE": 25.68,
            "combined_wireframe": 30.50,
        },
        "note": "Reference only; the RTX 3090 A/B is measured by this test in the guest's own two boots.",
    },
    "phases": {
        "unlocked": unlocked,
        "stock": stock if stock is not None else {"status": "pending_user_reboot_and_rerun"},
    },
    "comparison": comparison,
}

(EV / "analysis.json").write_text(
    json.dumps(analysis, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
)

with (EV / "analysis.csv").open("w", encoding="utf-8-sig", newline="") as handle:
    writer = csv.writer(handle)
    writer.writerow(
        [
            "phase",
            "workload",
            "n",
            "mean_fps",
            "median_fps",
            "stdev_fps",
            "cv_pct",
            "min_fps",
            "max_fps",
        ]
    )
    for phase_name, phase_data in (("unlocked", unlocked), ("stock", stock)):
        if phase_data is None:
            continue
        for name in WORKLOADS:
            fps = phase_data["workloads"][name]["fps"]
            writer.writerow(
                [
                    phase_name,
                    name,
                    fps["n"],
                    fps["mean"],
                    fps["median"],
                    fps["stdev_sample"],
                    fps["cv_pct"],
                    fps["min"],
                    fps["max"],
                ]
            )
    if comparison.get("status") == "complete":
        for name in WORKLOADS:
            c = comparison["workloads"][name]
            writer.writerow(
                [
                    "speedup",
                    name,
                    "",
                    c["mean_speedup"],
                    c["median_speedup"],
                    "",
                    "",
                    "",
                    "",
                ]
            )

print(f"wrote {EV / 'analysis.json'}")
print(f"wrote {EV / 'analysis.csv'}")
print("unlocked_present", unlocked is not None, "stock_present", stock is not None)
if unlocked is not None:
    for name in WORKLOADS:
        fps = unlocked["workloads"][name]["fps"]
        print("unlocked", name, fps["mean"], fps["median"], fps["cv_pct"])
if comparison.get("status") == "complete":
    for name in WORKLOADS:
        print("speedup", name, comparison["workloads"][name])
