"""AimJuster art, part 2: five more view models and the 1v1 opponent sprites.

Reuses build_guns.py (camera, lights, materials, part helpers, flash, palette
PNGs) by executing it with its own main switched off, so both stay in step.

  python build_more.py                    # everything: guns, then opponent
  python build_more.py --part guns        # laser, revolver, marksman, lmg, block
  python build_more.py --part guns --only laser,block
  python build_more.py --part opponent    # 8 directions x idle/walk/hit sprites
  python build_more.py --post-only        # redo PNGs, manifests, contact sheets

Each part runs one headless Blender process, one after the other:
  blender -b --factory-startup -P build_more.py -- --part guns --raw <dir>
Guns land in assets/guns/<name>/ (+ entries in assets/guns/manifest.json and
assets/guns/contact_sheet_2.png). The opponent lands in assets/opponent/.
Blend files: ~/dev/aimjuster-art/guns2.blend and opponent.blend (or $AIMJUSTER_ART_DIR).
The owner's character is appended (copied) from CHR-005_minecraft-main_v017.blend;
that file is never opened as the main file and never saved.
"""
import json
import math
import os
import subprocess
import sys
import tempfile

try:
    import bpy  # noqa: F401
    IN_BLENDER = True
except ImportError:
    IN_BLENDER = False

HERE = os.path.dirname(os.path.abspath(__file__))
GUNS_PY = os.path.join(HERE, "build_guns.py")
OPP_DIR = os.path.join(os.path.dirname(HERE), "opponent")
BLENDER_EXE = r"C:\Program Files\Blender Foundation\Blender 5.2\blender.exe"
ART_DIR = os.environ.get("AIMJUSTER_ART_DIR", os.path.expanduser("~/dev/aimjuster-art"))
BLEND_GUNS2 = os.path.join(ART_DIR, "guns2.blend")
BLEND_OPP = os.path.join(ART_DIR, "opponent.blend")
CHR_SRC = os.environ.get("AIMJUSTER_CHARACTER_BLEND", os.path.expanduser("~/dev/blender-studio/library/characters/CHR-005_minecraft-main_v017.blend"))
RAW_GUNS = os.path.join(tempfile.gettempdir(), "aimjuster_more_raw")
RAW_OPP = os.path.join(tempfile.gettempdir(), "aimjuster_opp_raw")

NEW = ["laser", "revolver", "marksman", "lmg", "block"]
FLASH_GUNS = ("revolver", "marksman", "lmg")
FRAMES = 9
OUT_SIZE = 512
FLASH_SIZE = 256
FPS = 60

# opponent sprites
SPR_W, SPR_H = 256, 384
SPR_SS = 2                       # render at 2x, downsample in post
DIRS = [0, 45, 90, 135, 180, 225, 270, 315]
ANIMS = [("idle", 1), ("walk", 4), ("hit", 3)]
CHAR_PX = 330.0                  # target height of the 1.828 m model, in sprite px
FOOT_PX = 8.0                    # gap between the ground line and the frame bottom
HIT_TINT = [0.0, 0.0, 0.0]       # optional red flash baked into hit0..2, e.g. [0.42, 0.32, 0.12]


def parse_args(argv):
    a = {"part": "all", "only": None, "post_only": False, "raw": None}
    i = 0
    while i < len(argv):
        if argv[i] == "--part":
            a["part"] = argv[i + 1]
            i += 1
        elif argv[i] == "--only":
            a["only"] = argv[i + 1].split(",")
            i += 1
        elif argv[i] == "--raw":
            a["raw"] = argv[i + 1]
            i += 1
        elif argv[i] == "--post-only":
            a["post_only"] = True
        i += 1
    return a


