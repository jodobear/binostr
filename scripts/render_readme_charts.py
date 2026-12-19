#!/usr/bin/env python3
"""Render README figures from committed results. Docs-only dependency: Matplotlib 3.10.1."""

import json
from pathlib import Path

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt

from record_criterion_run import ensure_same_run_contract

ROOT = Path(__file__).resolve().parents[1]
OUTPUT = ROOT / "docs/figures"
COLORS = ("#2563eb", "#c2410c", "#15803d")


def load(path):
    return json.loads((ROOT / path).read_text())


def save(figure, name, description):
    figure.savefig(
        OUTPUT / name,
        metadata={"Date": None, "Creator": "scripts/render_readme_charts.py", "Description": description},
        bbox_inches="tight",
    )
    path = OUTPUT / name
    path.write_text("\n".join(line.rstrip() for line in path.read_text().splitlines()) + "\n")
    plt.close(figure)


def transport():
    report = load("results/transport/comparison.json")
    rows = [row for row in report["rows"] if row["scenario"] == "mixed"]
    fig, ax = plt.subplots(figsize=(8, 3.4), layout="constrained")
    for index, (codec, label) in enumerate((("cbor_packed", "Packed CBOR"), ("msgpack", "MessagePack"))):
        values = [next(row["comparison"]["tcp_byte_savings_percent"] for row in rows if row["codec"] == codec and row["compression"] == mode) for mode in ("off", "reset", "takeover")]
        bars = ax.barh([y + (index - 0.5) * 0.32 for y in range(3)], values, height=0.29, label=label, color=COLORS[index])
        ax.bar_label(bars, labels=[f"{value:.2f}%" for value in values], padding=5, fontsize=10)
    ax.set_yticks(range(3), ("Compression off", "Reset both directions", "Takeover both directions"))
    ax.invert_yaxis()
    ax.axvline(0, color="#64748b", linewidth=0.8)
    ax.set_xlim(-2.7, 14)
    ax.set_xlabel("TCP byte savings vs matching JSON (%)")
    ax.legend(loc="lower right", frameon=False)
    ax.set_title("Mixed traffic: 1,000 events, three matching blocks", loc="left", fontsize=12)
    ax.spines[["top", "right"]].set_visible(False)
    save(fig, "transport-byte-savings.svg", "Source: results/transport/comparison.json. Positive saves bytes; negative costs more. Virtual TCP stream bytes, not physical wire.")


def codecs():
    paths = sorted((ROOT / "results/poi-publication/criterion-runs").glob("*.json"))
    assert len(paths) == 3
    runs = [json.loads(path.read_text()) for path in paths]
    ensure_same_run_contract(runs)
    keys = (("json", "JSON"), ("cbor_packed", "Packed CBOR"), ("msgpack", "MessagePack"))
    fig, axes = plt.subplots(1, 2, figsize=(10, 3.5), layout="constrained")
    for ax, suite, title in zip(axes, ("owned", "validated"), ("Owned decode", "Decode + ID + signature")):
        for index, run in enumerate(runs):
            intervals = []
            for key, _ in keys:
                if suite == "owned":
                    interval = next(row["interval"] for row in run["selective_access"]["measurements"] if row["path"] == key + "/full_materialize")
                else:
                    interval = next(row["validated"] for row in run["validated_ingest"]["measurements"] if row["key"] == key)
                intervals.append({field: value / 1000 for field, value in interval.items()})
            ax.errorbar(
                [row["point"] for row in intervals],
                [y + (index - 1) * 0.18 for y in range(3)],
                xerr=([row["point"] - row["lower"] for row in intervals], [row["upper"] - row["point"] for row in intervals]),
                fmt="o", capsize=3, markersize=4, color=COLORS[index], label=run["label"],
            )
        ax.set_yticks(range(3), [label for _, label in keys])
        ax.set_ylim(2.5, -0.5)
        ax.set_xlim(left=0)
        ax.set_xlabel("µs/event, lower is faster")
        ax.set_title(title, loc="left", fontsize=12)
        ax.spines[["top", "right"]].set_visible(False)
    axes[1].legend(loc="lower left", frameon=False, fontsize=9)
    fig.suptitle("Poi: three independent runs, per-run 95% confidence intervals", fontsize=12)
    revision = runs[0]["validated_ingest"]["metadata"]["git_commit"]
    save(fig, "poi-codec-confidence.svg", f"Source: results/poi-publication/criterion-runs/*.json. Same 1,000 synthetic events; source {revision}. Codec microbenchmarks, not network throughput.")


if __name__ == "__main__":
    plt.rcParams.update({"svg.fonttype": "none", "svg.hashsalt": "binostr-readme", "font.family": "DejaVu Sans", "font.size": 10})
    OUTPUT.mkdir(parents=True, exist_ok=True)
    transport()
    codecs()
    print(f"Wrote README charts with Matplotlib {matplotlib.__version__}")
