import sys
from manifold3d import Manifold
import stl

H = 17.0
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
knob = base.scale([1, 1, H / (lo[5] - lo[2])]) + Manifold.cylinder(H, PLUG_R, PLUG_R, 128)

bore_top = H - TOP
knob -= Manifold.cylinder(RECESS + 0.01, RECESS_D / 2, RECESS_D / 2, 128).translate([0, 0, -0.01])
knob -= Manifold.cylinder(bore_top - RECESS + 0.02, SHAFT_D / 2, SHAFT_D / 2, 96).translate([0, 0, RECESS - 0.01])
knob += Manifold.cube([SHAFT_D, SHAFT_D, FLAT_LEN]).translate([-SHAFT_D / 2, FLAT, bore_top - FLAT_LEN]) ^ Manifold.cylinder(H, SHAFT_D / 2 + 0.01, SHAFT_D / 2 + 0.01, 96)

stl.write(knob.rotate([180, 0, 0]).translate([0, 0, H]), sys.argv[2])
