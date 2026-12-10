import sys
import numpy as np
from manifold3d import Manifold

SEG = 128
STEM_D = 4.0 + 0.15
STEM_FLATS = 3.0 + 0.1
SOCKET = 4.5
R = 7.0
HUB_R = 3.5
H = 7.0
DISH = 0.8

cone = Manifold.cylinder(R - HUB_R, HUB_R, R, SEG)
top = Manifold.cylinder(H - (R - HUB_R), R, R, SEG).translate([0, 0, R - HUB_R])
socket = Manifold.cylinder(SOCKET + 1, STEM_D / 2, STEM_D / 2, SEG) ^ Manifold.cube([STEM_D, STEM_FLATS, 2 * SOCKET + 2], True)
socket = socket.translate([0, 0, -1])
rs = ((R - 1) ** 2 + DISH ** 2) / (2 * DISH)
dish = Manifold.sphere(rs, SEG * 4).translate([0, 0, H - DISH + rs])
cap = cone + top - socket - dish

mesh = cap.to_mesh()
v = np.asarray(mesh.vert_properties)[:, :3].astype(np.float32)
tri = v[np.asarray(mesh.tri_verts)]
n = np.cross(tri[:, 1] - tri[:, 0], tri[:, 2] - tri[:, 0])
n /= np.linalg.norm(n, axis=1, keepdims=True)
rec = np.zeros(len(tri), dtype=[("n", "<f4", 3), ("v", "<f4", (3, 3)), ("a", "<u2")])
rec["n"], rec["v"] = n, tri
with open(sys.argv[1], "wb") as f:
    f.write(b"\0" * 80)
    f.write(np.uint32(len(tri)).tobytes())
    f.write(rec.tobytes())
print(len(tri), "triangles", round(cap.volume(), 1), "mm^3", cap.bounding_box(), "genus", cap.genus())
