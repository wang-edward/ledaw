import sys
from manifold3d import Manifold
import stl

SIDE = 32.0
PITCH = 24.5
HOLE = 2.3
H = 11.5
SLOT_DEPTH = 9.5
BORE = 29.6

BACK_VIEW_SLOTS = [
    (3.6, 8.6, 12.9, 17.0),
    (-10.2, -4.1, -17.0, -9.9),
    (12.7, 17.0, -0.5, 6.4),
    (12.7, 17.0, -10.1, -5.9),
    (-17.0, -13.8, -2.5, 4.4),
    (-10.8, -7.7, 10.5, 13.5),
    (2.8, 10.2, -12.9, -8.9),
]

grip = Manifold.cube([SIDE, SIDE, H], True) - Manifold.cylinder(H + 1, BORE / 2, BORE / 2, 192, True)
for x0, x1, y0, y1 in BACK_VIEW_SLOTS:
    grip -= Manifold.cube([x1 - x0, y1 - y0, SLOT_DEPTH + 1], True).translate([-(x0 + x1) / 2, (y0 + y1) / 2, (H - SLOT_DEPTH + 1) / 2])
for sx in (-1, 1):
    for sy in (-1, 1):
        grip -= Manifold.cylinder(H + 1, HOLE / 2, HOLE / 2, 96, True).translate([sx * PITCH / 2, sy * PITCH / 2, 0])

stl.write(grip.translate([0, 0, H / 2]), sys.argv[1])
