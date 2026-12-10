import sys
from manifold3d import Manifold
import stl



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
stl.write(frame, sys.argv[1])
