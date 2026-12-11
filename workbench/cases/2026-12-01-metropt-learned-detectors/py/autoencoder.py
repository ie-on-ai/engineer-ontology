"""Train an autoencoder on normal hours and score other hours by how badly it reproduces them.

Called from R (scripts/03-detectors.R, mp_autoencoder). The folder given holds shapes.csv (name, rows, cols)
and, for each name, NAME.f32: a little-endian float32 matrix, row-major. "fit" is the training matrix
(already imputed and scaled in R); every other matrix is scored and written as NAME.score.f32 (one float32
per row: the mean squared reconstruction error).

Network: inputs -> 16 -> 6 -> 16 -> inputs, tanh between layers, linear output; mean squared error; Adam,
learning rate 0.001, 300 passes over the training rows in batches of 64. One CPU thread, fixed seed,
deterministic algorithms, so two runs give the same scores.

Usage: python autoencoder.py FOLDER SEED
"""
import csv
import os
import sys

import numpy as np
import torch


def read(folder, name, rows, cols):
    a = np.fromfile(os.path.join(folder, name + ".f32"), dtype="<f4")
    if a.size != rows * cols:
        raise ValueError(f"{name}: {a.size} values, expected {rows} x {cols}")
    return a.reshape(rows, cols)


def main(folder, seed):
    torch.set_num_threads(1)
    torch.use_deterministic_algorithms(True)
    torch.manual_seed(seed)
    np.random.seed(seed)
    with open(os.path.join(folder, "shapes.csv"), newline="") as h:
        shapes = [(r["name"], int(r["rows"]), int(r["cols"])) for r in csv.DictReader(h)]
    mats = {n: read(folder, n, r, c) for n, r, c in shapes}
    x = torch.from_numpy(mats["fit"].copy())
    p = x.shape[1]
    net = torch.nn.Sequential(torch.nn.Linear(p, 16), torch.nn.Tanh(), torch.nn.Linear(16, 6), torch.nn.Tanh(),
                              torch.nn.Linear(6, 16), torch.nn.Tanh(), torch.nn.Linear(16, p))
    opt = torch.optim.Adam(net.parameters(), lr=0.001)
    g = torch.Generator().manual_seed(seed)
    for _ in range(300):
        order = torch.randperm(x.shape[0], generator=g)
        for i in range(0, x.shape[0], 64):
            b = x[order[i:i + 64]]
            opt.zero_grad()
            loss = torch.mean((net(b) - b) ** 2)
            loss.backward()
            opt.step()
    net.eval()
    with torch.no_grad():
        for n, _, _ in shapes:
            if n == "fit":
                continue
            m = torch.from_numpy(mats[n].copy())
            err = torch.mean((net(m) - m) ** 2, dim=1).numpy().astype("<f4")
            tmp = os.path.join(folder, n + ".score.f32.part")
            err.tofile(tmp)
            os.replace(tmp, tmp[:-5])


if __name__ == "__main__":
    main(sys.argv[1], int(sys.argv[2]))
