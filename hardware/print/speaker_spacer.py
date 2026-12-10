import sys
import numpy as np
from manifold3d import Manifold



SIDE = 32.0
PITCH = 24.5
HOLE = 2.3
BOSS = 4.4
PLATE = 1.5
CAN_HOLE = 28.0
H = float(sys.argv[2]) if len(sys.argv) > 2 else 11.5

frame = (Manifold.cube([SIDE, SIDE, PLATE], True) - Manifold.cylinder(PLATE + 1, CAN_HOLE / 2, CAN_HOLE / 2, 192, True)).translate([0, 0, (PLATE - H) / 2])
for sx in (-1, 1):
    for sy in (-1, 1):
        x, y = sx * PITCH / 2, sy * PITCH / 2
        c = SIDE / 2 - abs(x)
        corner = Manifold.cube([c, c, H], True).translate([x + sx * c / 2, y + sy * c / 2, 0])
        boss = Manifold.cylinder(H, BOSS / 2, BOSS / 2, 96, True).translate([x, y, 0])
        hole = Manifold.cylinder(H + 1, HOLE / 2, HOLE / 2, 96, True).translate([x, y, 0])
        frame = frame + boss + corner - hole

frame = frame.translate([0, 0, H / 2])
mesh = frame.to_mesh()
v = np.asarray(mesh.vert_properties)[:, :3].astype(np.float32)
t = np.asarray(mesh.tri_verts)
tri = v[t]
n = np.cross(tri[:, 1] - tri[:, 0], tri[:, 2] - tri[:, 0])
n /= np.linalg.norm(n, axis=1, keepdims=True)
rec = np.zeros(len(t), dtype=[("n", "<f4", 3), ("v", "<f4", (3, 3)), ("a", "<u2")])
rec["n"], rec["v"] = n, tri
with open(sys.argv[1], "wb") as f:
    f.write(b"\0" * 80)
    f.write(np.uint32(len(t)).tobytes())
    f.write(rec.tobytes())
print(len(t), "triangles", frame.volume(), "mm^3", frame.bounding_box())
