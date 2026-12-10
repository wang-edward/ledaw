import sys
from manifold3d import CrossSection, Manifold
import stl

R = 7.5
H = 10.0
RIDGES = 30
SHAFT_D = 6.0 + 0.1
FLAT = 1.5 + 0.1
SOCKET = 6.0

knurl = CrossSection.circle(R, 192)
for k in range(RIDGES):
    knurl -= CrossSection.circle(0.6, 24).translate([R + 0.15, 0]).rotate(360 * k / RIDGES)
knob = Manifold.extrude(knurl, H)
socket = Manifold.cylinder(SOCKET + 1, SHAFT_D / 2, SHAFT_D / 2, 96) - Manifold.cube([SHAFT_D, SHAFT_D, SOCKET + 1]).translate([-SHAFT_D / 2, FLAT, 0])
knob -= socket.translate([0, 0, H - SOCKET])

stl.write(knob, sys.argv[1])
