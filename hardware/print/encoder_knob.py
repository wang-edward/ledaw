import math
import sys
from manifold3d import CrossSection, Manifold
import stl

R = 7.5
H = 17.0
TEETH = 30
TOOTH_DEPTH = 0.7
TWIST = 60.0
CHAMFER = 0.8
RECESS_D = 11.0
RECESS = 7.0
SHAFT_D = 6.0 + 0.1
FLAT = 1.5 + 0.1
FLAT_LEN = 6.0
TOP = 1.3

star = CrossSection([[
    ((R if i % 2 == 0 else R - TOOTH_DEPTH) * math.cos(math.pi * i / TEETH), (R if i % 2 == 0 else R - TOOTH_DEPTH) * math.sin(math.pi * i / TEETH))
    for i in range(2 * TEETH)
]])
knob = Manifold.extrude(star, H, 40, TWIST) ^ Manifold.extrude(star, H, 40, -TWIST)
knob ^= Manifold.cylinder(H - CHAMFER, R + 1, R + 1, 128) + Manifold.cylinder(CHAMFER, R + 1, R + 1 - CHAMFER, 128).translate([0, 0, H - CHAMFER])

bore_top = H - TOP
knob -= Manifold.cylinder(RECESS + 0.01, RECESS_D / 2, RECESS_D / 2, 128).translate([0, 0, -0.01])
knob -= Manifold.cylinder(bore_top - RECESS + 0.02, SHAFT_D / 2, SHAFT_D / 2, 96).translate([0, 0, RECESS - 0.01])
knob += Manifold.cube([SHAFT_D, SHAFT_D, FLAT_LEN]).translate([-SHAFT_D / 2, FLAT, bore_top - FLAT_LEN]) ^ Manifold.cylinder(H, SHAFT_D / 2 + 0.01, SHAFT_D / 2 + 0.01, 96)

stl.write(knob.rotate([180, 0, 0]).translate([0, 0, H]), sys.argv[1])