# =============================================================================
# Stage 1: Blender
# =============================================================================
if IN_BLENDER:
    import bmesh
    from mathutils import Matrix, Vector, Euler

    # pull in every helper from build_guns.py, without running its main
    _src = open(GUNS_PY, encoding="utf-8").read()
    _hook = "if IN_BLENDER:\n    blender_main()"
    assert _src.count(_hook) == 1, "build_guns.py main hook changed"
    _src = _src.replace(_hook, "if False:\n    pass")
    _ns = {"__name__": "build_guns", "__file__": GUNS_PY}
    exec(compile(_src, GUNS_PY, "exec"), _ns)
    for _k, _v in _ns.items():
        if not _k.startswith("__") and _k not in globals():
            globals()[_k] = _v
    R = math.radians

    # ------------------------------------------------------------ materials
    def build_more_materials():
        MATS["cyan"] = make_mat("Cyan", "#40D6C8", 0.0, 0.25, emit=1.0, grain=False)
        MATS["cyan_soft"] = make_mat("CyanSoft", "#40D6C8", 0.0, 0.3, emit=0.8, grain=False)
        MATS["cyan_hot"] = make_mat("CyanHot", "#C8FBF6", 0.0, 0.2, emit=1.6, grain=False)
        for k in ("cyan", "cyan_soft", "cyan_hot"):
            # black base: only the emission shows, so the hue stays #40D6C8 under the lights
            set_in(principled(MATS[k]), "Base Color", (0.0, 0.0, 0.0, 1.0))
            set_in(principled(MATS[k]), "Specular IOR Level", 0.0)
        MATS["cyan_glass"] = make_mat("CyanGlass", "#0E2A2A", 0.0, 0.05, coat=1.0, grain=False)
        MATS["coil"] = make_mat("CoilMetal", "#4A505B", 0.92, 0.28, coat=0.2)

    GLOW_BASE = {}

    def remember_glow():
        for k in ("cyan", "cyan_soft", "cyan_hot"):
            GLOW_BASE[k] = principled(MATS[k]).inputs["Emission Strength"].default_value

    def set_glow(gain):
        for k, v in GLOW_BASE.items():
            principled(MATS[k]).inputs["Emission Strength"].default_value = v * gain

    # ------------------------------------------------------------ helpers
    def torus_x(g, rr, r, x, y=0.0, z=0.0, seg=40, segr=12):
        """Torus around the x axis (a coil winding)."""
        bm = g.bm
        rings = []
        for i in range(seg):
            a = 2 * math.pi * i / seg
            ring = []
            for j in range(segr):
                b = 2 * math.pi * j / segr
                rad = rr + r * math.cos(b)
                ring.append(bm.verts.new((x + r * math.sin(b), y + rad * math.cos(a),
                                          z + rad * math.sin(a))))
            rings.append(ring)
        for i in range(seg):
            i2 = (i + 1) % seg
            for j in range(segr):
                j2 = (j + 1) % segr
                bm.faces.new((rings[i][j], rings[i2][j], rings[i2][j2], rings[i][j2]))
        return g

    def rot_new_x(g, n0, ang, zc):
        """Rotate the verts added after index n0 about the x axis line (y=0, z=zc)."""
        g.bm.verts.ensure_lookup_table()
        vs = [g.bm.verts[i] for i in range(n0, len(g.bm.verts))]
        bmesh.ops.rotate(g.bm, verts=vs, cent=(0.0, 0.0, zc),
                         matrix=Matrix.Rotation(ang, 3, "X"))

    def strip(P, C, name, x0, x1, z, part, mat, h=0.0032):
        """Like build_guns.accent() but with any material (cyan for the laser)."""
        w, tp, z0, z1 = part
        hw = half_w(w, tp, z0, z1, z)
        make_obj(name, G().ybox(x0, x1, z - h / 2, z + h / 2, hw - 0.0012, hw + 0.0007),
                 mat, P, C, bevel=0.0006, segs=2)

    def grip_panels(P, C, name, pts, half):
        g = G()
        for side in (1, -1):
            g.prism(pts, 0.0016, y0=side * (half + 0.0002))
        make_obj(name, g, "rubber", P, C, bevel=0.0007, segs=2)

    # ------------------------------------------------------------ laser
    def build_laser(P, C):
        n = "laser"
        az = 0.060                              # emitter axis height
        rec = (0.054, 0.72, 0.012, 0.100)
        cut = G()
        for i in range(4):
            slant_groove(cut, -0.100 + i * 0.013, 0.070, 0.092, 0.0055, -0.008, rec, depth=0.0028)
        groove_side(cut, -0.13, 0.165, 0.0465, 0.0477, rec)
        groove_side(cut, 0.030, 0.0315, 0.016, 0.095, rec)
        groove_side(cut, 0.125, 0.1265, 0.016, 0.095, rec)
        hw_cell = half_w(rec[0], rec[1], rec[2], rec[3], 0.043)
        cut.ybox(-0.086, 0.020, 0.024, 0.062, hw_cell - 0.012, 0.06)        # power-cell bay
        make_obj(n + "_housing", G().prism(
            [(-0.140, 0.030), (-0.100, 0.012), (0.120, 0.012), (0.170, 0.030), (0.170, 0.088),
             (0.150, 0.100), (-0.090, 0.100), (-0.140, 0.082)], rec[0], taper=rec[1]),
            "metal", P, C, bevel=0.0035, cuts=cut)
        # power cell: glowing core in a ribbed cage, sitting in the bay
        cy, cz = hw_cell - 0.005, 0.043
        make_obj(n + "_cellcore", G().cyl(0.0105, 0.0105, -0.080, 0.014, y=cy, z=cz, seg=28),
                 "cyan", P, C, bevel=0.0)
        cage = G()
        for x in (-0.080, 0.008):
            cage.cyl(0.0140, 0.0140, x, x + 0.006, y=cy, z=cz, seg=28)
        for x in (-0.058, -0.040, -0.022, -0.004):
            cage.cyl(0.0122, 0.0122, x, x + 0.0035, y=cy, z=cz, seg=28)
        make_obj(n + "_cellcage", cage, "metal2", P, C, bevel=0.0007, segs=2)
        rods = G()
        for a in (40, -40):
            rods.cyl(0.0018, 0.0018, -0.075, 0.009, y=cy + 0.0125 * math.cos(R(a)),
                     z=cz + 0.0125 * math.sin(R(a)), seg=10)
        make_obj(n + "_cellrods", rods, "dark", P, C, bevel=0.0)
        # top spine
        make_obj(n + "_spine", G().prism(
            [(-0.080, 0.098), (0.135, 0.098), (0.122, 0.112), (-0.060, 0.112)], 0.016, taper=0.8),
            "metal2", P, C, bevel=0.0016)
        make_obj(n + "_spineglow", G().box(-0.050, 0.110, 0.1115, 0.1135, 0.0035), "cyan_soft",
                 P, C, bevel=0.0)
        # charge display on the left face
        hw_d = half_w(rec[0], rec[1], rec[2], rec[3], 0.072)
        make_obj(n + "_bezel", G().ybox(0.036, 0.114, 0.057, 0.087, hw_d - 0.002, hw_d + 0.0009),
                 "metal2", P, C, bevel=0.0008, segs=2)
        make_obj(n + "_screen", G().ybox(0.040, 0.110, 0.061, 0.083, hw_d + 0.0005, hw_d + 0.0016),
                 "cyan_glass", P, C, bevel=0.0)
        bars_on, bars_off = G(), G()
        for i in range(5):
            x = 0.046 + i * 0.0124
            (bars_on if i < 4 else bars_off).ybox(x, x + 0.0082, 0.0655, 0.0785,
                                                   hw_d + 0.0012, hw_d + 0.0021)
        make_obj(n + "_bars", bars_on, "cyan", P, C, bevel=0.0)
        make_obj(n + "_baroff", bars_off, "seam", P, C, bevel=0.0)
        strip(P, C, n + "_strip", -0.125, 0.025, 0.066, rec, "cyan_soft")
        pins(P, C, n + "_screws", [(-0.122, 0.040), (0.155, 0.040), (0.152, 0.084),
                                   (-0.080, 0.090), (0.010, 0.020)], rec, r=0.0025, h=0.0008,
             mat="dark")
        # emitter: collar, heat-sink fins, coil section, head with prongs
        make_obj(n + "_collar", G().cyl(0.0255, 0.0225, 0.165, 0.192, z=az, seg=8), "metal2", P, C,
                 bevel=0.0018)
        make_obj(n + "_core", G().cyl(0.0088, 0.0088, 0.185, 0.372, z=az, seg=24), "dark", P, C,
                 bevel=0.0)
        fins = G()
        for i in range(6):
            x = 0.196 + i * 0.0105
            fins.cyl(0.0255 - i * 0.0009, 0.0255 - i * 0.0009, x, x + 0.0034, z=az, seg=36)
        make_obj(n + "_fins", fins, "metal", P, C, bevel=0.0006, segs=2)
        make_obj(n + "_sleeve", G().cyl(0.0118, 0.0118, 0.262, 0.352, z=az, seg=28), "cyan", P, C,
                 bevel=0.0)
        coils = G()
        for x in (0.272, 0.294, 0.316, 0.338):
            torus_x(coils, 0.0148, 0.0044, x, z=az)
        make_obj(n + "_coils", coils, "coil", P, C, bevel=0.0, smooth=True)
        cage = G()
        for k in range(3):
            n0 = len(cage.bm.verts)
            cage.cyl(0.0024, 0.0024, 0.190, 0.366, y=0.0, z=az + 0.0225, seg=10)
            rot_new_x(cage, n0, R(60 + 120 * k), az)
        make_obj(n + "_rails", cage, "metal2", P, C, bevel=0.0)
        hcut = G().cyl(0.0080, 0.0080, 0.37, 0.42, z=az, seg=24)
        make_obj(n + "_head", G().cyl(0.0205, 0.0118, 0.360, 0.394, z=az, seg=8), "metal", P, C,
                 bevel=0.0016, cuts=hcut)
        prongs = G()
        for k in range(3):
            n0 = len(prongs.bm.verts)
            prongs.prism([(0.386, az + 0.0125), (0.428, az + 0.0095), (0.431, az + 0.0135),
                          (0.386, az + 0.0205)], 0.0055)
            rot_new_x(prongs, n0, R(120 * k), az)
        make_obj(n + "_prongs", prongs, "metal2", P, C, bevel=0.0010, segs=2)
        ptips = G()
        for k in range(3):
            n0 = len(ptips.bm.verts)
            ptips.prism([(0.421, az + 0.0098), (0.4295, az + 0.0094), (0.4318, az + 0.0137),
                         (0.421, az + 0.0145)], 0.0062)
            rot_new_x(ptips, n0, R(120 * k), az)
        make_obj(n + "_prongtips", ptips, "cyan", P, C, bevel=0.0)
        make_obj(n + "_lens", G().cyl(0.0080, 0.0080, 0.380, 0.396, z=az, seg=28), "cyan", P, C,
                 bevel=0.0)
        make_obj(n + "_tip", G().cyl(0.0042, 0.0030, 0.395, 0.402, z=az, seg=20), "cyan_hot", P, C,
                 bevel=0.0)
        make_obj(n + "_tipring", torus_x(G(), 0.0122, 0.0020, 0.3945, z=az, seg=36, segr=10),
                 "cyan", P, C, bevel=0.0)
        # glowing emitter crystal held out between the prongs: the beam origin
        orb = G()
        bmesh.ops.create_uvsphere(orb.bm, u_segments=24, v_segments=14, radius=0.0134,
                                  matrix=Matrix.Translation((0.4040, 0.0, az)) @
                                  Matrix.Scale(1.10, 4, (1.0, 0.0, 0.0)))
        make_obj(n + "_orb", orb, "cyan", P, C, bevel=0.0)
        hot = G()
        bmesh.ops.create_uvsphere(hot.bm, u_segments=16, v_segments=10, radius=0.0042,
                                  matrix=Matrix.Translation((0.4115, 0.0, az)))
        make_obj(n + "_orbcore", hot, "cyan_hot", P, C, bevel=0.0)
        make_obj(n + "_headband", torus_x(G(), 0.0166, 0.0016, 0.377, z=az, seg=40, segr=8),
                 "cyan", P, C, bevel=0.0)
        # grip, trigger, brace
        make_obj(n + "_grip", G().prism(
            [(-0.088, 0.013), (-0.036, 0.013), (-0.044, -0.020), (-0.066, -0.112),
             (-0.074, -0.122), (-0.108, -0.122), (-0.112, -0.112), (-0.096, -0.030)], 0.031),
            "poly", P, C, bevel=0.004)
        grip_panels(P, C, n + "_grippanel", [(-0.088, -0.006), (-0.050, -0.006), (-0.069, -0.098),
                                              (-0.099, -0.098)], 0.0155)
        trigger_group(P, C, n, x=0.0, z=0.013)
        bcut = G().prism([(-0.290, 0.004), (-0.190, 0.040), (-0.190, 0.074), (-0.295, 0.080)], 0.08)
        make_obj(n + "_brace", G().prism(
            [(-0.135, 0.036), (-0.135, 0.090), (-0.300, 0.098), (-0.322, 0.082), (-0.322, -0.016),
             (-0.300, -0.024), (-0.250, -0.012)], 0.034, taper=0.85), "poly", P, C, bevel=0.0035,
            cuts=bcut)
        make_obj(n + "_bracepad", G().box(-0.338, -0.320, -0.026, 0.098, 0.036), "rubber", P, C,
                 bevel=0.003)
        strip(P, C, n + "_bracestrip", -0.300, -0.140, 0.088, (0.034, 0.85, -0.024, 0.098),
              "cyan_soft", h=0.0026)
        return (0.4190, 0.0, az)

    # ------------------------------------------------------------ revolver
    def build_revolver(P, C):
        n = "revolver"
        bz, cz = 0.073, 0.060                   # bore axis, cylinder axis
        fr = (0.028, 0.92, 0.030, 0.095)
        cut = G()
        cut.box(0.001, 0.047, 0.0372, 0.0845, 0.06)                 # cylinder window
        cut.box(-0.050, -0.016, 0.079, 0.12, 0.0105)                # hammer slot
        cut.box(-0.012, -0.001, 0.0915, 0.11, 0.0042)               # rear sight notch
        groove_side(cut, -0.040, -0.002, 0.050, 0.0512, fr)
        groove_side(cut, 0.052, 0.0532, 0.034, 0.090, fr)
        groove_side(cut, -0.020, -0.0188, 0.032, 0.050, fr)
        make_obj(n + "_frame", G().prism(
            [(-0.040, 0.030), (0.066, 0.030), (0.069, 0.042), (0.069, 0.090), (0.062, 0.095),
             (-0.014, 0.095), (-0.034, 0.090), (-0.047, 0.079), (-0.054, 0.062), (-0.052, 0.046),
             (-0.044, 0.034)], fr[0], taper=fr[1]),
            "metal", P, C, bevel=0.0022, cuts=cut)
        # cylinder on its own pivot (rotates 60 deg as the hammer is cocked)
        cyl_e = empty(n + "_cyl", P, C, (0.024, 0.0, cz))
        ccut = G()
        for k in range(6):
            a = R(30 + 60 * k)
            ccut.cyl(0.0050, 0.0050, -0.0125, 0.0125, y=0.0228 * math.cos(a),
                     z=0.0228 * math.sin(a), seg=20)
            a2 = R(90 + 60 * k)
            ccut.cyl(0.0046, 0.0046, 0.016, 0.03, y=0.013 * math.cos(a2), z=0.013 * math.sin(a2),
                     seg=20)
        make_obj(n + "_cylinder", G().cyl(0.0205, 0.0205, -0.021, 0.021, seg=48), "metal2", cyl_e,
                 C, bevel=0.0018, cuts=ccut, angle=25)
        make_obj(n + "_cylpin", G().cyl(0.0034, 0.0034, 0.020, 0.024, seg=16), "dark", cyl_e, C,
                 bevel=0.0006, segs=2)
        make_obj(n + "_ejrod", G().cyl(0.0031, 0.0031, 0.044, 0.068, z=cz, seg=16), "dark", P, C,
                 bevel=0.0006, segs=2)
        bcut = G().cyl(0.0042, 0.0042, 0.19, 0.22, z=bz, seg=20)
        make_obj(n + "_barrel", G().cyl(0.0098, 0.0098, 0.066, 0.205, z=bz, seg=36), "dark", P, C,
                 bevel=0.0012, cuts=bcut)
        lug = (0.017, 0.85, 0.046, 0.066)
        lcut = G()
        groove_side(lcut, 0.076, 0.192, 0.0552, 0.0564, lug)
        make_obj(n + "_underlug", G().prism(
            [(0.066, 0.046), (0.186, 0.048), (0.200, 0.054), (0.200, 0.066), (0.066, 0.066)],
            lug[0], taper=lug[1]), "metal", P, C, bevel=0.002, cuts=lcut)
        rcut = G()
        for i in range(6):
            x = 0.080 + i * 0.019
            rcut.box(x, x + 0.011, 0.0838, 0.092, 0.02)
        make_obj(n + "_rib", G().prism(
            [(0.064, 0.0800), (0.203, 0.0800), (0.203, 0.0885), (0.064, 0.0890)], 0.0085),
            "metal", P, C, bevel=0.0012, cuts=rcut)
        make_obj(n + "_frontsight", G().prism(
            [(0.181, 0.0885), (0.200, 0.0885), (0.200, 0.1000), (0.194, 0.1000)], 0.0042),
            "dark", P, C, bevel=0.0008)
        make_obj(n + "_sightdot", G().ybox(0.1955, 0.1985, 0.0955, 0.0985, 0.0019, 0.0023),
                 "accent", P, C, bevel=0.0)
        # hammer on its pivot
        ham_e = empty(n + "_hammer", P, C, (-0.033, 0.0, 0.081))
        hcut = G()
        for k in range(3):
            hcut.prism([(-0.0190 + k * 0.0032, 0.0215), (-0.0180 + k * 0.0032, 0.0215),
                        (-0.0170 + k * 0.0032, 0.031), (-0.0180 + k * 0.0032, 0.031)], 0.02)
        make_obj(n + "_hammerbody", G().prism(
            [(-0.004, -0.008), (0.005, -0.008), (0.006, 0.004), (0.001, 0.016), (-0.009, 0.024),
             (-0.017, 0.0265), (-0.0195, 0.0225), (-0.011, 0.0165), (-0.007, 0.005)], 0.0085),
            "dark", ham_e, C, bevel=0.0012, cuts=hcut)
        make_obj(n + "_hammerpin", G().cyl(0.0026, 0.0026, -0.0048, 0.0048, axis="Y", seg=16),
                 "metal2", ham_e, C, bevel=0.0005, segs=2)
        pins(P, C, n + "_framepins", [(-0.030, 0.040, 0.0026), (0.058, 0.037, 0.0026),
                                      (-0.006, 0.042, 0.0022), (0.060, 0.086, 0.0022)], fr, h=0.0010)
        side_part(P, C, n + "_latch", [(-0.028, 0.063), (-0.010, 0.063), (-0.008, 0.067),
                                       (-0.010, 0.071), (-0.028, 0.071)], fr, mat="metal2")
        trigger_group(P, C, n, x=-0.004, z=0.031, scale=0.78)
        # raked, rounded grip (bird's-head curve) with two soft finger grooves
        def bez(p0, p1, p2, p3, steps):
            out = []
            for i in range(steps):
                t = i / float(steps)
                u = 1 - t
                out.append((u ** 3 * p0[0] + 3 * u * u * t * p1[0] + 3 * u * t * t * p2[0] + t ** 3 * p3[0],
                            u ** 3 * p0[1] + 3 * u * u * t * p1[1] + 3 * u * t * t * p2[1] + t ** 3 * p3[1]))
            return out
        front = bez((-0.025, 0.031), (-0.030, 0.000), (-0.040, -0.040), (-0.050, -0.070), 12)
        front = [(x - 0.0018 * math.sin(i / 12.0 * 2 * math.pi * 1.5) * (0.1 < i / 12.0 < 0.8), z)
                 for i, (x, z) in enumerate(front)]
        bottom = bez((-0.050, -0.070), (-0.053, -0.084), (-0.068, -0.088), (-0.080, -0.082), 6)
        back = bez((-0.080, -0.082), (-0.086, -0.060), (-0.072, 0.000), (-0.054, 0.046), 10)
        gpts = front + bottom + back + [(-0.054, 0.046), (-0.044, 0.058)]
        cx = sum(p[0] for p in gpts) / len(gpts)
        cz_ = sum(p[1] for p in gpts) / len(gpts)

        def shrink(k, dz=0.0):
            return [(cx + (x - cx) * k, cz_ - 0.004 + dz + (z - cz_) * k) for x, z in gpts[2:-6]]
        gp_w = 0.030
        gcut = G()
        for side in (1, -1):
            gcut.prism(shrink(0.80), 0.02, y0=side * (gp_w / 2 - 0.0022 + 0.01))
        make_obj(n + "_grip", G().prism(gpts, gp_w), "poly", P, C, bevel=0.0035, cuts=gcut)
        panel, pcut = G(), G()
        for side in (1, -1):
            panel.prism(shrink(0.785), 0.0022, y0=side * (gp_w / 2 - 0.0022 + 0.0011))
            for k in range(11):
                z = 0.016 - k * 0.0074
                pcut.box(-0.11, -0.01, z, z + 0.0026, 0.012, y0=side * (gp_w / 2 + 0.0026))
        make_obj(n + "_grippanel", panel, "rubber", P, C, bevel=0.0005, segs=2, cuts=pcut)
        make_obj(n + "_gripscrew", G().cyl(0.0034, 0.0030, gp_w / 2 - 0.001, gp_w / 2 + 0.0016,
                                           y=cx, z=cz_ - 0.004, axis="Y", seg=20),
                 "metal2", P, C, bevel=0.0006, segs=2)
        strip(P, C, n + "_accent", 0.076, 0.188, 0.0605, lug, "accent", h=0.0028)
        return (0.205, 0.0, bz)

    # ------------------------------------------------------------ marksman
    def build_marksman(P, C):
        n = "marksman"
        rec = (0.048, 0.78, 0.035, 0.100)
        cut = G()
        groove_side(cut, 0.060, 0.0615, 0.040, 0.095, rec)
        groove_side(cut, -0.11, 0.18, 0.052, 0.0532, rec)
        cut.ybox(0.080, 0.165, 0.058, 0.071, 0.0195, 0.04)
        cut.ybox(-0.03, 0.05, 0.084, 0.11, -0.04, -0.006)
        make_obj(n + "_upper", G().prism(
            [(-0.14, 0.035), (0.20, 0.035), (0.20, 0.094), (0.186, 0.100), (-0.11, 0.100),
             (-0.14, 0.088)], rec[0], taper=rec[1]), "metal", P, C, bevel=0.003, cuts=cut)
        low = (0.044, 1.0, -0.005, 0.035)
        lowc = G()
        groove_side(lowc, -0.09, 0.13, 0.012, 0.0135, low)
        make_obj(n + "_lower", G().prism(
            [(-0.13, -0.005), (0.13, -0.005), (0.155, 0.035), (-0.14, 0.035)], low[0]),
            "poly", P, C, bevel=0.0025, cuts=lowc)
        make_obj(n + "_magwell", G().prism(
            [(0.030, -0.034), (0.120, -0.034), (0.126, -0.004), (0.024, -0.004)], 0.047),
            "poly", P, C, bevel=0.0025)
        mg = (0.027, 1.0, -0.150, -0.030)
        mcut = G()
        for z in (-0.062, -0.082, -0.102, -0.122):
            groove_side(mcut, 0.050, 0.104, z, z + 0.0042, mg, depth=0.0022)
        make_obj(n + "_mag", G().prism(
            [(0.040, -0.030), (0.044, -0.090), (0.050, -0.150), (0.118, -0.146), (0.112, -0.088),
             (0.110, -0.030)], mg[0]), "poly", P, C, bevel=0.003, cuts=mcut)
        make_obj(n + "_magplate", G().prism(
            [(0.046, -0.160), (0.123, -0.156), (0.120, -0.146), (0.049, -0.150)], 0.031),
            "metal2", P, C, bevel=0.0015)
        pins(P, C, n + "_pins", [(-0.108, 0.016, 0.0034), (0.120, 0.019, 0.0034),
                                 (-0.012, 0.010, 0.0022), (0.016, 0.010, 0.0022)], low)
        pins(P, C, n + "_magrel", [(0.012, 0.024, 0.0042)], low, h=0.0022, mat="metal", both=False)
        side_part(P, C, n + "_selector", [(-0.084, 0.013), (-0.066, 0.027), (-0.061, 0.023),
                                          (-0.079, 0.008)], low)
        side_part(P, C, n + "_boltcatch", [(0.026, 0.020), (0.040, 0.020), (0.042, 0.032),
                                           (0.030, 0.033)], low, mat="metal")
        make_obj(n + "_grip", G().prism(
            [(-0.094, -0.004), (-0.040, -0.004), (-0.050, -0.035), (-0.070, -0.128),
             (-0.078, -0.140), (-0.120, -0.140), (-0.124, -0.130), (-0.102, -0.040),
             (-0.108, -0.012)], 0.032), "poly", P, C, bevel=0.004)
        grip_panels(P, C, n + "_grippanel", [(-0.095, -0.022), (-0.054, -0.022), (-0.074, -0.118),
                                              (-0.106, -0.118)], 0.016)
        trigger_group(P, C, n, x=0.0, z=-0.004)
        hg = (0.054, 0.72, 0.028, 0.100)
        hcut = G()
        for row, (z0, z1, off, cnt) in enumerate(((0.046, 0.058, 0.0, 6), (0.066, 0.078, 0.029, 5))):
            for i in range(cnt):
                x = 0.232 + off + i * 0.058
                zm = 0.5 * (z0 + z1)
                hcut.prism([(x, z0), (x + 0.032, z0), (x + 0.037, zm), (x + 0.032, z1), (x, z1),
                            (x - 0.005, zm)], 0.08)
        make_obj(n + "_handguard", G().prism(
            [(0.19, 0.026), (0.60, 0.030), (0.625, 0.042), (0.625, 0.088), (0.60, 0.098),
             (0.19, 0.100)], hg[0], taper=hg[1]), "metal", P, C, bevel=0.003, cuts=hcut)
        make_obj(n + "_hgcore", G().cyl(0.021, 0.019, 0.20, 0.62, z=0.065, seg=24), "dark", P, C,
                 bevel=0.0)
        pins(P, C, n + "_hgscrews", [(0.215, 0.040), (0.215, 0.085), (0.600, 0.042),
                                     (0.600, 0.085)], hg, r=0.0024, h=0.0008, mat="dark")
        make_obj(n + "_handstop", G().prism(
            [(0.500, 0.031), (0.566, 0.032), (0.560, 0.018), (0.548, 0.010), (0.512, 0.014)],
            0.030), "poly", P, C, bevel=0.0025)
        flc = G()
        for (yy, zz, hh) in ((0.0, 0.0768, 0.0), (0.0122, 0.065, 0.005), (-0.0122, 0.065, 0.005)):
            if yy == 0:
                flc.box(0.645, 0.805, zz - 0.0012, zz + 0.01, 0.0045)
            else:
                flc.box(0.645, 0.805, zz - hh / 2, zz + hh / 2, 0.006,
                        y0=yy + math.copysign(0.002, yy))
        make_obj(n + "_barrel", G().cyl(0.0122, 0.0112, 0.62, 0.835, z=0.065, seg=32), "dark", P, C,
                 bevel=0.001, cuts=flc)
        bcut = G()
        for x in (0.842, 0.861):
            bcut.box(x, x + 0.012, 0.053, 0.077, 0.08)
        for x in (0.846, 0.865):
            bcut.box(x, x + 0.004, 0.07, 0.10, 0.008)
        bcut.cyl(0.0056, 0.0056, 0.82, 0.90, z=0.065, seg=20)
        make_obj(n + "_brake", G().cyl(0.0172, 0.0172, 0.830, 0.888, z=0.065, seg=6), "dark", P, C,
                 bevel=0.0018, cuts=bcut)
        gb, gt = G(), G()
        rail(gb, gt, -0.12, 0.60, 0.100)
        make_obj(n + "_railbase", gb, "metal", P, C, bevel=0.0015)
        make_obj(n + "_railteeth", gt, "metal2", P, C, bevel=0.0007, segs=2)
        # compact low-power scope
        zs = 0.140
        sc_ = G()
        sc_.cyl(0.0145, 0.0145, -0.035, 0.185, z=zs, seg=40)
        sc_.cyl(0.0145, 0.0195, 0.185, 0.212, z=zs, seg=40)
        sc_.cyl(0.0195, 0.0195, 0.212, 0.245, z=zs, seg=40)
        sc_.cyl(0.0182, 0.0145, -0.058, -0.035, z=zs, seg=40)
        sc_.cyl(0.0190, 0.0190, -0.105, -0.058, z=zs, seg=40)
        lc = G()
        lc.cyl(0.0160, 0.0160, 0.238, 0.26, z=zs, seg=40)
        lc.cyl(0.0150, 0.0150, -0.12, -0.099, z=zs, seg=40)
        make_obj(n + "_scope", sc_, "metal", P, C, bevel=0.0015, cuts=lc, angle=20)
        lens = G()
        lens.cyl(0.0161, 0.0161, 0.2365, 0.2395, z=zs, seg=40)
        lens.cyl(0.0151, 0.0151, -0.1005, -0.0975, z=zs, seg=40)
        make_obj(n + "_lens", lens, "glass", P, C, bevel=0.0)
        knurl, kcut = G(), G()
        knurl.cyl(0.0198, 0.0198, -0.096, -0.070, z=zs, seg=40)
        for x in (-0.092, -0.087, -0.082, -0.077):
            kcut.cyl(0.03, 0.03, x, x + 0.0022, z=zs, seg=8)
        make_obj(n + "_magring", knurl, "rubber", P, C, bevel=0.0006, segs=2)
        make_obj(n + "_throw", G().prism(
            [(-0.088, zs - 0.004), (-0.080, zs - 0.004), (-0.080, zs + 0.006), (-0.088, zs + 0.006)],
            0.010, y0=0.0225), "metal2", P, C, bevel=0.001)
        tur = G()
        tur.cyl(0.0085, 0.0085, zs + 0.010, zs + 0.027, y=0.080, z=0.0, axis="Z", seg=28)
        tur.cyl(0.0085, 0.0085, 0.010, 0.027, y=0.080, z=zs, axis="Y", seg=28)
        make_obj(n + "_turrets", tur, "metal2", P, C, bevel=0.0012)
        mount = G()
        mount.box(-0.010, 0.170, 0.1115, 0.1185, 0.030, taper=0.85)
        for x in (0.010, 0.145):
            mount.cyl(0.0182, 0.0182, x - 0.007, x + 0.007, z=zs, seg=32)
            mount.box(x - 0.008, x + 0.008, 0.115, zs - 0.010, 0.022)
        make_obj(n + "_mount", mount, "metal2", P, C, bevel=0.0013)
        caps = G()
        caps.cyl(0.0206, 0.0206, 0.243, 0.252, z=zs, seg=40)
        caps.cyl(0.0198, 0.0198, -0.110, -0.102, z=zs, seg=40)
        ccut = G()
        ccut.cyl(0.0160, 0.0160, 0.24, 0.26, z=zs, seg=40)
        ccut.cyl(0.0150, 0.0150, -0.12, -0.099, z=zs, seg=40)
        make_obj(n + "_lenscaps", caps, "rubber", P, C, bevel=0.001, cuts=ccut)
        # skeleton stock
        make_obj(n + "_tube", G().cyl(0.0155, 0.0155, -0.31, -0.13, z=0.068, seg=28), "metal", P, C,
                 bevel=0.0015)
        scut = G().prism([(-0.36, 0.002), (-0.262, 0.040), (-0.262, 0.076), (-0.36, 0.076)], 0.08)
        make_obj(n + "_stock", G().prism(
            [(-0.40, -0.040), (-0.25, 0.030), (-0.222, 0.034), (-0.222, 0.100), (-0.40, 0.106),
             (-0.415, 0.094), (-0.415, -0.040)], 0.042, taper=0.85), "poly", P, C, bevel=0.004,
            cuts=scut)
        make_obj(n + "_cheek", G().prism(
            [(-0.392, 0.104), (-0.262, 0.101), (-0.268, 0.118), (-0.386, 0.122)], 0.030, taper=0.82),
            "metal", P, C, bevel=0.0028)
        make_obj(n + "_cheekknob", G().cyl(0.0055, 0.0055, 0.015, 0.024, y=-0.320, z=0.110,
                                           axis="Y", seg=18), "metal2", P, C, bevel=0.001)
        make_obj(n + "_buttpad", G().box(-0.436, -0.413, -0.046, 0.110, 0.040), "rubber", P, C,
                 bevel=0.004)
        side_part(P, C, n + "_stocklever", [(-0.250, 0.014), (-0.226, 0.020), (-0.226, 0.028),
                                            (-0.250, 0.024)], (0.042, 0.85, -0.040, 0.106),
                  mat="metal2")
        make_obj(n + "_chargh", G().box(-0.145, -0.128, 0.090, 0.099, 0.064), "metal2", P, C,
                 bevel=0.0015)
        accent(P, C, n + "_accent", -0.10, 0.17, 0.0765, rec)
        accent(P, C, n + "_accent_hg", 0.21, 0.59, 0.0625, hg)
        return (0.889, 0.0, 0.065)

    # ------------------------------------------------------------ lmg
    def build_lmg(P, C):
        n = "lmg"
        bz = 0.072
        rec = (0.060, 0.85, 0.018, 0.115)
        cut = G()
        groove_side(cut, -0.15, 0.185, 0.088, 0.0892, rec)
        groove_side(cut, 0.020, 0.0215, 0.024, 0.110, rec)
        groove_side(cut, -0.062, -0.0605, 0.024, 0.110, rec)
        hw40 = half_w(rec[0], rec[1], rec[2], rec[3], 0.040)
        cut.ybox(0.112, 0.180, 0.030, 0.050, hw40 - 0.0035, 0.06)           # side pocket
        cut.ybox(-0.050, 0.050, 0.092, 0.13, -0.06, -0.012)                  # ejection port
        hw70 = half_w(rec[0], rec[1], rec[2], rec[3], 0.070)
        cut.ybox(0.030, 0.102, 0.050, 0.086, hw70 - 0.010, 0.06)            # feed port
        make_obj(n + "_receiver", G().prism(
            [(-0.16, 0.018), (0.17, 0.018), (0.19, 0.035), (0.19, 0.100), (0.178, 0.115),
             (-0.14, 0.115), (-0.16, 0.100)], rec[0], taper=rec[1]), "metal", P, C, bevel=0.003,
            cuts=cut)
        pins(P, C, n + "_rivets", [(x, 0.028, 0.0023) for x in (-0.135, -0.095, 0.100, 0.140, 0.175)] +
             [(x, 0.104, 0.0021) for x in (-0.125, -0.085, 0.110, 0.150)], rec, h=0.0009,
             mat="metal2")
        make_obj(n + "_feedtray", G().ybox(0.032, 0.100, 0.050, 0.053, hw70 - 0.010, hw70 + 0.001),
                 "metal2", P, C, bevel=0.0006, segs=2)
        make_obj(n + "_lower", G().prism(
            [(-0.12, -0.004), (0.12, -0.004), (0.14, 0.018), (-0.14, 0.018)], 0.050),
            "poly", P, C, bevel=0.0025)
        fc = (0.052, 0.82, 0.115, 0.137)
        fcut = G()
        for i in range(5):
            groove_side(fcut, -0.035 + i * 0.030, -0.024 + i * 0.030, 0.1195, 0.131, fc, depth=0.0022)
        make_obj(n + "_feedcover", G().prism(
            [(-0.075, 0.115), (0.150, 0.115), (0.150, 0.128), (0.138, 0.137), (-0.060, 0.137),
             (-0.075, 0.128)], fc[0], taper=fc[1]), "metal2", P, C, bevel=0.0025, cuts=fcut)
        make_obj(n + "_coverlatch", G().prism(
            [(-0.092, 0.110), (-0.074, 0.110), (-0.074, 0.134), (-0.086, 0.136), (-0.094, 0.128)],
            0.036), "dark", P, C, bevel=0.0015)
        make_obj(n + "_hinge", G().cyl(0.0058, 0.0058, -0.028, 0.028, y=0.147, z=0.121, axis="Y",
                                       seg=20), "dark", P, C, bevel=0.0008)
        gb, gt = G(), G()
        rail(gb, gt, -0.050, 0.130, 0.137, w=0.020)
        make_obj(n + "_railbase", gb, "metal", P, C, bevel=0.0015)
        make_obj(n + "_railteeth", gt, "metal2", P, C, bevel=0.0007, segs=2)
        make_obj(n + "_rearsight", G().prism(
            [(-0.035, 0.1435), (-0.012, 0.1435), (-0.014, 0.158), (-0.030, 0.158)], 0.016,
            taper=0.8), "dark", P, C, bevel=0.0012,
            cuts=G().box(-0.04, 0.0, 0.152, 0.17, 0.004))
        make_obj(n + "_cockhandle", G().cyl(0.0058, 0.0068, half_w(*rec[:4], 0.072) - 0.001,
                                            half_w(*rec[:4], 0.072) + 0.016, y=0.160, z=0.072,
                                            axis="Y", seg=18), "metal2", P, C, bevel=0.0012)
        # barrel, perforated heat shield, gas tube, carry handle, flash hider
        make_obj(n + "_barrel", G().cyl(0.0135, 0.0135, 0.19, 0.645, z=bz, seg=32), "dark", P, C,
                 bevel=0.001)
        shc = G()
        for i in range(7):
            shc.cyl(0.0052, 0.0052, -0.05, 0.05, y=0.236 + i * 0.036, z=bz + 0.009, axis="Y", seg=16)
        for i in range(7):
            shc.cyl(0.0046, 0.0046, -0.05, 0.05, y=0.254 + i * 0.036, z=bz - 0.008, axis="Y", seg=16)
        shc.cyl(0.0160, 0.0160, 0.20, 0.52, z=bz, seg=32)
        make_obj(n + "_shroud", G().cyl(0.0205, 0.0205, 0.210, 0.505, z=bz, seg=36), "metal", P, C,
                 bevel=0.0015, cuts=shc)
        make_obj(n + "_shroudrings", G().cyl(0.0222, 0.0222, 0.205, 0.215, z=bz, seg=36).cyl(
            0.0222, 0.0222, 0.500, 0.510, z=bz, seg=36), "metal2", P, C, bevel=0.0012)
        make_obj(n + "_gastube", G().cyl(0.0085, 0.0085, 0.19, 0.548, z=0.040, seg=24), "metal2",
                 P, C, bevel=0.0008)
        make_obj(n + "_gasblock", G().prism(
            [(0.540, 0.028), (0.572, 0.028), (0.572, 0.088), (0.540, 0.088)], 0.030), "metal", P, C,
            bevel=0.0018)
        make_obj(n + "_frontsight", G().prism(
            [(0.598, 0.084), (0.618, 0.084), (0.615, 0.104), (0.602, 0.104)], 0.022), "dark", P, C,
            bevel=0.0012, cuts=G().box(0.59, 0.63, 0.090, 0.12, 0.012))
        make_obj(n + "_frontpost", G().box(0.605, 0.611, 0.086, 0.101, 0.0035), "dark", P, C,
                 bevel=0.0005, segs=2)
        hcut = G().prism([(0.354, 0.090), (0.426, 0.090), (0.420, 0.127), (0.360, 0.127)], 0.05)
        make_obj(n + "_handle", G().prism(
            [(0.336, 0.088), (0.444, 0.088), (0.438, 0.138), (0.426, 0.145), (0.354, 0.145),
             (0.342, 0.138)], 0.014), "poly", P, C, bevel=0.003, cuts=hcut)
        make_obj(n + "_handleclamp", G().cyl(0.0232, 0.0232, 0.330, 0.348, z=bz, seg=36).cyl(
            0.0232, 0.0232, 0.432, 0.450, z=bz, seg=36), "metal2", P, C, bevel=0.0012)
        fhc = G()
        fhc.box(0.650, 0.684, bz - 0.003, bz + 0.003, 0.06)
        fhc.box(0.650, 0.684, bz - 0.03, bz + 0.03, 0.006)
        fhc.cyl(0.0085, 0.0085, 0.63, 0.70, z=bz, seg=20)
        make_obj(n + "_hider", G().cyl(0.0160, 0.0150, 0.638, 0.692, z=bz, seg=24), "dark", P, C,
                 bevel=0.0012, cuts=fhc)
        bip = G()
        for y in (0.0135, -0.0135):
            bip.cyl(0.0045, 0.0045, 0.330, 0.525, y=y, z=0.022, seg=16)
            bip.box(0.318, 0.334, 0.016, 0.028, 0.010, y0=y)
        make_obj(n + "_bipod", bip, "dark", P, C, bevel=0.0008)
        make_obj(n + "_bipodmount", G().box(0.520, 0.545, 0.012, 0.040, 0.040), "metal2", P, C,
                 bevel=0.0018)
        # box magazine hanging under the left side, with a belt feeding the port
        bx = (0.074, 1.0, -0.118, 0.012)
        boxc = G()
        for z in (-0.096, -0.078, -0.060):
            boxc.ybox(0.054, 0.162, z, z + 0.0035, 0.012 + 0.037 - 0.0022, 0.07)
        boxc.ybox(0.072, 0.142, -0.050, -0.012, 0.012 + 0.037 - 0.0045, 0.07)       # window
        make_obj(n + "_box", G().prism(
            [(0.044, 0.012), (0.172, 0.012), (0.174, -0.106), (0.162, -0.118), (0.056, -0.118),
             (0.044, -0.106)], bx[0], y0=0.012), "poly", P, C, bevel=0.003, cuts=boxc)
        make_obj(n + "_boxwin", G().ybox(0.072, 0.142, -0.050, -0.012, 0.012 + 0.037 - 0.0045,
                                         0.012 + 0.037 - 0.0036), "glass", P, C, bevel=0.0)
        bands = G()
        for x in (0.056, 0.152):
            bands.prism([(x, 0.010), (x + 0.010, 0.010), (x + 0.010, -0.120), (x, -0.120)], 0.0775,
                        y0=0.012)
        make_obj(n + "_boxbands", bands, "metal2", P, C, bevel=0.0012)
        make_obj(n + "_boxlatch", G().prism(
            [(0.172, -0.020), (0.180, -0.022), (0.180, -0.050), (0.172, -0.052)], 0.030, y0=0.012),
            "dark", P, C, bevel=0.0012)
        rounds, tips, links = G(), G(), G()
        belt = [(0.040, 0.020), (0.0385, 0.032), (0.0355, 0.044), (0.031, 0.056)]
        for (yy, zz) in belt:
            rounds.cyl(0.0052, 0.0052, 0.046, 0.090, y=yy, z=zz, seg=18)
            tips.cyl(0.0050, 0.0018, 0.090, 0.104, y=yy, z=zz, seg=18)
            links.box(0.050, 0.060, zz - 0.0062, zz + 0.0062, 0.0035, y0=yy + 0.004)
            links.box(0.074, 0.084, zz - 0.0062, zz + 0.0062, 0.0035, y0=yy + 0.004)
        make_obj(n + "_rounds", rounds, "head", P, C, bevel=0.0008, segs=2)
        make_obj(n + "_roundtips", tips, "head", P, C, bevel=0.0)
        make_obj(n + "_links", links, "dark", P, C, bevel=0.0006, segs=2)
        # grip, trigger, stock
        make_obj(n + "_grip", G().prism(
            [(-0.094, -0.004), (-0.040, -0.004), (-0.050, -0.035), (-0.070, -0.130),
             (-0.078, -0.140), (-0.118, -0.140), (-0.122, -0.130), (-0.100, -0.035)], 0.033),
            "poly", P, C, bevel=0.004)
        grip_panels(P, C, n + "_grippanel", [(-0.095, -0.022), (-0.054, -0.022), (-0.073, -0.118),
                                              (-0.105, -0.118)], 0.0165)
        trigger_group(P, C, n, x=0.0, z=-0.004)
        lw = (0.050, 1.0, -0.004, 0.018)
        side_part(P, C, n + "_selector", [(-0.084, 0.000), (-0.066, 0.012), (-0.061, 0.008),
                                          (-0.079, -0.004)], lw)
        pins(P, C, n + "_pins", [(-0.110, 0.007, 0.0032), (0.110, 0.007, 0.0032),
                                 (-0.012, 0.004, 0.0022), (0.018, 0.004, 0.0022)], lw)
        scut = G().prism([(-0.360, 0.010), (-0.255, 0.046), (-0.255, 0.080), (-0.360, 0.082)], 0.09)
        make_obj(n + "_stock", G().prism(
            [(-0.400, -0.050), (-0.240, 0.030), (-0.172, 0.040), (-0.172, 0.108), (-0.400, 0.112),
             (-0.420, 0.096), (-0.420, -0.050)], 0.046, taper=0.85), "poly", P, C, bevel=0.004,
            cuts=scut)
        make_obj(n + "_stockjoint", G().box(-0.176, -0.156, 0.024, 0.112, 0.054, taper=0.85),
                 "metal2", P, C, bevel=0.0025)
        make_obj(n + "_buttpad", G().box(-0.442, -0.418, -0.056, 0.116, 0.044), "rubber", P, C,
                 bevel=0.004)
        accent(P, C, n + "_accent", -0.13, 0.17, 0.1005, rec)
        return (0.692, 0.0, bz)

    # ------------------------------------------------------------ block
    def px_image(name, rows, pal):
        """rows: 16 strings, top row first; pal: char -> hex."""
        im = bpy.data.images.new(name, 16, 16, alpha=False)
        px = []
        for r in range(15, -1, -1):           # Blender images start at the bottom row
            for ch in rows[r]:
                h = pal[ch].lstrip("#")       # plain sRGB values: the image is sRGB
                px.extend([int(h[i:i + 2], 16) / 255.0 for i in (0, 2, 4)] + [1.0])
        im.pixels = px
        im.pack()
        return im

    def block_textures():
        import random
        rnd = random.Random(7)
        g_cols = "abcde"       # greens
        d_cols = "pqrst"       # dirt
        pal = {"a": "#2F5F1C", "b": "#3A6E22", "c": "#457D29", "d": "#518C30", "e": "#5F9C38",
               "f": "#244A16",
               "p": "#5B3B22", "q": "#6B4729", "r": "#7A5531", "s": "#8A643C", "t": "#4A2F1B",
               "u": "#7C7A72", "v": "#99978E"}
        top = []
        for r in range(16):
            row = ""
            for c in range(16):
                w = rnd.random()
                ch = "b" if w < 0.32 else "c" if w < 0.62 else "a" if w < 0.80 else "d" if w < 0.95 else "e"
                row += ch
            top.append(row)
        # a few lighter blade clusters
        for _ in range(9):
            r, c = rnd.randrange(16), rnd.randrange(16)
            top[r] = top[r][:c] + "e" + top[r][c + 1:]
            if r + 1 < 16:
                top[r + 1] = top[r + 1][:c] + "d" + top[r + 1][c + 1:]

        def dirt_row(r):
            row = ""
            for c in range(16):
                w = rnd.random()
                row += "q" if w < 0.34 else "r" if w < 0.60 else "p" if w < 0.80 else "s" if w < 0.92 else "t"
            return row
        side = [dirt_row(r) for r in range(16)]
        depth = [rnd.choice((2, 3, 3, 3, 4, 4, 5)) for _ in range(16)]
        for c in range(16):
            for r in range(depth[c]):
                ch = rnd.choice("bcc" if r < depth[c] - 1 else "af")
                side[r] = side[r][:c] + ch + side[r][c + 1:]
        for _ in range(4):                      # small stones
            r, c = rnd.randrange(7, 15), rnd.randrange(0, 15)
            side[r] = side[r][:c] + "uv" + side[r][c + 2:]
            side[r + 1] = side[r + 1][:c] + "u" + side[r + 1][c + 1:]
        bottom = [dirt_row(r) for r in range(16)]
        return (px_image("BlockTop", top, pal), px_image("BlockSide", side, pal),
                px_image("BlockBottom", bottom, pal))

    def px_material(name, img, gain=1.0):
        mat = bpy.data.materials.new(name)
        mat.use_nodes = True
        nt = mat.node_tree
        p = principled(mat)
        set_in(p, "Roughness", 0.88)
        set_in(p, "Specular IOR Level", 0.25)
        tx = nt.nodes.new("ShaderNodeTexImage")
        tx.image = img
        tx.interpolation = "Closest"
        if gain != 1.0:                       # the top face faces the top light
            mx = nt.nodes.new("ShaderNodeMix")
            mx.data_type = "RGBA"
            mx.blend_type = "MULTIPLY"
            mx.inputs["Factor"].default_value = 1.0
            mx.inputs["B"].default_value = (gain, gain, gain, 1.0)
            nt.links.new(tx.outputs["Color"], mx.inputs["A"])
            nt.links.new(mx.outputs["Result"], p.inputs["Base Color"])
        else:
            nt.links.new(tx.outputs["Color"], p.inputs["Base Color"])
        return mat

    def build_block(P, C):
        n = "block"
        s = 0.115
        top, side, bot = block_textures()
        mats = [px_material("PxGrassTop", top, 0.62), px_material("PxGrassSide", side),
                px_material("PxDirt", bot)]
        bm = bmesh.new()
        bmesh.ops.create_cube(bm, size=s)
        bm.normal_update()
        uv = bm.loops.layers.uv.new("UVMap")
        h = s / 2
        for f in bm.faces:
            nrm = f.normal
            if nrm.z > 0.5:
                f.material_index = 0
            elif nrm.z < -0.5:
                f.material_index = 2
            else:
                f.material_index = 1
            for lp in f.loops:
                co = lp.vert.co
                if abs(nrm.z) > 0.5:
                    u, v = (co.x + h) / s, (co.y + h) / s
                elif nrm.x > 0.5:
                    u, v = (co.y + h) / s, (co.z + h) / s
                elif nrm.x < -0.5:
                    u, v = (h - co.y) / s, (co.z + h) / s
                elif nrm.y > 0.5:
                    u, v = (h - co.x) / s, (co.z + h) / s
                else:
                    u, v = (co.x + h) / s, (co.z + h) / s
                lp[uv].uv = (u, v)
        me = bpy.data.meshes.new(n + "_cube")
        bm.to_mesh(me)
        bm.free()
        for m in mats:
            me.materials.append(m)
        ob = bpy.data.objects.new(n + "_cube", me)
        link(ob, C)
        ob.parent = P
        bv = ob.modifiers.new("Bevel", "BEVEL")
        bv.width = 0.0016
        bv.segments = 2
        bv.harden_normals = True
        return (0.0, 0.0, 0.0)

    BUILDERS2 = {"laser": build_laser, "revolver": build_revolver, "marksman": build_marksman,
                 "lmg": build_lmg, "block": build_block}

    PLACE2 = {
        "laser":    dict(place=(0.31, -0.118, -0.155), rot=(-3, -2.5, 21.0), recoil=None),
        "revolver": dict(place=(0.23, -0.100, -0.125), rot=(-2, -2.0, 24.0),
                         recoil=(0.030, 0.012, 14.0, 3.5, -1.0)),
        "marksman": dict(place=(0.38, -0.130, -0.190), rot=(-3, -2.0, 19.0),
                         recoil=(0.055, 0.009, 7.0, 2.5, -1.0)),
        "lmg":      dict(place=(0.36, -0.130, -0.180), rot=(-3, -2.5, 20.0),
                         recoil=(0.032, 0.005, 3.2, 1.4, -0.6)),
        "block":    dict(place=(0.30, -0.140, -0.165), rot=(-10.0, 6.0, 33.0), recoil=None),
    }
    TARGET2 = {"laser": (170.0, 172.0), "revolver": (186.0, 196.0), "marksman": (162.0, 164.0),
               "lmg": (166.0, 168.0), "block": (340.0, 356.0)}
    GRIP2 = {"laser": (372.0, 392.0), "revolver": (338.0, 372.0), "marksman": (410.0, 430.0),
             "lmg": (405.0, 425.0), "block": None}
    HAMMER_DEG = [-38, 0, 0, 0, 0, 0, -12, -27, -38]
    CYL_K = [0, 0, 0, 0, 0, 0.2, 0.55, 0.85, 1.0]
    BLOCK_K = [0.0, 0.55, 1.0, 0.86, 0.62, 0.38, 0.18, 0.06, 0.0]

    def solve_place(sc, cam, name, root, rec, mz):
        import numpy as np
        tgt = TARGET2[name]
        gtgt = GRIP2[name]
        fixed = name == "block"

        def measure():
            bpy.context.view_layer.update()
            out = list(project(sc, cam, mz.matrix_world.translation))
            if gtgt:
                out += list(project(sc, cam, rec.matrix_world.translation))
            return np.array(out)

        want = np.array(list(tgt) + (list(gtgt) if gtgt else []))

        def getv():
            return np.array([root.location[1], root.location[2], root.location[0],
                             root.rotation_euler[2], root.rotation_euler[1]])

        pref = getv()
        soft = np.array([0.0, 0.0, 120.0, 260.0, 260.0])
        if fixed:
            soft[3] = soft[4] = 1e5

        def setv(v):
            root.location[1], root.location[2] = v[0], v[1]
            root.location[0] = min(2.0, max(0.15, v[2]))
            if not fixed:
                root.rotation_euler[2] = min(R(40), max(R(4), v[3]))
                root.rotation_euler[1] = min(R(8), max(R(-25), v[4]))

        def resid():
            return np.concatenate([want - measure(), -soft * (getv() - pref)])

        for _it in range(40):
            v0 = getv()
            r0 = resid()
            if np.abs(r0[:len(want)]).max() < 0.4:
                break
            J = np.zeros((len(r0), 5))
            for j in range(5):
                v1 = v0.copy()
                v1[j] += 0.002
                setv(v1)
                J[:, j] = (resid() - r0) / 0.002
            setv(v0)
            step = np.linalg.lstsq(J, -r0, rcond=None)[0]
            setv(v0 + 0.6 * step)
        bpy.context.view_layer.update()
        print("PLACED", name, tuple(round(v, 4) for v in root.location),
              "rot", tuple(round(math.degrees(a), 1) for a in root.rotation_euler),
              project(sc, cam, mz.matrix_world.translation),
              "grip", project(sc, cam, rec.matrix_world.translation))

    def pose(name, f, d):
        rec = d["rec"]
        rec.location = (0, 0, 0)
        rec.rotation_euler = (0, 0, 0)
        spec = PLACE2[name]
        if spec["recoil"]:
            kick, rise, pitch, roll, yaw = spec["recoil"]
            k = recoil_k(f)
            rec.location = (-kick * k, 0.0, rise * k)
            rec.rotation_euler = (R(roll * k), R(-pitch * k), R(yaw * k))
        if name == "revolver":
            bpy.data.objects["revolver_hammer"].rotation_euler = (0, R(HAMMER_DEG[f]), 0)
            bpy.data.objects["revolver_cyl"].rotation_euler = (R(60.0 * CYL_K[f]), 0, 0)
        elif name == "laser":
            if f == 0:
                set_glow(1.0)
            else:
                ph = 2 * math.pi * (f - 0.5) / 8.0
                rec.location = (0.0012 * math.sin(2 * ph), 0.0006 * math.cos(ph),
                                0.0034 * math.sin(ph))
                rec.rotation_euler = (R(0.55 * math.sin(ph)), R(-0.35 * math.sin(ph + 0.7)),
                                      R(0.25 * math.cos(ph)))
                set_glow(1.12 + 0.20 * math.sin(ph))
        elif name == "block":
            k = BLOCK_K[f]
            rec.location = (0.090 * k, 0.022 * k, 0.040 * k)
            rec.rotation_euler = (R(-8 * k), R(12 * k), R(10 * k))

    def guns_main(raw, only):
        os.makedirs(raw, exist_ok=True)
        sc, cam = setup_scene(2 * OUT_SIZE)
        build_materials()
        build_more_materials()
        remember_glow()
        info, colls = {}, {}
        for name in NEW:
            if only and name not in only:
                continue
            coll = bpy.data.collections.new("gun_" + name)
            sc.collection.children.link(coll)
            colls[name] = coll
            spec = PLACE2[name]
            root = empty(name + "_root", None, coll, spec["place"])
            rr = spec["rot"]
            root.rotation_euler = Euler((R(rr[0]), R(rr[1]), R(rr[2])), "XYZ")
            rec = empty(name + "_recoil", root, coll)
            SEAMS.append(G())
            mloc = BUILDERS2[name](rec, coll)
            if SEAMS[-1].bm.verts:
                make_obj(name + "_seams", SEAMS[-1], "seam", rec, coll, bevel=0.0)
            mz = empty(name + ("_center" if name == "block" else "_muzzle"), rec, coll, mloc)
            aim = empty(name + "_aim", rec, coll, (mloc[0] + 0.15, mloc[1], mloc[2]))
            info[name] = dict(root=root, rec=rec, mz=mz, aim=aim)
            solve_place(sc, cam, name, root, rec, mz)
        meta = {}
        for name, d in info.items():
            for other, c in colls.items():
                c.hide_render = (other != name)
            gdir = os.path.join(raw, name)
            os.makedirs(gdir, exist_ok=True)
            pts, angs = [], []
            for f in range(FRAMES):
                pose(name, f, d)
                bpy.context.view_layer.update()
                pm = project(sc, cam, d["mz"].matrix_world.translation)
                pa = project(sc, cam, d["aim"].matrix_world.translation)
                pts.append([round(pm[0], 1), round(pm[1], 1)])
                angs.append(round(math.degrees(math.atan2(pa[1] - pm[1], pa[0] - pm[0])), 1))
                sc.render.filepath = os.path.join(gdir, "f%02d.png" % f)
                bpy.ops.render.render(write_still=True)
            if name == "block":
                meta[name] = dict(muzzle=None, muzzle_angle=None, tip=pts)
            else:
                meta[name] = dict(muzzle=pts, muzzle_angle=angs)
            pose(name, 0, d)
        set_glow(1.0)
        for c in colls.values():
            c.hide_render = False
        for i, c in enumerate(colls.values()):
            c.hide_viewport = i > 0
        if any(nm in info for nm in FLASH_GUNS):
            meta["_flash"] = [os.path.basename(p) for p in build_flash_scene(raw, 2 * FLASH_SIZE)]
        with open(os.path.join(raw, "raw_meta.json"), "w") as fh:
            json.dump(meta, fh, indent=1)
        if not only:
            os.makedirs(ART_DIR, exist_ok=True)
            bpy.ops.wm.save_as_mainfile(filepath=BLEND_GUNS2, compress=True)
            print("SAVED", BLEND_GUNS2)
        print("RAW_DONE", raw)

    # ============================================================ opponent
    def opp_append():
        with bpy.data.libraries.load(CHR_SRC, link=False) as (src, dst):
            dst.objects = list(src.objects)
        sc = bpy.context.scene
        for ob in dst.objects:
            if ob is not None:
                sc.collection.objects.link(ob)
        return bpy.data.objects["CHR-001_rig"]

    def opp_scene():
        sc = bpy.context.scene
        try:
            sc.render.engine = "BLENDER_EEVEE"
        except TypeError as e:
            print("engine:", e)
        try:
            sc.view_settings.view_transform = "Standard"
        except TypeError as e:
            print("view_transform:", e)
        sc.view_settings.look = "None"
        sc.render.resolution_x = SPR_W * SPR_SS
        sc.render.resolution_y = SPR_H * SPR_SS
        sc.render.resolution_percentage = 100
        sc.render.film_transparent = True
        sc.render.image_settings.file_format = "PNG"
        sc.render.image_settings.color_mode = "RGBA"
        sc.render.image_settings.color_depth = "8"
        sc.eevee.taa_render_samples = 32
        sc.render.filter_size = 1.0
        w = bpy.data.worlds.new("SpriteWorld")
        w.use_nodes = True
        bg = next(nd for nd in w.node_tree.nodes if nd.type == "BACKGROUND")
        bg.inputs["Color"].default_value = (0.62, 0.66, 0.74, 1.0)
        bg.inputs["Strength"].default_value = 0.55
        sc.world = w
        ortho = SPR_H * 1.828 / CHAR_PX
        cd = bpy.data.cameras.new("SpriteCam")
        cd.type = "ORTHO"
        cd.sensor_fit = "VERTICAL"
        cd.ortho_scale = ortho
        cam = bpy.data.objects.new("SpriteCam", cd)
        sc.collection.objects.link(cam)
        cam.location = (0.0, -12.0, ortho / 2.0 - FOOT_PX * ortho / SPR_H)
        cam.rotation_euler = Euler((R(90), 0, 0), "XYZ")
        sc.camera = cam

        def sun(name, rot_deg, energy, color):
            ld = bpy.data.lights.new(name, "SUN")
            ld.energy = energy
            ld.color = color
            ld.angle = R(8)
            lo = bpy.data.objects.new(name, ld)
            sc.collection.objects.link(lo)
            lo.rotation_euler = Euler(tuple(R(a) for a in rot_deg), "XYZ")
            return lo

        # fixed to the camera: every direction gets the same light
        sun("Key", (58, 0, -32), 3.2, (1.0, 0.97, 0.92))      # front, upper left
        sun("Fill", (75, 0, 40), 1.1, (0.86, 0.91, 1.0))      # front right, low
        sun("Rim", (-58, 0, 20), 2.6, (0.88, 0.94, 1.0))     # behind, outlines the dark hoodie
        return sc, cam

    def bone_rot(pb, Rm):
        """Rotate a pose bone by an armature-space rotation about its head
        (parents must be at rest)."""
        M = pb.bone.matrix_local.to_3x3()
        pb.rotation_mode = "QUATERNION"
        pb.rotation_quaternion = (M.inverted() @ Rm @ M).to_quaternion()

    def RX(d):
        return Matrix.Rotation(R(d), 3, "X")

    def RY(d):
        return Matrix.Rotation(R(d), 3, "Y")

    def RZ(d):
        return Matrix.Rotation(R(d), 3, "Z")

    ARM_DOWN = 41.0          # from the A pose down to just off the body

    def opp_pose(rig, anim, i):
        """Returns (hop, lean_deg, tilt_deg) for the root and poses the bones."""
        pbs = rig.pose.bones
        for pb in pbs:
            pb.rotation_mode = "QUATERNION"
            pb.rotation_quaternion = (1, 0, 0, 0)
            pb.location = (0, 0, 0)
        armL, armR, legL, legR, out, head = 0.0, 0.0, 0.0, 0.0, 0.0, 0.0
        hop = lean = tilt = 0.0
        if anim == "walk":
            s = [1.0, 0.0, -1.0, 0.0][i]
            legL, legR = -27.0 * s, 27.0 * s       # negative = forward (it faces -Y)
            armL, armR = 26.0 * s, -26.0 * s
        elif anim == "hit":
            k = [0.7, 1.0, 0.45][i]
            armL = armR = -26.0 * k                 # arms fly forward/up
            out = 5.0 * k
            legL, legR = -8.0 * k, 16.0 * k
            head = -12.0 * k
            hop = 0.05 * k
            lean = 13.0 * k
            tilt = 2.5 * k
        bone_rot(pbs["upper_arm.L"], RX(armL) @ RY(ARM_DOWN - out))
        bone_rot(pbs["upper_arm.R"], RX(armR) @ RY(-(ARM_DOWN - out)))
        bone_rot(pbs["thigh.L"], RX(legL))
        bone_rot(pbs["thigh.R"], RX(legR))
        if head:
            bone_rot(pbs["head"], RX(head))
        return hop, lean, tilt

    def lowest_z(objs):
        dg = bpy.context.evaluated_depsgraph_get()
        lo = 1e9
        for ob in objs:
            ev = ob.evaluated_get(dg)
            me = ev.to_mesh()
            mw = ev.matrix_world
            for v in me.vertices:
                z = (mw @ v.co).z
                if z < lo:
                    lo = z
            ev.to_mesh_clear()
        return lo

    def opponent_main(raw):
        os.makedirs(raw, exist_ok=True)
        for ob in list(bpy.data.objects):
            bpy.data.objects.remove(ob, do_unlink=True)
        rig = opp_append()
        if rig.animation_data:
            rig.animation_data.action = None
        sc, cam = opp_scene()
        root = bpy.data.objects.new("OppRoot", None)
        sc.collection.objects.link(root)
        rig.parent = root
        meshes = [o for o in bpy.data.objects if o.type == "MESH" and o.name.startswith("CHR-001")]
        meta = {"files": [], "ortho_scale": cam.data.ortho_scale}
        for d in DIRS:
            for anim, count in ANIMS:
                for i in range(count):
                    root.location = (0, 0, 0)
                    root.rotation_euler = (0, 0, 0)
                    rig.rotation_euler = (0, 0, R(d))
                    hop, lean, tilt = opp_pose(rig, anim, i)
                    # lean away from the camera (+Y), a small stagger in the screen plane
                    root.rotation_euler = Euler((R(-lean), R(tilt), 0), "XYZ")
                    bpy.context.view_layer.update()
                    root.location = (0, 0, -lowest_z(meshes) + hop)
                    bpy.context.view_layer.update()
                    fn = "%03d_%s%d.png" % (d, anim, i)
                    sc.render.filepath = os.path.join(raw, fn)
                    bpy.ops.render.render(write_still=True)
                    meta["files"].append(fn)
        # leave it idle, facing the camera, in the saved file
        root.location = (0, 0, 0)
        root.rotation_euler = (0, 0, 0)
        rig.rotation_euler = (0, 0, 0)
        opp_pose(rig, "idle", 0)
        root.location = (0, 0, -lowest_z(meshes))
        with open(os.path.join(raw, "raw_meta.json"), "w") as fh:
            json.dump(meta, fh, indent=1)
        os.makedirs(ART_DIR, exist_ok=True)
        bpy.ops.wm.save_as_mainfile(filepath=BLEND_OPP, compress=True)
        print("SAVED", BLEND_OPP)
        print("RAW_DONE", raw)

    def blender_main():
        argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
        a = parse_args(argv)
        if a["part"] == "guns":
            guns_main(a["raw"] or RAW_GUNS, a["only"])
        elif a["part"] == "opponent":
            opponent_main(a["raw"] or RAW_OPP)
        else:
            raise SystemExit("blender stage needs --part guns|opponent")


