import numpy as np
from manifold3d import Manifold, Mesh


def write(m, path):
    mesh = m.to_mesh()
    v = np.asarray(mesh.vert_properties)[:, :3].astype(np.float32)
    tri = v[np.asarray(mesh.tri_verts)]
    n = np.cross(tri[:, 1] - tri[:, 0], tri[:, 2] - tri[:, 0])
    n /= np.linalg.norm(n, axis=1, keepdims=True)
    rec = np.zeros(len(tri), dtype=[("n", "<f4", 3), ("v", "<f4", (3, 3)), ("a", "<u2")])
    rec["n"], rec["v"] = n, tri
    with open(path, "wb") as f:
        f.write(b"\0" * 80)
        f.write(np.uint32(len(tri)).tobytes())
        f.write(rec.tobytes())
    print(path, len(tri), "triangles", round(m.volume(), 1), "mm^3", m.bounding_box(), "genus", m.genus())


def read(path):
    raw = open(path, "rb").read()
    n = int(np.frombuffer(raw[80:84], np.uint32)[0])
    v = np.frombuffer(raw[84:84 + 50 * n], dtype=[("n", "<f4", 3), ("v", "<f4", (3, 3)), ("a", "<u2")])["v"].reshape(-1, 3)
    u, idx = np.unique(v.round(4), axis=0, return_inverse=True)
    return Manifold(Mesh(vert_properties=u.astype(np.float32), tri_verts=idx.reshape(-1, 3).astype(np.uint32)))
