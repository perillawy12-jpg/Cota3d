"""Resultados calculados por programas ajenos a Cota 3D, para compararlos en las pruebas.
EPANET (con wntr), SciPy (Delaunay, Fresnel, raíces) y laspy (nubes LAS y LAZ). Escribe en crates/cota-core/tests/datos."""
import json, math, os, random, sys
import numpy as np
D = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "crates", "cota-core", "tests", "datos")
os.makedirs(D, exist_ok=True)
rng = np.random.default_rng(20261225); random.seed(7)
def save(n, o): json.dump(o, open(os.path.join(D, n), "w"))

# ---------- redes a presión: EPANET ----------
import wntr, tempfile
os.chdir(tempfile.mkdtemp())
nets = []
for k in range(40):
    w = wntr.network.WaterNetworkModel(); w.options.hydraulic.headloss = "H-W"; w.options.hydraulic.accuracy = 1e-7; w.options.hydraulic.trials = 200
    nx, ny = random.randint(2, 6), random.randint(2, 6)
    nodes, pipes = [], []
    for j in range(ny):
        for i in range(nx):
            g = 100 + random.uniform(-12, 12); q = random.uniform(0, 3.0) if random.random() < .8 else 0.0
            nodes.append(dict(id=j * nx + i + 1, x=i * 120.0, y=j * 90.0, z=g, q=q, src=0.0))
    nodes[0]["src"] = 150 + random.uniform(0, 20)
    if k % 3 == 0: nodes[-1]["src"] = 150 + random.uniform(0, 20)
    for n in nodes:
        nm = str(n["id"])
        if n["src"]: w.add_reservoir(nm, base_head=n["src"], coordinates=(n["x"], n["y"]))
        else: w.add_junction(nm, base_demand=n["q"] / 1000, elevation=n["z"], coordinates=(n["x"], n["y"]))
    pid = 1000
    def add(a, b):
        global pid
        L = math.hypot(nodes[a]["x"] - nodes[b]["x"], nodes[a]["y"] - nodes[b]["y"])
        d = random.choice([0.0632, 0.0806, 0.1036, 0.1524, 0.2032, 0.3]); c = random.choice([100, 130, 140, 150])
        pid += 1; pipes.append(dict(id=pid, a=a + 1, b=b + 1, L=L, d=d, c=c)); w.add_pipe(str(pid), str(a + 1), str(b + 1), length=L, diameter=d, roughness=c, minor_loss=0)
    for j in range(ny):
        for i in range(nx):
            if i + 1 < nx: add(j * nx + i, j * nx + i + 1)
            # se quitan algunos tramos: quedan mallas irregulares y ramales
            if j + 1 < ny and (i == 0 or random.random() < .8): add(j * nx + i, j * nx + i + nx)
    r = wntr.sim.EpanetSimulator(w).run_sim(version=2.2)
    h, q = r.node["head"].iloc[0], r.link["flowrate"].iloc[0]
    for n in nodes: n["h"] = float(h[str(n["id"])])
    for p in pipes: p["q"] = float(q[str(p["id"])]) * 1000
    nets.append(dict(nodes=nodes, pipes=pipes))
save("epanet.json", nets)

# ---------- terreno: Delaunay e interpolación de SciPy ----------
from scipy.spatial import Delaunay
from scipy.interpolate import LinearNDInterpolator
tins = []
for k in range(12):
    n = [12, 60, 400, 3000][k % 4]; o = [4.88e6, 2.07e6] if k % 2 else [0, 0]
    p = rng.uniform(0, [300, 200], (n, 2)); z = 2500 + 8 * np.sin(p[:, 0] / 40) + 6 * np.cos(p[:, 1] / 30) + rng.normal(0, .3, n)
    t = Delaunay(p); s = t.simplices; a, b, c = p[s[:, 0]], p[s[:, 1]], p[s[:, 2]]
    ar = np.abs((b - a)[:, 0] * (c - a)[:, 1] - (b - a)[:, 1] * (c - a)[:, 0]) / 2
    vol = float((ar * (z[s].mean(1) - 2490)).sum())
    f = LinearNDInterpolator(t, z); u = rng.uniform([10, 10], [290, 190], (60, 2)); v = f(u)
    # curva de nivel: longitud total de la cota 2502.5
    L = 0.0
    for tr in s:
        e = [(p[tr[i]], z[tr[i]], p[tr[(i + 1) % 3]], z[tr[(i + 1) % 3]]) for i in range(3)]
        x = [q0 + (q1 - q0) * (2502.5 - z0) / (z1 - z0) for q0, z0, q1, z1 in e if (z0 - 2502.5) * (z1 - 2502.5) < 0]
        if len(x) == 2: L += float(np.linalg.norm(x[0] - x[1]))
    tins.append(dict(p=[[float(a + o[0]), float(b + o[1]), float(c)] for (a, b), c in zip(p, z)], vol=vol, area=float(ar.sum()), curva=L,
        q=[[float(a + o[0]), float(b + o[1]), float(c)] for (a, b), c in zip(u, v) if not np.isnan(c)]))