# =============================================================================
# Stage 2: post (normal Python + Pillow)
# =============================================================================
def _save_small(img, path, colors, dither=True):
    from PIL import Image
    if colors:
        q = img.quantize(colors=colors, method=Image.Quantize.FASTOCTREE,
                         dither=Image.Dither.FLOYDSTEINBERG if dither else Image.Dither.NONE)
        q.save(path, optimize=True)
    else:
        img.save(path, optimize=True)


def _down(src, size):
    from PIL import Image
    im = Image.open(src).convert("RGBA")
    if im.size != size:
        im = im.convert("RGBa").resize(size, Image.Resampling.LANCZOS).convert("RGBA")
    return im


def _font(sz):
    from PIL import ImageFont
    try:
        return ImageFont.truetype("arial.ttf", sz)
    except OSError:
        return ImageFont.load_default()


def post_guns(raw, only=None):
    from PIL import Image, ImageDraw
    sys.path.insert(0, HERE)
    import build_guns as bg
    with open(os.path.join(raw, "raw_meta.json")) as fh:
        meta = json.load(fh)
    man_path = os.path.join(HERE, "manifest.json")
    with open(man_path) as fh:
        man = json.load(fh)
    guns = man.get("guns", {})
    quant = int(os.environ.get("AJ_QUANT", "256")) or None
    for name in NEW:
        if (only and name not in only) or name not in meta:
            continue
        gdir = os.path.join(HERE, name)
        os.makedirs(gdir, exist_ok=True)
        for f in range(FRAMES):
            im = _down(os.path.join(raw, name, "f%02d.png" % f), (OUT_SIZE, OUT_SIZE))
            _save_small(im, os.path.join(gdir, "f%02d.png" % f), quant)
        e = {"frames": FRAMES, "fps": FPS, "files": ["f%02d.png" % f for f in range(FRAMES)],
             "muzzle": meta[name]["muzzle"], "muzzle_angle_deg": meta[name]["muzzle_angle"]}
        if meta[name].get("tip"):
            e["tip"] = meta[name]["tip"]
        if name in FLASH_GUNS:
            for i, fl in enumerate(meta["_flash"]):
                im = _down(os.path.join(raw, fl), (FLASH_SIZE, FLASH_SIZE))
                _save_small(im, os.path.join(gdir, "flash%d.png" % i), None)
            e["flash"] = ["flash%d.png" % i for i in range(len(meta["_flash"]))]
        else:
            e["flash"] = None
        if name == "laser":
            e["kind"] = "beam"
            e["loop"] = [1, 8]
            e["note"] = ("no recoil: hold f00 when idle, loop f01-f08 while the beam is on; "
                         "the beam starts at 'muzzle' (emitter tip) and leaves along muzzle_angle_deg")
        if name == "block":
            e["kind"] = "block"
            e["note"] = "f00 held block; f01-f08 place swing. 'tip' = block centre per frame"
        guns[name] = e
    order = list(bg.GUNS) + NEW
    out = {n: guns[n] for n in order if n in guns}
    out.update({n: v for n, v in guns.items() if n not in out})
    fmt = man.get("format", {})
    fmt["frames"] = bg.FRAMES_TEXT
    with open(man_path, "w") as fh:
        json.dump({"format": fmt, "guns": out}, fh, indent=2)

    # contact sheet 2: every frame of every new view model
    cell = 160
    names = [n for n in NEW if os.path.exists(os.path.join(HERE, n, "f00.png"))]
    sheet = Image.new("RGB", (110 + cell * FRAMES, 28 + cell * len(names)), (16, 18, 22))
    dr = ImageDraw.Draw(sheet)
    font = _font(16)
    for f in range(FRAMES):
        dr.text((110 + f * cell + 6, 6), "f%02d" % f, fill=(150, 156, 166), font=font)
    for row, name in enumerate(names):
        y = 28 + row * cell
        dr.line([(0, y), (sheet.width, y)], fill=(40, 44, 52))
        dr.text((10, y + 10), name, fill=(232, 236, 242), font=font)
        for f in range(FRAMES):
            im = Image.open(os.path.join(HERE, name, "f%02d.png" % f)).convert("RGBA")
            im = im.resize((cell, cell), Image.Resampling.LANCZOS)
            sheet.paste(im, (110 + f * cell, y), im)
    sheet.save(os.path.join(HERE, "contact_sheet_2.png"), optimize=True)
    total = sum(os.path.getsize(os.path.join(HERE, n, fn)) for n in NEW
                if os.path.isdir(os.path.join(HERE, n)) for fn in os.listdir(os.path.join(HERE, n)))
    print("NEW_GUN_BYTES", total)


