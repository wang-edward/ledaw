import math
import sys
from manifold3d import CrossSection, Manifold
import stl

R = 7.8
H = 16.0
SPIKES = 36
SPIKE_DEPTH = 0.6
CHAMFER = 0.6
MARGIN = 1.0
RECESS_D = 11.0
RECESS = 7.0
SHAFT_D = 6.0 + 0.1
FLAT = 1.5 + 0.1
FLAT_LEN = 6.0
TOP = 3.0

star = CrossSection([[
    ((R if i % 2 == 0 else R - SPIKE_DEPTH) * math.cos(math.pi * i / SPIKES), (R if i % 2 == 0 else R - SPIKE_DEPTH) * math.sin(math.pi * i / SPIKES))
    for i in range(2 * SPIKES)
]])
pitch = 2 * math.pi * R / SPIKES
core = R - SPIKE_DEPTH
rows = int((H - 2 * MARGIN) / pitch)
z0 = (H - rows * pitch) / 2
rings = CrossSection([
    [(0, 0), (core, 0)]
    + [(R if i % 2 == 1 else core, z0 + i * pitch / 2) for i in range(2 * rows + 1)]
    + [(core, H), (0, H)]
])
knob = Manifold.extrude(star, H) ^ Manifold.revolve(rings, 4 * SPIKES)
knob ^= (
    Manifold.cylinder(CHAMFER, core - CHAMFER, R + 0.01, 144)
    + Manifold.cylinder(H - 2 * CHAMFER, R + 0.01, R + 0.01, 144).translate([0, 0, CHAMFER])
    + Manifold.cylinder(CHAMFER, R + 0.01, core - CHAMFER, 144).translate([0, 0, H - CHAMFER])
)

bore_top = H - TOP
knob -= Manifold.cylinder(RECESS + 0.01, RECESS_D / 2, RECESS_D / 2, 128).translate([0, 0, -0.01])
knob -= Manifold.cylinder(bore_top - RECESS + 0.02, SHAFT_D / 2, SHAFT_D / 2, 96).translate([0, 0, RECESS - 0.01])
knob += Manifold.cube([SHAFT_D, SHAFT_D, FLAT_LEN]).translate([-SHAFT_D / 2, FLAT, bore_top - FLAT_LEN]) ^ Manifold.cylinder(H, SHAFT_D / 2 + 0.01, SHAFT_D / 2 + 0.01, 96)

stl.write(knob.rotate([180, 0, 0]).translate([0, 0, H]), sys.argv[1])
