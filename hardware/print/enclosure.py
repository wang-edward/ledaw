import sys
from manifold3d import Manifold
import stl

BOARD_X = (67.5, 367.5)
BOARD_Y = (83.5, 203.5)
BOARD_T = 1.6
GAP = 0.5
BACK_GAP = 3.0
WALL = 2.5
FLOOR = 2.0
UNDER = 15.5
DECK_TOP = 10.0
DECK_T = 2.0
DECK_FRONT = 123.5
SPLIT_X = 187.5

HOLES = [(71.5, 87.5), (167.5, 87.5), (267.5, 87.5), (363.5, 87.5), (91.0, 198.5), (167.5, 199.5), (267.5, 199.5), (363.5, 199.5)]
DECK_POSTS = [(71.5, 87.5), (167.5, 87.5), (267.5, 87.5), (363.5, 87.5)]
BOSS_D = 7.0
SCREW_D = 3.4
HEAD_D = 6.5
HEAD_DEPTH = 3.0
PILOT_D = 2.5
ENCODERS = [127.5, 167.5, 267.5, 307.5]
ENCODER_Y = 103.5
ENCODER_HOLE_D = 8.0
SPEAKERS = [87.5, 347.5]
SPEAKER_Y = 103.5
SPEAKER_HOLE = 33.0
OLED_WINDOW = (200.0, 235.0, 84.5, 120.5)
PORTS = [
    (111.0, 124.0, -5.1, 1.9),
    (152.5, 162.5, -4.8, 2.2),
    (171.0, 184.0, -7.0, 3.0),
    (251.0, 264.0, -7.0, 3.0),
    (271.0, 284.0, -7.0, 3.0),
    (290.75, 303.75, -7.0, 3.0),
    (309.15, 326.35, -7.0, 3.0),
]


def box(x0, x1, y0, y1, z0, z1):
    return Manifold.cube([x1 - x0, y1 - y0, z1 - z0]).translate([x0, -y1, z0])


def cyl(x, y, z0, z1, d):
    return Manifold.cylinder(z1 - z0, d / 2, d / 2, 64).translate([x, -y, z0])


top = BOARD_T + DECK_TOP
in_x = (BOARD_X[0] - GAP, BOARD_X[1] + GAP)
in_y = (BOARD_Y[0] - BACK_GAP, BOARD_Y[1] + GAP)
out_x = (in_x[0] - WALL, in_x[1] + WALL)
out_y = (in_y[0] - WALL, in_y[1] + WALL)
floor_top = -UNDER

tray = box(*out_x, *out_y, floor_top - FLOOR, top) - box(*in_x, *in_y, floor_top, top + 1)
tray -= box(out_x[0] - 1, out_x[1] + 1, out_y[0] - 1, DECK_FRONT, top - DECK_T, top + 1)
for x, y in HOLES:
    tray += cyl(x, y, floor_top - 0.01, 0, BOSS_D)
    tray -= cyl(x, y, floor_top - FLOOR - 1, 1, SCREW_D)
    tray -= cyl(x, y, floor_top - FLOOR - 1, floor_top - FLOOR + HEAD_DEPTH, HEAD_D)
for x0, x1, z0, z1 in PORTS:
    tray -= box(x0, x1, out_y[0] - 1, in_y[0] + 1, z0, z1)

deck = box(*out_x, out_y[0], DECK_FRONT, top - DECK_T, top)
for x, y in DECK_POSTS:
    deck += cyl(x, y, BOARD_T, top - DECK_T + 0.01, BOSS_D)
    deck -= cyl(x, y, BOARD_T - 1, top - DECK_T - 1, PILOT_D)
for x in ENCODERS:
    deck -= cyl(x, ENCODER_Y, top - DECK_T - 1, top + 1, ENCODER_HOLE_D)
for x in SPEAKERS:
    deck -= box(x - SPEAKER_HOLE / 2, x + SPEAKER_HOLE / 2, SPEAKER_Y - SPEAKER_HOLE / 2, SPEAKER_Y + SPEAKER_HOLE / 2, top - DECK_T - 1, top + 1)
deck -= box(*OLED_WINDOW, top - DECK_T - 1, top + 1)

left = box(out_x[0] - 1, SPLIT_X, out_y[0] - 1, out_y[1] + 1, -50, 50)
right = box(SPLIT_X, out_x[1] + 1, out_y[0] - 1, out_y[1] + 1, -50, 50)
for name, part in [("tray", tray), ("deck", deck)]:
    stl.write(part ^ left, f"{sys.argv[1]}/enclosure_{name}_left.stl")
    stl.write(part ^ right, f"{sys.argv[1]}/enclosure_{name}_right.stl")
