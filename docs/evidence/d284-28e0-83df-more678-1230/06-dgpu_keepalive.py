# dGPU keepalive (D#229): hold a CUDA context and submit a real kernel every 5 s,
# so Windows RTD3 sees an active client and does not park the hybrid-mode dGPU.
import time, datetime, sys
LOG = r"E:\Study_Resource\nvuu-docs\keepalive.log"

def log(msg):
    with open(LOG, "a", encoding="utf-8") as f:
        f.write(f"{datetime.datetime.now():%Y-%m-%d %H:%M:%S} {msg}\n")

t0 = time.time()
while True:
    try:
        import torch
        x = torch.ones(256, 256, device="cuda")
        log(f"START {torch.cuda.get_device_name(0)}")
        n = 0
        while True:
            (x @ x).sum().item()  # .item() forces a sync
            n += 1
            if n % 60 == 1:  # every ~5 min
                log(f"ALIVE uptime={int(time.time() - t0)}s")
            time.sleep(5)
    except Exception as e:  # driver not ready yet at boot, TDR, etc.: retry
        log(f"ERROR {e!r}; retry in 10 s")
        time.sleep(10)