def post_opponent(raw):
    from PIL import Image, ImageDraw
    os.makedirs(OPP_DIR, exist_ok=True)
    with open(os.path.join(raw, "raw_meta.json")) as fh:
        meta = json.load(fh)
    tints = {i: t for i, t in enumerate(HIT_TINT)}
    for fn in meta["files"]:
        im = _down(os.path.join(raw, fn), (SPR_W, SPR_H))
        if "_hit" in fn:
            t = tints.get(int(fn[-5]), 0.0)
            if t > 0:
                r, g, b, a = im.split()
                r = r.point(lambda v: int(v + (255 - v) * t * 0.75))
                g = g.point(lambda v: int(v * (1 - t * 0.55)))
                b = b.point(lambda v: int(v * (1 - t * 0.55)))
                im = Image.merge("RGBA", (r, g, b, a))
        _save_small(im, os.path.join(OPP_DIR, fn), 256, dither=False)
    # measure the idle sprite facing the camera
    ref = Image.open(os.path.join(OPP_DIR, "000_idle0.png")).convert("RGBA")
    bbox = ref.getchannel("A").point(lambda v: 255 if v > 24 else 0).getbbox()
    top, bottom = bbox[1], bbox[3]
    ground_y = SPR_H - FOOT_PX
    man = {
        "sprite_size": [SPR_W, SPR_H],
        "files": "<dir 3 digits>_<anim><n>.png, e.g. 045_walk2.png",
        "directions": DIRS,
        "direction_rule": ("dir = how far the opponent is turned from facing the camera, "
                           "counter-clockwise seen from above. 0 faces the camera, 90 faces "
                           "screen-right, 180 shows its back, 270 faces screen-left (it turned to "
                           "its own right). With the app's yaw (degrees, right/clockwise +, as in "
                           "arena3d::dir): dir = wrap360(yaw_of(camera_pos - opponent_pos) - "
                           "opponent_facing_yaw), rounded to the nearest 45"),
        "animations": {
            "idle": {"frames": 1, "fps": 1, "loop": True},
            "walk": {"frames": 4, "fps": 8, "loop": True,
                     "note": "Minecraft-style straight arm and leg swing: right, pass, left, pass"},
            "hit": {"frames": 3, "fps": 12, "loop": False,
                    "note": "knocked back: leans away from the camera, small hop, arms fly up, "
                            "head snaps back; hit_tint lists any red flash baked in per frame "
                            "(all 0 = none, tint in the app)"},
        },
        "hit_tint": HIT_TINT,
        "ground_y": ground_y,
        "center_x": SPR_W // 2,
        "anchor": "draw so that (center_x, ground_y) sits on the opponent's feet position",
        "character_height_px": bottom - top,
        "character_top_y": top,
        "scale_hint": "scale the sprite by (1.8 blocks in screen px) / character_height_px",
        "model": "owner's CHR-005_minecraft-main_v017 (1.828 m tall incl. hat), orthographic camera",
    }
    with open(os.path.join(OPP_DIR, "manifest.json"), "w") as fh:
        json.dump(man, fh, indent=2)
    # contact sheet: one row per direction, all eight frames, on a mid-dark floor
    cw, ch = 128, 192
    cols = [(a, i) for a, n in ANIMS for i in range(n)]
    sheet = Image.new("RGB", (70 + cw * len(cols), 26 + ch * len(DIRS)), (34, 38, 46))
    dr = ImageDraw.Draw(sheet)
    font = _font(15)
    for c, (a, i) in enumerate(cols):
        dr.text((70 + c * cw + 6, 5), "%s%d" % (a, i), fill=(170, 176, 186), font=font)
    for r, d in enumerate(DIRS):
        y = 26 + r * ch
        dr.line([(0, y), (sheet.width, y)], fill=(54, 58, 68))
        dr.text((10, y + 8), "%03d" % d, fill=(232, 236, 242), font=font)
        gy = y + int(ground_y * ch / SPR_H)
        dr.line([(70, gy), (sheet.width, gy)], fill=(70, 76, 88))
        for c, (a, i) in enumerate(cols):
            im = Image.open(os.path.join(OPP_DIR, "%03d_%s%d.png" % (d, a, i))).convert("RGBA")
            im = im.resize((cw, ch), Image.Resampling.LANCZOS)
            sheet.paste(im, (70 + c * cw, y), im)
    sheet.save(os.path.join(OPP_DIR, "contact_sheet.png"), optimize=True)
    total = sum(os.path.getsize(os.path.join(OPP_DIR, f)) for f in meta["files"])
    print("OPP_BYTES", total, "height_px", bottom - top, "bbox", bbox)


def run_blender(part, raw, only=None, blend=None):
    import shutil
    shutil.rmtree(raw, ignore_errors=True)      # never package stale frames after a crash
    cmd = [BLENDER_EXE, "-b", "--factory-startup", "-noaudio", "--python-exit-code", "1",
           "-P", os.path.abspath(__file__), "--", "--part", part, "--raw", raw]
    if only:
        cmd += ["--only", ",".join(only)]
    print(" ".join('"%s"' % c if " " in c else c for c in cmd))
    r = subprocess.run(cmd)
    if r.returncode != 0:
        raise SystemExit("blender failed: %d" % r.returncode)


if IN_BLENDER:
    blender_main()
elif __name__ == "__main__":
    a = parse_args(sys.argv[1:])
    parts = ["guns", "opponent"] if a["part"] == "all" else [a["part"]]
    for p in parts:                       # strictly one Blender process at a time
        raw = a["raw"] or (RAW_GUNS if p == "guns" else RAW_OPP)
        if not a["post_only"]:
            run_blender(p, raw, a["only"] if p == "guns" else None)
        if p == "guns":
            post_guns(raw, a["only"])
        else:
            post_opponent(raw)
