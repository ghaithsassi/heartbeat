#!/usr/bin/env python3
"""Real-time AD8232/heartbeat monitor.

Reads the ESP32 serial protocol (S,<mV> / B,<bpm>,<ib> / L,<0|1>) and draws
a scrolling ECG trace + live BPM.

Usage:
    pip install pyserial matplotlib
    python tools/monitor.py --port /dev/ttyUSB0
    python tools/monitor.py --port COM5 --window 8
"""

import argparse
import serial


def parse_line(line: str):
    """Return (kind, payload) or None."""
    line = line.strip()
    if not line or line.startswith("#"):
        return None
    parts = line.split(",")
    tag = parts[0]
    try:
        if tag == "S":
            return ("sample", float(parts[1]))
        if tag == "B":
            return ("beat", int(parts[1]))
        if tag == "L":
            return ("lead", int(parts[1]) == 1)
    except (ValueError, IndexError):
        return None
    return None


def main():
    import matplotlib
    import numpy as np
    from matplotlib import animation, pyplot as plt

    ap = argparse.ArgumentParser()
    ap.add_argument("--port", required=True)
    ap.add_argument("--baud", type=int, default=115200)
    ap.add_argument("--window", type=float, default=10.0, help="visible seconds")
    ap.add_argument("--fps", type=int, default=30)
    args = ap.parse_args()

    ser = serial.Serial(args.port, args.baud, timeout=0)

    samples_hz = 256
    n = int(args.window * samples_hz)  # rolling buffer length
    y = np.zeros(n)

    state = {"bpm": 0, "lead_off": False, "idx": 0}

    fig, (ax_ecg, _) = plt.subplots(
        2, 1, figsize=(12, 5), gridspec_kw={"height_ratios": [3, 0.6]}
    )
    ax_ecg.set_ylabel("mV")
    ax_ecg.set_title("AD8232 heartbeat")
    (line,) = ax_ecg.plot([], [], color="tab:red", lw=1.2)
    info_ax = fig.add_subplot(212)
    info_ax.axis("off")
    info_text = info_ax.text(
        0.01, 0.6, "BPM: --    leads: OK", fontsize=16, family="monospace"
    )

    def read_incoming():
        """Drain serial buffer into the rolling buffer."""
        while True:
            line = ser.readline()
            if not line:
                break
            parsed = parse_line(line.decode(errors="replace"))
            if parsed is None:
                continue
            kind, payload = parsed
            if kind == "sample":
                y[state["idx"] % n] = payload
            elif kind == "beat":
                state["bpm"] = payload
            elif kind == "lead":
                state["lead_off"] = payload

    def update(frame):
        read_incoming()
        # take the last n samples, oldest..newest, newest on the right edge
        idx = np.arange(state["idx"] - n + 1, state["idx"] + 1) % n
        line.set_xdata(np.arange(n))
        line.set_ydata(y[idx])
        ax_ecg.set_ylim(-400, 400)
        txt = f"BPM: {state['bpm'] or '--'}    leads: {'OFF!' if state['lead_off'] else 'OK'}"
        info_text.set_text(txt)
        info_text.set_color("red" if state["lead_off"] else "black")
        state["idx"] += 1
        return (line, info_text)

    ani = animation.FuncAnimation(
        fig, update, interval=int(1000 / args.fps), blit=False, cache_frame_data=False
    )
    try:
        plt.show()
    finally:
        ser.close()


if __name__ == "__main__":
    main()
