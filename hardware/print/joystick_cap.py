import sys
from manifold3d import Manifold
import stl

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

stl.write(cap, sys.argv[1])
