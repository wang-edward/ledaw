import sys
from manifold3d import Manifold
import stl

PERIOD = 2.6
CUT = 2.15
REPEATS = 2
PLUG_R = 7.0
RECESS_D = 11.0
RECESS = 7.0
SHAFT_D = 6.0 + 0.1
FLAT = 1.5 + 0.1
FLAT_LEN = 6.0
TOP = 3.0

base = stl.read(sys.argv[1])
lo = base.bounding_box()
base = base.translate([-(lo[0] + lo[3]) / 2, -(lo[1] + lo[4]) / 2, -lo[2]])
base_h = lo[5] - lo[2]
H = base_h + REPEATS * PERIOD
knob = base ^ Manifold.cube([20, 20, CUT + 0.01]).translate([-10, -10, 0])
for i in range(REPEATS + 1):
    knob += (base ^ Manifold.cube([20, 20, PERIOD + 0.01]).translate([-10, -10, CUT])).translate([0, 0, i * PERIOD])
knob += (base ^ Manifold.cube([20, 20, base_h]).translate([-10, -10, CUT + PERIOD])).translate([0, 0, REPEATS * PERIOD])
knob += Manifold.cylinder(H, PLUG_R, PLUG_R, 128)

bore_top = H - TOP
knob -= Manifold.cylinder(RECESS + 0.01, RECESS_D / 2, RECESS_D / 2, 128).translate([0, 0, -0.01])
knob -= Manifold.cylinder(bore_top - RECESS + 0.02, SHAFT_D / 2, SHAFT_D / 2, 96).translate([0, 0, RECESS - 0.01])
knob += Manifold.cube([SHAFT_D, SHAFT_D, FLAT_LEN]).translate([-SHAFT_D / 2, FLAT, bore_top - FLAT_LEN]) ^ Manifold.cylinder(H, SHAFT_D / 2 + 0.01, SHAFT_D / 2 + 0.01, 96)

stl.write(knob.rotate([180, 0, 0]).translate([0, 0, H]), sys.argv[2])
