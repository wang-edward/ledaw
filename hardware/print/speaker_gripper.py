import sys
from manifold3d import Manifold
import stl

SIDE = 32.0
PITCH = 24.5
HOLE = 2.3
H = 11.5
SLOT_DEPTH = 9.5
BORE = 29.6

NUB = (8.0, 6.4)
LUG = (6.0, 6.0)
SLOTS = [NUB, NUB, LUG, NUB, NUB, LUG]
SLOT_R = (13.0, 17.5)

grip = Manifold.cube([SIDE, SIDE, H], True) - Manifold.cylinder(H + 1, BORE / 2, BORE / 2, 192, True)
for k, (top, bottom) in enumerate(SLOTS):
    length = SLOT_R[1] - SLOT_R[0]
    slot = Manifold.hull(
        Manifold.cube([top, length, 0.01], True).translate([0, 0, H / 2 + 0.5])
        + Manifold.cube([bottom, length, 0.01], True).translate([0, 0, H / 2 - SLOT_DEPTH])
    )
    grip -= slot.translate([0, sum(SLOT_R) / 2, 0]).rotate([0, 0, 60 * k])
for sx in (-1, 1):
    for sy in (-1, 1):
        grip -= Manifold.cylinder(H + 1, HOLE / 2, HOLE / 2, 96, True).translate([sx * PITCH / 2, sy * PITCH / 2, 0])

stl.write(grip.translate([0, 0, H / 2]), sys.argv[1])