save("terrenos.json", tins)

# ---------- clotoides: integrales de Fresnel ----------
from scipy.special import fresnel
cl = []
for k in range(40):
    R, L = float(rng.uniform(40, 800)), float(rng.uniform(15, 120))
    if L / (2 * R) > 0.6: L = R
    A = math.sqrt(R * L); s = A * math.sqrt(math.pi); S, C = fresnel(L / s)
    cl.append(dict(R=R, L=L, x=float(C * s), y=float(S * s)))
save("clotoides.json", cl)

# ---------- alcantarillado: tirante normal en tubo circular ----------
from scipy.optimize import brentq
mn = []
def area(d, y): t = 2 * math.acos(max(-1, min(1, 1 - 2 * y / d))); return d * d / 8 * (t - math.sin(t)), d * t / 2
for k in range(300):
    d = float(rng.choice([.15, .2, .25, .3, .45, .6, .9, 1.2])); S = float(rng.uniform(.0005, .15)); n = float(rng.choice([.009, .010, .013, .015])); f = float(rng.uniform(.03, .92))
    def Q(y): a, pw = area(d, y); return a * (a / pw) ** (2 / 3) * math.sqrt(S) / n
    full = math.pi * d * d / 4 * (d / 4) ** (2 / 3) * math.sqrt(S) / n; q = f * full
    y = brentq(lambda y: Q(y) - q, 1e-9 * d, .93 * d, xtol=1e-14); a, pw = area(d, y)
    mn.append(dict(d=d, s=S, n=n, q=q, y=y / d, v=q / a, tau=9810 * (a / pw) * S))
save("manning.json", mn)

# ---------- nubes de puntos: laspy ----------
import laspy
def terrain(x, y): return 2560 + .06 * x + 4 * np.sin(x / 35) + 3 * np.cos(y / 28)
N = 60000
x, y = rng.uniform(0, 200, N), rng.uniform(0, 150, N); z = terrain(x, y) + rng.normal(0, .03, N); cls = np.full(N, 2, np.uint8)
for i in range(18):  # construcciones
    cx, cy, w, h, t = rng.uniform(15, 185), rng.uniform(15, 135), rng.uniform(6, 16), rng.uniform(6, 14), rng.uniform(4, 15)
    m = (np.abs(x - cx) < w / 2) & (np.abs(y - cy) < h / 2); z[m] = terrain(cx, cy) + t + rng.normal(0, .03, m.sum()); cls[m] = 6
for i in range(90):  # árboles: parte de los puntos llega al suelo
    cx, cy, r = rng.uniform(0, 200), rng.uniform(0, 150), rng.uniform(1.5, 3.5)
    m = (np.hypot(x - cx, y - cy) < r) & (rng.random(N) < .75) & (cls == 2); z[m] += rng.uniform(1.5, 7, m.sum()); cls[m] = 5
rgb = np.stack([np.where(cls == 6, 200, 90), np.where(cls == 2, 120, 160), np.full(N, 70)], 1).astype(np.uint16)
O = np.array([4880000., 2070000., 0.])
for fmt, ver, ext, clas in [(0, "1.2", "las", True), (3, "1.2", "las", False), (7, "1.4", "las", True), (2, "1.2", "laz", True), (6, "1.4", "laz", False), (7, "1.4", "laz", True)]:
    h = laspy.LasHeader(point_format=fmt, version=ver); h.offsets = O; h.scales = [.001] * 3; l = laspy.LasData(h)
    n = N if (fmt, ext) in ((3, "las"), (6, "laz")) else 3000
    l.x, l.y, l.z = x[:n] + O[0], y[:n] + O[1], z[:n]; l.classification = cls[:n] if clas else np.zeros(n, np.uint8); l.intensity = (np.arange(n) % 65000).astype(np.uint16)
    if fmt in (2, 3, 7): l.red, l.green, l.blue = [(rgb[:n, i] * 257 if ext == "las" else rgb[:n, i]).astype(np.uint16) for i in range(3)]
    l.write(os.path.join(D, f"nube_f{fmt}.{ext}"))
save("nube.json", dict(n=3000, p=[[float(a + O[0]), float(b + O[1]), float(c), int(k), *map(int, g)] for a, b, c, k, g in zip(x[:3000:7], y[:3000:7], z[:3000:7], cls[:3000:7], rgb[:3000:7])]))
print({f: os.path.getsize(os.path.join(D, f)) for f in sorted(os.listdir(D))})
