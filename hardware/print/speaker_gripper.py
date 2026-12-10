import sys
from manifold3d import Manifold
import stl

SIDE = 32.0
PITCH = 24.5
HOLE = 2.3
H = 11.5
SLOT_DEPTH = 9.5
BORE = 29.6
SLOT_R = (13.0, 17.5)

VARIANTS = [
    (7.0, 5.0, False),
    (7.5, 5.5, False),
    (8.0, 6.0, False),
    (8.5, 6.5, False),
    (9.0, 7.0, False),
    (8.0, 6.0, True),
]

plate = Manifold()
for i, (nub_w, lug_w, mirrored) in enumerate(VARIANTS):
    nub = (nub_w, nub_w * 0.8)
    lug = (lug_w, lug_w)
    slots = [nub, lug, nub, nub, lug, nub] if mirrored else [nub, nub, lug, nub, nub, lug]
    grip = Manifold.cube([SIDE, SIDE, H], True) - Manifold.cylinder(H + 1, BORE / 2, BORE / 2, 192, True)
    for k, (top, bottom) in enumerate(slots):
        length = SLOT_R[1] - SLOT_R[0]
        slot = Manifold.hull(
            Manifold.cube([top, length, 0.01], True).translate([0, 0, H / 2 + 0.5])
            + Manifold.cube([bottom, length, 0.01], True).translate([0, 0, H / 2 - SLOT_DEPTH])
        )
        grip -= slot.translate([0, sum(SLOT_R) / 2, 0]).rotate([0, 0, 60 * k])
    for sx in (-1, 1):
        for sy in (-1, 1):
            grip -= Manifold.cylinder(H + 1, HOLE / 2, HOLE / 2, 96, True).translate([sx * PITCH / 2, sy * PITCH / 2, 0])
    for j in range(i + 1):
        grip -= Manifold.cube([1.2, 0.7, H + 1], True).translate([-SIDE / 2, (j - i / 2) * 1.4, 0])
    grip = grip.translate([0, 0, H / 2])
    stl.write(grip, f"{sys.argv[1]}/speaker_gripper_{i + 1}.stl")
    plate += grip.translate([(i % 3) * 36.0, (i // 3) * 36.0, 0])

stl.write(plate, f"{sys.argv[1]}/speaker_gripper_plate.stl")
