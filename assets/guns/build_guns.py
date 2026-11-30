"""AimJuster first-person gun view models: model, light and render in Blender.

The app draws its 3D room with a 2D painter, so the guns ship as sprite frames.
This one file does both stages:

  python build_guns.py                 # full rebuild: Blender render + PNG optimise
  python build_guns.py --only rifle    # one gun (does not overwrite guns.blend)
  python build_guns.py --post-only     # re-run the PNG/manifest/contact-sheet step

Stage 1 runs inside Blender (headless, launched by stage 2):
  blender -b --factory-startup -P build_guns.py -- --raw <dir> [--only name]
It models every gun from bevelled parts, renders f00..f08 (idle + recoil) at
2x size into <dir>, renders three muzzle-flash frames, projects the muzzle
point for every frame and saves ~/dev/aimjuster-art/guns.blend (or $AIMJUSTER_ART_DIR).

Stage 2 runs in normal Python with Pillow: downsamples to 512x512 (flash
256x256), optimises the PNGs, writes manifest.json and contact_sheet.png next
to this script.

Coordinates in manifest.json: pixels in the 512x512 frame, origin top-left,
x right, y down. The image's bottom-right corner is the screen's bottom-right.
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

BLENDER_EXE = r"C:\Program Files\Blender Foundation\Blender 5.2\blender.exe"
BLEND_OUT = os.path.join(os.environ.get("AIMJUSTER_ART_DIR", os.path.expanduser("~/dev/aimjuster-art")), "guns.blend")
HERE = os.path.dirname(os.path.abspath(__file__))
DEFAULT_RAW = os.path.join(tempfile.gettempdir(), "aimjuster_guns_raw")

GUNS = ["pistol", "rifle", "smg", "sniper", "shotgun", "sword"]
FRAMES = 9          # f00 idle + f01..f08 recoil
OUT_SIZE = 512
FLASH_SIZE = 256
FPS = 60
FRAMES_TEXT = ("f00 idle, f01-f08 one action: recoil (sword, block: swing; laser: hum loop, "
               "repeat f01-f08 while the beam is on); play once per shot then hold f00")

# Recoil envelope: fast kick over frames 1-2, ease-out settle to idle by 8.
def recoil_k(f):
    if f <= 0:
        return 0.0
    if f == 1:
        return 0.72
    if f == 2:
        return 1.0
    t = (f - 2) / 6.0
    return max(0.0, (1.0 - t) ** 2.6)


# Sword swing envelope (short slash and recover).
SWING_K = [0.0, 0.55, 1.0, 0.86, 0.62, 0.38, 0.18, 0.06, 0.0]
SWING_DEG = 22.0


def parse_args(argv):
    args = {"raw": DEFAULT_RAW, "only": None, "post_only": False, "res": 2 * OUT_SIZE}
    i = 0
    while i < len(argv):
        a = argv[i]
        if a == "--raw":
            args["raw"] = argv[i + 1]
            i += 1
        elif a == "--only":
            args["only"] = argv[i + 1].split(",")
            i += 1
        elif a == "--res":
            args["res"] = int(argv[i + 1])
            i += 1
        elif a == "--post-only":
            args["post_only"] = True
        i += 1
    return args


# =============================================================================
# Stage 1: Blender
# =============================================================================
if IN_BLENDER:
    import bmesh
    from mathutils import Matrix, Vector, Euler
    from bpy_extras.object_utils import world_to_camera_view

    R = math.radians

    def srgb_to_lin(c):
        return c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4

    def hexcol(h, a=1.0):
        h = h.lstrip("#")
        r, g, b = (int(h[i:i + 2], 16) / 255.0 for i in (0, 2, 4))
        return (srgb_to_lin(r), srgb_to_lin(g), srgb_to_lin(b), a)

    # ---------------------------------------------------------------- materials
    def principled(mat):
        return next(n for n in mat.node_tree.nodes if n.type == "BSDF_PRINCIPLED")

    def set_in(node, name, value):
        if name in node.inputs:
            node.inputs[name].default_value = value

    def make_mat(name, hexc, metallic, rough, coat=0.0, emit=0.0, grain=True, bump=0.004):
        mat = bpy.data.materials.new(name)
        mat.use_nodes = True
        nt = mat.node_tree
        p = principled(mat)
        set_in(p, "Base Color", hexcol(hexc))
        set_in(p, "Metallic", metallic)
        set_in(p, "Roughness", rough)
        set_in(p, "Coat Weight", coat)
        set_in(p, "Coat Roughness", 0.25)
        if emit > 0:
            set_in(p, "Emission Color", hexcol(hexc))
            set_in(p, "Emission Strength", emit)
        if grain:
            tc = nt.nodes.new("ShaderNodeTexCoord")
            nz = nt.nodes.new("ShaderNodeTexNoise")
            nz.inputs["Scale"].default_value = 900.0
            nz.inputs["Detail"].default_value = 4.0
            mr = nt.nodes.new("ShaderNodeMapRange")
            mr.inputs["From Min"].default_value = 0.3
            mr.inputs["From Max"].default_value = 0.7
            mr.inputs["To Min"].default_value = max(0.05, rough - 0.07)
            mr.inputs["To Max"].default_value = min(1.0, rough + 0.07)
            nt.links.new(tc.outputs["Object"], nz.inputs["Vector"])
            nt.links.new(nz.outputs["Fac"], mr.inputs["Value"])
            nt.links.new(mr.outputs["Result"], p.inputs["Roughness"])
            if bump > 0:
                bp = nt.nodes.new("ShaderNodeBump")
                bp.inputs["Strength"].default_value = bump
                bp.inputs["Distance"].default_value = 0.0002
                nt.links.new(nz.outputs["Fac"], bp.inputs["Height"])
                nt.links.new(bp.outputs["Normal"], p.inputs["Normal"])
        return mat

    MATS = {}

    def build_materials():
        MATS["metal"] = make_mat("Gunmetal", "#2A2F38", 0.78, 0.36, coat=0.12)
        MATS["metal2"] = make_mat("GunmetalLight", "#3A404B", 0.80, 0.33, coat=0.1)
        MATS["poly"] = make_mat("Polymer", "#111317", 0.0, 0.68, bump=0.015)
        MATS["dark"] = make_mat("BarrelSteel", "#1C1F24", 0.88, 0.30)
        MATS["rubber"] = make_mat("Rubber", "#0F1113", 0.0, 0.85, bump=0.03)
        MATS["seam"] = make_mat("Seam", "#07080A", 0.0, 0.9, grain=False)
        MATS["accent"] = make_mat("Accent", "#E8ECF2", 0.0, 0.3, emit=1.4, grain=False)
        MATS["glass"] = make_mat("Glass", "#0B1420", 0.0, 0.04, coat=1.0, grain=False)
        MATS["shell"] = make_mat("ShellBody", "#232831", 0.0, 0.5)
        MATS["head"] = make_mat("ShellHead", "#6B6A66", 0.9, 0.32)
        # sword pixel palette (own design, not the game's textures)
        MATS["px_out"] = make_mat("PxOutline", "#14171C", 0.3, 0.6, grain=False)
        MATS["px_edge"] = make_mat("PxEdge", "#E8ECF2", 0.2, 0.25, emit=0.6, grain=False)
        MATS["px_steel"] = make_mat("PxSteel", "#AEB6C2", 0.25, 0.35, grain=False)
        MATS["px_steel2"] = make_mat("PxSteelShade", "#7C8693", 0.25, 0.4, grain=False)
        MATS["px_fuller"] = make_mat("PxFuller", "#5A6370", 0.3, 0.4, grain=False)
        MATS["px_guard"] = make_mat("PxGuard", "#2A2F38", 0.4, 0.45, grain=False)
        MATS["px_guard2"] = make_mat("PxGuardLight", "#4B5361", 0.4, 0.4, grain=False)
        MATS["px_grip"] = make_mat("PxGrip", "#16191E", 0.0, 0.6, grain=False)
        MATS["px_wrap"] = make_mat("PxWrap", "#3A414D", 0.0, 0.55, grain=False)

    # ---------------------------------------------------------------- geometry
    def half_w(w, taper, z0, z1, z):
        f = 0.0 if z1 == z0 else (z - z0) / (z1 - z0)
        return 0.5 * w * (1.0 + (taper - 1.0) * f)

    class G:
        """Collects geometry in one bmesh. Profiles are drawn in the side plane
        (x forward, z up) and extruded across y."""

        def __init__(self):
            self.bm = bmesh.new()

        def prism(self, pts, w, y0=0.0, taper=1.0, y_bias=0.0):
            bm = self.bm
            zs = [p[1] for p in pts]
            z0, z1 = min(zs), max(zs)
            L, Rr = [], []
            for x, z in pts:
                hw = half_w(w, taper, z0, z1, z)
                L.append(bm.verts.new((x, y0 + hw + y_bias, z)))
                Rr.append(bm.verts.new((x, y0 - hw + y_bias, z)))
            bm.faces.new(L)
            bm.faces.new(list(reversed(Rr)))
            n = len(pts)
            for i in range(n):
                j = (i + 1) % n
                bm.faces.new((L[i], Rr[i], Rr[j], L[j]))
            return self

        def box(self, x0, x1, z0, z1, w, y0=0.0, taper=1.0):
            return self.prism([(x0, z0), (x1, z0), (x1, z1), (x0, z1)], w, y0, taper)

        def ybox(self, x0, x1, z0, z1, ya, yb):
            """Box between two y planes (for pockets and side strips)."""
            return self.box(x0, x1, z0, z1, abs(yb - ya), 0.5 * (ya + yb))

        def cyl(self, r1, r2, x0, x1, y=0.0, z=0.0, axis="X", seg=32):
            length = x1 - x0
            c = 0.5 * (x0 + x1)
            if axis == "X":
                m = Matrix.Translation((c, y, z)) @ Matrix.Rotation(R(90), 4, "Y")
            elif axis == "Y":
                m = Matrix.Translation((y, c, z)) @ Matrix.Rotation(R(-90), 4, "X")
            else:
                m = Matrix.Translation((y, z, c))
            bmesh.ops.create_cone(self.bm, cap_ends=True, cap_tris=False, segments=seg,
                                  radius1=r1, radius2=r2, depth=length, matrix=m)
            return self

        def finish(self):
            bmesh.ops.recalc_face_normals(self.bm, faces=self.bm.faces)

    COLL = {}

    def link(obj, coll):
        coll.objects.link(obj)

    def make_obj(name, g, mat, parent, coll, bevel=0.0025, segs=3, cuts=None,
                 angle=32, smooth=True):
        g.finish()
        me = bpy.data.meshes.new(name)
        g.bm.to_mesh(me)
        g.bm.free()
        ob = bpy.data.objects.new(name, me)
        link(ob, coll)
        ob.parent = parent
        me.materials.append(MATS[mat])
        if cuts is not None:
            cuts.finish()
            cme = bpy.data.meshes.new(name + "_cut")
            cuts.bm.to_mesh(cme)
            cuts.bm.free()
            cob = bpy.data.objects.new(name + "_cut", cme)
            link(cob, coll)
            cob.parent = parent
            cob.hide_render = True
            cob.display_type = "WIRE"
            bo = ob.modifiers.new("Cut", "BOOLEAN")
            bo.operation = "DIFFERENCE"
            bo.object = cob
            try:
                bo.solver = "EXACT"
                bo.use_self = True
            except (TypeError, AttributeError):
                pass
        if bevel > 0:
            bv = ob.modifiers.new("Bevel", "BEVEL")
            bv.width = bevel
            bv.segments = segs
            bv.limit_method = "ANGLE"
            bv.angle_limit = R(angle)
            bv.use_clamp_overlap = True
            bv.harden_normals = True
        if smooth:
            for p in me.polygons:
                p.use_smooth = True
        return ob

    def empty(name, parent, coll, loc=(0, 0, 0)):
        e = bpy.data.objects.new(name, None)
        e.empty_display_size = 0.02
        link(e, coll)
        e.parent = parent
        e.location = loc
        return e

    # Shared small parts ------------------------------------------------------
    def rail(g_base, g_teeth, x0, x1, z, w=0.022, pitch=0.0105):
        g_base.box(x0, x1, z, z + 0.006, w, taper=0.85)
        x = x0 + 0.004
        while x + 0.0055 < x1 - 0.002:
            g_teeth.prism([(x, z + 0.006), (x + 0.0055, z + 0.006),
                           (x + 0.0048, z + 0.0115), (x + 0.0007, z + 0.0115)],
                          w + 0.002, taper=0.8)
            x += pitch

    def trigger_group(P, C, name, x=0.0, z=0.0, scale=1.0):
        s = scale
        guard = G().prism([(x - 0.046 * s, z - 0.003), (x + 0.036 * s, z - 0.003),
                           (x + 0.036 * s, z - 0.012 * s), (x + 0.020 * s, z - 0.041 * s),
                           (x - 0.040 * s, z - 0.041 * s)], 0.012)
        gcut = G().prism([(x - 0.037 * s, z + 0.002), (x + 0.027 * s, z + 0.002),
                          (x + 0.027 * s, z - 0.013 * s), (x + 0.015 * s, z - 0.033 * s),
                          (x - 0.034 * s, z - 0.033 * s)], 0.04)
        make_obj(name + "_guard", guard, "poly", P, C, bevel=0.0018, cuts=gcut)
        trig = G().prism([(x - 0.006 * s, z - 0.002), (x + 0.003 * s, z - 0.002),
                          (x + 0.001 * s, z - 0.017 * s), (x - 0.004 * s, z - 0.028 * s),
                          (x - 0.010 * s, z - 0.027 * s), (x - 0.006 * s, z - 0.016 * s)], 0.007)
        make_obj(name + "_trigger", trig, "dark", P, C, bevel=0.0012)

    def accent(P, C, name, x0, x1, z, part, h=0.0032):
        """Thin light strip sitting on the +y (camera-facing) side of a part.
        part = (w, taper, z0, z1) of the surface it sits on."""
        w, tp, z0, z1 = part
        hw = half_w(w, tp, z0, z1, z)
        g = G().ybox(x0, x1, z - h / 2, z + h / 2, hw - 0.0012, hw + 0.0007)
        make_obj(name, g, "accent", P, C, bevel=0.0006, segs=2)

    SEAMS = []

    def groove_side(cut, x0, x1, z0, z1, part, depth=0.0011, both=True):
        """Panel line: a near-black inlay just proud of the surface (reads as a
        seam from any angle; boolean hairline grooves caught specular glints).
        Deep (>2 mm) grooves stay real boolean cuts."""
        w, tp, pz0, pz1 = part
        hw = max(half_w(w, tp, pz0, pz1, z0), half_w(w, tp, pz0, pz1, z1))
        if depth >= 0.002:
            cut.ybox(x0, x1, z0, z1, hw - depth, hw + 0.02)
            if both:
                cut.ybox(x0, x1, z0, z1, -hw - 0.02, -hw + depth)
            return
        g = SEAMS[-1]
        g.ybox(x0, x1, z0, z1, hw - 0.0015, hw + 0.00025)
        if both:
            g.ybox(x0, x1, z0, z1, -hw - 0.00025, -hw + 0.0015)

    def slant_groove(cut, x, z0, z1, wd, lean, part, depth=0.0012):
        w, tp, pz0, pz1 = part
        hw = max(half_w(w, tp, pz0, pz1, z0), half_w(w, tp, pz0, pz1, z1))
        pts = [(x, z0), (x + wd, z0), (x + wd + lean, z1), (x + lean, z1)]
        cut.prism(pts, 0.02 + depth, y0=hw + 0.01)
        cut.prism(pts, 0.02 + depth, y0=-hw - 0.01)

    def pins(P, C, name, pts, part, r=0.0030, h=0.0016, mat="metal2", both=True):
        """Pins / screw heads / buttons standing on the side faces of a part."""
        w, tp, z0, z1 = part
        g = G()
        for p_ in pts:
            x, z = p_[0], p_[1]
            rr = p_[2] if len(p_) > 2 else r
            hw = half_w(w, tp, z0, z1, z)
            g.cyl(rr, rr * 0.92, hw - 0.0015, hw + h, y=x, z=z, axis="Y", seg=20)
            if both:
                g.cyl(rr * 0.92, rr, -hw - h, -hw + 0.0015, y=x, z=z, axis="Y", seg=20)
        make_obj(name, g, mat, P, C, bevel=min(0.0006, rr * 0.25), segs=2)

    def side_part(P, C, name, pts, part, t=0.0026, mat="metal2", y_side=1):
        """Small flat part (lever, catch) lying on the +y face."""
        w, tp, z0, z1 = part
        zc = sum(q[1] for q in pts) / len(pts)
        hw = half_w(w, tp, z0, z1, zc)
        make_obj(name, G().prism(pts, t, y0=y_side * (hw + t * 0.5 - 0.0005)), mat, P, C,
                 bevel=0.0007, segs=2)

    # ---------------------------------------------------------------- rifle
    def build_rifle(P, C):
        n = "rifle"
        rec = (0.048, 0.78, 0.035, 0.100)
        cut = G()
        groove_side(cut, 0.052, 0.0545, 0.040, 0.095, rec)
        groove_side(cut, -0.105, 0.17, 0.050, 0.0518, rec)
        cut.ybox(0.075, 0.150, 0.054, 0.066, 0.0195, 0.04)       # side cut-in pocket
        cut.ybox(-0.02, 0.04, 0.084, 0.11, -0.04, -0.006)         # ejection port (right/top)
        make_obj(n + "_upper", G().prism(
            [(-0.13, 0.035), (0.19, 0.035), (0.19, 0.092), (0.175, 0.100),
             (-0.10, 0.100), (-0.13, 0.088)], rec[0], taper=rec[1]),
            "metal", P, C, bevel=0.003, cuts=cut)
        lowc = G()
        groove_side(lowc, -0.08, 0.12, 0.012, 0.0135, (0.044, 1.0, -0.005, 0.035))
        make_obj(n + "_lower", G().prism(
            [(-0.12, -0.005), (0.125, -0.005), (0.15, 0.035), (-0.13, 0.035)], 0.044),
            "poly", P, C, bevel=0.0025, cuts=lowc)
        make_obj(n + "_magwell", G().prism(
            [(0.028, -0.036), (0.118, -0.036), (0.124, -0.004), (0.022, -0.004)], 0.047),
            "poly", P, C, bevel=0.0025)
        low = (0.044, 1.0, -0.005, 0.035)
        pins(P, C, n + "_pins", [(-0.105, 0.016, 0.0034), (0.118, 0.019, 0.0034),
                                 (-0.012, 0.010, 0.0022), (0.016, 0.010, 0.0022)], low)
        pins(P, C, n + "_magrel", [(0.012, 0.024, 0.0042)], low, h=0.0022, mat="metal", both=False)
        side_part(P, C, n + "_selector", [(-0.082, 0.013), (-0.064, 0.027), (-0.059, 0.023),
                                          (-0.077, 0.008)], low)
        side_part(P, C, n + "_boltcatch", [(0.026, 0.020), (0.040, 0.020), (0.042, 0.032),
                                           (0.030, 0.033)], low, mat="metal")
        pins(P, C, n + "_hgscrews", [(0.262, 0.081), (0.372, 0.081), (0.482, 0.081)],
             (0.052, 0.72, 0.028, 0.098), r=0.0026, h=0.0008, mat="dark")
        grp = G()
        for side in (1, -1):
            grp.prism([(-0.093, -0.022), (-0.052, -0.022), (-0.072, -0.118), (-0.104, -0.118)],
                      0.0016, y0=side * (0.016 + 0.0002))
        make_obj(n + "_grippanel", grp, "rubber", P, C, bevel=0.0007, segs=2)
        hg = (0.052, 0.72, 0.028, 0.098)
        hcut = G()
        for i in range(5):
            x = 0.235 + i * 0.055
            hcut.prism([(x, 0.046), (x + 0.036, 0.046), (x + 0.040, 0.066), (x + 0.004, 0.066)],
                       0.06, y0=0.0, taper=1.0)
        # keep the cuts shallow: subtract an inner core from the cutter later via
        # a second, narrower solid (the barrel shows through the slots)
        make_obj(n + "_handguard", G().prism(
            [(0.19, 0.028), (0.50, 0.034), (0.545, 0.047), (0.545, 0.083),
             (0.51, 0.094), (0.19, 0.098)], hg[0], taper=hg[1]),
            "metal", P, C, bevel=0.003, cuts=hcut)
        make_obj(n + "_hgcore", G().cyl(0.021, 0.019, 0.20, 0.54, z=0.064, seg=24),
                 "dark", P, C, bevel=0.0)
        gb, gt = G(), G()
        rail(gb, gt, -0.115, 0.50, 0.100)
        make_obj(n + "_railbase", gb, "metal", P, C, bevel=0.0015)
        make_obj(n + "_railteeth", gt, "metal2", P, C, bevel=0.0007, segs=2)
        # holo-style optic (own design)
        make_obj(n + "_opticbase", G().box(-0.005, 0.105, 0.1115, 0.124, 0.032, taper=0.85),
                 "metal", P, C, bevel=0.002)
        hood_cut = G().box(-0.05, 0.16, 0.131, 0.169, 0.031)
        make_obj(n + "_optichood", G().prism(
            [(0.004, 0.124), (0.104, 0.124), (0.104, 0.170), (0.09, 0.179),
             (0.022, 0.179), (0.004, 0.166)], 0.043, taper=0.86),
            "metal", P, C, bevel=0.0022, cuts=hood_cut)
        make_obj(n + "_opticglass", G().box(0.078, 0.080, 0.131, 0.169, 0.031),
                 "glass", P, C, bevel=0.0)
        make_obj(n + "_opticknob", G().cyl(0.0065, 0.0065, -0.034, -0.020, y=0.06, z=0.146,
                                           axis="Y", seg=20), "metal2", P, C, bevel=0.001)
        make_obj(n + "_barrel", G().cyl(0.0105, 0.0105, 0.54, 0.665, z=0.065), "dark", P, C,
                 bevel=0.001)
        make_obj(n + "_gasblock", G().box(0.553, 0.583, 0.048, 0.082, 0.028), "metal2", P, C,
                 bevel=0.002)
        mcut = G()
        for x in (0.672, 0.688, 0.704):
            mcut.box(x, x + 0.008, 0.071, 0.095, 0.06)
        make_obj(n + "_muzzle", G().cyl(0.0168, 0.0168, 0.655, 0.725, z=0.065, seg=8),
                 "dark", P, C, bevel=0.0018, cuts=mcut)
        make_obj(n + "_mag", G().prism(
            [(0.040, -0.030), (0.046, -0.080), (0.058, -0.130), (0.075, -0.180),
             (0.084, -0.203), (0.150, -0.197), (0.142, -0.170), (0.128, -0.120),
             (0.118, -0.075), (0.112, -0.030)], 0.028), "poly", P, C, bevel=0.003)
        make_obj(n + "_magplate", G().prism(
            [(0.080, -0.212), (0.156, -0.205), (0.151, -0.195), (0.083, -0.201)], 0.032),
            "metal2", P, C, bevel=0.0015)
        make_obj(n + "_grip", G().prism(
            [(-0.092, -0.004), (-0.038, -0.004), (-0.048, -0.035), (-0.072, -0.135),
             (-0.080, -0.145), (-0.118, -0.145), (-0.122, -0.135), (-0.100, -0.040)], 0.032),
            "poly", P, C, bevel=0.004)
        trigger_group(P, C, n, x=0.0, z=-0.004)
        make_obj(n + "_tube", G().cyl(0.015, 0.015, -0.30, -0.12, z=0.065), "metal", P, C,
                 bevel=0.0015)
        scut = G().prism([(-0.33, 0.02), (-0.24, 0.035), (-0.24, 0.07), (-0.33, 0.07)], 0.08)
        make_obj(n + "_stock", G().prism(
            [(-0.37, -0.03), (-0.22, 0.025), (-0.20, 0.03), (-0.20, 0.098), (-0.37, 0.106),
             (-0.40, 0.09), (-0.40, -0.03)], 0.04, taper=0.85), "poly", P, C, bevel=0.004,
            cuts=scut)
        make_obj(n + "_chargh", G().box(-0.135, -0.118, 0.090, 0.099, 0.064), "metal2", P, C,
                 bevel=0.0015)
        accent(P, C, n + "_accent", -0.09, 0.48, 0.077, rec)
        return (0.727, 0.0, 0.065)

    # ---------------------------------------------------------------- pistol
    def build_pistol(P, C):
        n = "pistol"
        slide_e = empty(n + "_slide", P, C)
        S = slide_e
        # slide = lower body with near-vertical flanks + a narrower chamfered roof
        sl = (0.030, 0.95, 0.058, 0.087)
        roof = (0.0285, 0.52, 0.087, 0.097)
        cut = G()
        for i in range(6):
            slant_groove(cut, -0.076 + i * 0.0068, 0.062, 0.0865, 0.0026, -0.0035, sl)
        for i in range(4):
            slant_groove(cut, 0.062 + i * 0.0068, 0.062, 0.0865, 0.0026, -0.0035, sl)
        cut.ybox(-0.022, 0.026, 0.083, 0.11, -0.03, -0.004)          # ejection port
        cut.cyl(0.0086, 0.0086, 0.10, 0.13, z=0.076, seg=24)         # muzzle bore in slide
        groove_side(cut, -0.05, 0.05, 0.0655, 0.0667, sl, both=False)
        for sgn in (1, -1):                                          # side cut-in windows
            cut.prism([(0.030, 0.075), (0.088, 0.075), (0.094, 0.0805), (0.088, 0.086),
                       (0.036, 0.086)], 0.02,
                      y0=sgn * (half_w(sl[0], sl[1], sl[2], sl[3], 0.08) + 0.0085))
        cut.prism([(0.104, 0.0875), (0.125, 0.0875), (0.125, 0.074)], 0.06)   # chamfered nose
        make_obj(n + "_slidebody", G().prism(
            [(-0.086, 0.058), (0.104, 0.058), (0.115, 0.066), (0.115, 0.087),
             (-0.088, 0.087), (-0.088, 0.062)], sl[0], taper=sl[1]),
            "metal", S, C, bevel=0.0022, cuts=cut)
        rcut = G()
        rcut.box(0.022, 0.086, 0.0925, 0.11, 0.0095)                 # top window
        rcut.ybox(-0.022, 0.026, 0.083, 0.11, -0.03, -0.004)
        make_obj(n + "_slideroof", G().prism(
            [(-0.082, 0.087), (0.104, 0.087), (0.096, 0.097), (-0.076, 0.097)],
            roof[0], taper=roof[1]), "metal", S, C, bevel=0.0016, cuts=rcut, angle=20)
        rs_cut = G().box(-0.09, -0.06, 0.1015, 0.112, 0.0045)
        make_obj(n + "_rearsight", G().prism(
            [(-0.080, 0.0965), (-0.066, 0.0965), (-0.066, 0.1065), (-0.074, 0.1065)], 0.020,
            taper=0.8), "dark", S, C, bevel=0.0012, cuts=rs_cut)
        make_obj(n + "_frontsight", G().prism(
            [(0.088, 0.0965), (0.097, 0.0965), (0.097, 0.1055), (0.092, 0.1055)], 0.0045),
            "dark", S, C, bevel=0.0008)
        make_obj(n + "_barrelhood", G().box(-0.020, 0.026, 0.084, 0.0945, 0.0175),
                 "dark", S, C, bevel=0.001)
        pins(S, C, n + "_slidepins", [(-0.050, 0.064, 0.0022)], sl, h=0.0008, mat="dark")
        side_part(P, C, n + "_slidestop", [(-0.010, 0.052), (0.030, 0.052), (0.032, 0.058),
                                           (-0.006, 0.060)], (0.028, 1.0, 0.030, 0.058), mat="dark")
        pins(P, C, n + "_framepins", [(0.040, 0.040, 0.0026), (-0.065, 0.045, 0.0026)],
             (0.028, 1.0, 0.030, 0.058), h=0.0010)
        side_part(P, C, n + "_safety", [(-0.078, 0.048), (-0.060, 0.050), (-0.060, 0.055),
                                        (-0.080, 0.055)], (0.028, 1.0, 0.030, 0.058), mat="metal")
        accent(P, C, n + "_accent", -0.055, 0.092, 0.0715, sl)
        # move the accent with the slide
        bpy.data.objects[n + "_accent"].parent = S
        bcut = G().cyl(0.0046, 0.0046, 0.10, 0.13, z=0.076, seg=20)
        make_obj(n + "_barrel", G().cyl(0.0079, 0.0079, 0.06, 0.117, z=0.076, seg=28),
                 "dark", P, C, bevel=0.0008, cuts=bcut)
        fr = (0.028, 1.0, 0.030, 0.058)
        fcut = G()
        for i in range(3):
            fcut.box(0.050 + i * 0.016, 0.058 + i * 0.016, 0.0, 0.0335, 0.04)
        groove_side(fcut, -0.02, 0.10, 0.044, 0.0452, fr)
        make_obj(n + "_frame", G().prism(
            [(-0.082, 0.030), (0.108, 0.030), (0.111, 0.043), (0.104, 0.058),
             (-0.084, 0.058)], fr[0]), "poly", P, C, bevel=0.0022, cuts=fcut)
        gp = (0.031, 1.0, -0.086, 0.031)
        win = [(-0.081, 0.012), (-0.042, 0.012), (-0.056, -0.062), (-0.091, -0.062)]
        gcut = G()
        for side in (1, -1):
            gcut.prism(win, 0.02, y0=side * (0.0155 - 0.0025 + 0.01))
        make_obj(n + "_grip", G().prism(
            [(-0.086, 0.031), (-0.031, 0.031), (-0.035, 0.0), (-0.052, -0.078),
             (-0.060, -0.086), (-0.098, -0.086), (-0.102, -0.078), (-0.094, -0.01)], gp[0]),
            "poly", P, C, bevel=0.0035, cuts=gcut)
        # grooved rubber panels sitting 0.5 mm down inside the pockets
        panel, pcut = G(), G()
        inner = [(-0.0795, 0.0105), (-0.0435, 0.0105), (-0.0573, -0.0605), (-0.0897, -0.0605)]
        for side in (1, -1):
            panel.prism(inner, 0.0022, y0=side * (0.0155 - 0.0025 + 0.0011))
            for k in range(9):
                z = 0.004 - k * 0.0075
                pcut.box(-0.10, -0.03, z, z + 0.0028, 0.012, y0=side * (0.0155 + 0.0026))
        make_obj(n + "_grippanel", panel, "rubber", P, C, bevel=0.0005, segs=2, cuts=pcut)
        make_obj(n + "_backstrap", G().prism(
            [(-0.088, 0.030), (-0.093, 0.030), (-0.104, -0.006), (-0.106, -0.074),
             (-0.099, -0.080), (-0.098, -0.010)], 0.0325), "metal2", P, C, bevel=0.0015)
        make_obj(n + "_magbase", G().prism(
            [(-0.103, -0.094), (-0.054, -0.094), (-0.058, -0.084), (-0.101, -0.084)], 0.033),
            "metal2", P, C, bevel=0.0015)
        trigger_group(P, C, n, x=-0.002, z=0.031, scale=0.8)
        return (0.118, 0.0, 0.076)

    # ---------------------------------------------------------------- smg
    def build_smg(P, C):
        n = "smg"
        rec = (0.050, 0.75, 0.020, 0.095)
        cut = G()
        for i in range(3):
            slant_groove(cut, 0.090 + i * 0.016, 0.040, 0.072, 0.007, 0.010, rec, depth=0.003)
        groove_side(cut, -0.15, 0.02, 0.058, 0.0592, rec)
        groove_side(cut, 0.03, 0.0315, 0.028, 0.088, rec)
        cut.ybox(-0.10, -0.02, 0.030, 0.050, 0.0215, 0.05)          # cut-in pocket
        cut.ybox(-0.04, 0.02, 0.080, 0.11, -0.04, -0.008)           # ejection port
        make_obj(n + "_receiver", G().prism(
            [(-0.16, 0.020), (0.10, 0.020), (0.16, 0.034), (0.172, 0.046), (0.172, 0.083),
             (0.142, 0.095), (-0.125, 0.095), (-0.16, 0.080)], rec[0], taper=rec[1]),
            "metal", P, C, bevel=0.003, cuts=cut)
        make_obj(n + "_lower", G().prism(
            [(-0.10, -0.010), (0.112, -0.010), (0.14, 0.022), (-0.14, 0.022)], 0.046),
            "poly", P, C, bevel=0.0025)
        scut = G()
        for i in range(4):
            scut.box(0.180 + i * 0.013, 0.187 + i * 0.013, 0.067, 0.09, 0.06)
        make_obj(n + "_shroud", G().cyl(0.0165, 0.0165, 0.165, 0.238, z=0.060, seg=12),
                 "metal2", P, C, bevel=0.0015, cuts=scut)
        make_obj(n + "_barrelin", G().cyl(0.0085, 0.0085, 0.17, 0.236, z=0.060, seg=20),
                 "dark", P, C, bevel=0.0)
        ccut = G().cyl(0.0055, 0.0055, 0.23, 0.30, z=0.060, seg=20)
        make_obj(n + "_comp", G().cyl(0.0135, 0.0125, 0.236, 0.266, z=0.060, seg=8),
                 "dark", P, C, bevel=0.0015, cuts=ccut)
        make_obj(n + "_mag", G().prism(
            [(0.036, -0.012), (0.086, -0.012), (0.100, -0.188), (0.050, -0.188)], 0.026),
            "poly", P, C, bevel=0.003)
        make_obj(n + "_magplate", G().prism(
            [(0.047, -0.198), (0.104, -0.198), (0.101, -0.186), (0.049, -0.186)], 0.030),
            "metal2", P, C, bevel=0.0015)
        make_obj(n + "_grip", G().prism(
            [(-0.092, -0.008), (-0.040, -0.008), (-0.050, -0.035), (-0.070, -0.125),
             (-0.078, -0.133), (-0.112, -0.133), (-0.116, -0.124), (-0.100, -0.040)], 0.031),
            "poly", P, C, bevel=0.004)
        make_obj(n + "_fgrip", G().prism(
            [(0.118, 0.021), (0.158, 0.021), (0.150, -0.072), (0.142, -0.080),
             (0.124, -0.080), (0.120, -0.070)], 0.027, taper=1.12), "poly", P, C, bevel=0.0035)
        trigger_group(P, C, n, x=0.0, z=-0.010)
        gb, gt = G(), G()
        rail(gb, gt, -0.11, 0.135, 0.095)
        make_obj(n + "_railbase", gb, "metal", P, C, bevel=0.0015)
        make_obj(n + "_railteeth", gt, "metal2", P, C, bevel=0.0007, segs=2)
        make_obj(n + "_sightbase", G().box(-0.020, 0.062, 0.1065, 0.115, 0.028, taper=0.85),
                 "metal", P, C, bevel=0.0015)
        hcut = G().box(-0.05, 0.12, 0.119, 0.149, 0.024)
        make_obj(n + "_sighthoop", G().prism(
            [(0.024, 0.115), (0.046, 0.115), (0.046, 0.146), (0.040, 0.153), (0.030, 0.153),
             (0.024, 0.146)], 0.033, taper=0.9), "metal", P, C, bevel=0.0015, cuts=hcut)
        make_obj(n + "_sightglass", G().box(0.034, 0.0355, 0.119, 0.149, 0.024),
                 "glass", P, C, bevel=0.0)
        make_obj(n + "_sightrear", G().prism(
            [(-0.016, 0.115), (0.010, 0.115), (0.010, 0.121), (-0.012, 0.121)], 0.024),
            "metal2", P, C, bevel=0.001)
        make_obj(n + "_chknob", G().cyl(0.0055, 0.0065, 0.024, 0.040, y=0.12, z=0.074,
                                        axis="Y", seg=16), "metal2", P, C, bevel=0.001)
        rods = G()
        for y in (0.017, -0.017):
            rods.cyl(0.0045, 0.0045, -0.33, -0.14, y=y, z=0.070, seg=16)
        make_obj(n + "_stockrods", rods, "metal2", P, C, bevel=0.0008)
        make_obj(n + "_butt", G().prism(
            [(-0.345, -0.03), (-0.325, -0.03), (-0.325, 0.095), (-0.345, 0.095)], 0.046),
            "rubber", P, C, bevel=0.004)
        accent(P, C, n + "_accent", -0.13, 0.155, 0.0745, rec)
        low = (0.046, 1.0, -0.010, 0.022)
        pins(P, C, n + "_pins", [(-0.12, 0.006, 0.0032), (0.10, 0.006, 0.0032),
                                 (-0.010, 0.000, 0.0022), (0.018, 0.000, 0.0022)], low)
        side_part(P, C, n + "_selector", [(-0.085, 0.002), (-0.066, 0.016), (-0.061, 0.012),
                                          (-0.080, -0.003)], low)
        pins(P, C, n + "_magrel", [(0.026, 0.010, 0.0042)], low, h=0.0022, mat="metal",
             both=False)
        pins(P, C, n + "_rxscrews", [(-0.14, 0.035), (0.150, 0.083)], rec, r=0.0026, h=0.0008,
             mat="dark")
        return (0.268, 0.0, 0.060)

    # ---------------------------------------------------------------- sniper
    def build_sniper(P, C):
        n = "sniper"
        rec = (0.046, 0.80, 0.035, 0.095)
        cut = G()
        groove_side(cut, -0.10, 0.20, 0.050, 0.0512, rec)
        groove_side(cut, 0.10, 0.1015, 0.04, 0.09, rec)
        cut.ybox(-0.07, 0.02, 0.080, 0.11, -0.04, -0.006)
        make_obj(n + "_receiver", G().prism(
            [(-0.12, 0.040), (-0.114, 0.035), (0.22, 0.035), (0.22, 0.095), (-0.10, 0.095),
             (-0.12, 0.084)], rec[0], taper=rec[1]), "metal", P, C, bevel=0.003, cuts=cut)
        fe = (0.054, 0.70, 0.020, 0.096)
        fcut = G()
        for i in range(5):
            x = 0.26 + i * 0.07
            for z0, z1 in ((0.040, 0.050), (0.060, 0.070)):
                fcut.prism([(x, z0), (x + 0.045, z0), (x + 0.050, 0.5 * (z0 + z1)), (x + 0.045, z1),
                            (x, z1), (x - 0.005, 0.5 * (z0 + z1))], 0.08)
        make_obj(n + "_forend", G().prism(
            [(0.20, 0.020), (0.62, 0.031), (0.65, 0.044), (0.65, 0.084), (0.62, 0.092),
             (0.20, 0.096)], fe[0], taper=fe[1]), "metal", P, C, bevel=0.003, cuts=fcut)
        make_obj(n + "_fecore", G().cyl(0.020, 0.018, 0.21, 0.64, z=0.060, seg=24), "dark", P, C,
                 bevel=0.0)
        lw = (0.050, 1.0, -0.005, 0.035)
        lcut = G()
        groove_side(lcut, -0.125, -0.035, 0.004, 0.026, lw, depth=0.003)
        groove_side(lcut, 0.128, 0.195, 0.004, 0.026, lw, depth=0.003)
        make_obj(n + "_lower", G().prism(
            [(-0.14, -0.005), (0.20, -0.005), (0.215, 0.035), (-0.14, 0.035)], lw[0]),
            "poly", P, C, bevel=0.0025, cuts=lcut)
        pins(P, C, n + "_lowpins", [(-0.02, 0.016, 0.0032), (0.115, 0.016, 0.0032)], lw)
        flc = G()
        for (yy, zz, ww, hh) in ((0, 0.0775, 0.005, 0.004), (0.0125, 0.065, 0.004, 0.005),
                                 (-0.0125, 0.065, 0.004, 0.005)):
            if yy == 0:
                flc.box(0.67, 0.93, zz - 0.0012, zz + 0.01, ww)
            else:
                flc.box(0.67, 0.93, zz - hh / 2, zz + hh / 2, 0.006, y0=yy + math.copysign(0.002, yy))
        make_obj(n + "_barrel", G().cyl(0.0128, 0.0118, 0.64, 0.975, z=0.065, seg=32),
                 "dark", P, C, bevel=0.001, cuts=flc)
        bcut = G()
        for x in (0.985, 1.003, 1.021):
            bcut.box(x, x + 0.011, 0.054, 0.077, 0.08)
        bcut.cyl(0.006, 0.006, 0.96, 1.07, z=0.065, seg=20)
        make_obj(n + "_brake", G().prism(
            [(0.972, 0.050), (1.042, 0.050), (1.042, 0.080), (0.972, 0.080)], 0.034,
            taper=0.78), "dark", P, C, bevel=0.002, cuts=bcut)
        gb, gt = G(), G()
        rail(gb, gt, -0.11, 0.30, 0.095, w=0.022)
        make_obj(n + "_railbase", gb, "metal", P, C, bevel=0.0015)
        make_obj(n + "_railteeth", gt, "metal2", P, C, bevel=0.0007, segs=2)
        zs = 0.138
        scope = G()
        scope.cyl(0.0168, 0.0168, -0.06, 0.24, z=zs, seg=40)
        scope.cyl(0.0168, 0.0262, 0.24, 0.292, z=zs, seg=40)
        scope.cyl(0.0262, 0.0262, 0.292, 0.345, z=zs, seg=40)
        scope.cyl(0.0222, 0.0168, -0.10, -0.06, z=zs, seg=40)
        scope.cyl(0.0222, 0.0222, -0.165, -0.10, z=zs, seg=40)
        lens_cut = G()
        lens_cut.cyl(0.0225, 0.0225, 0.338, 0.36, z=zs, seg=40)
        lens_cut.cyl(0.0185, 0.0185, -0.18, -0.159, z=zs, seg=40)
        make_obj(n + "_scope", scope, "metal", P, C, bevel=0.0015, cuts=lens_cut, angle=20)
        lens = G()
        lens.cyl(0.0226, 0.0226, 0.336, 0.339, z=zs, seg=40)
        lens.cyl(0.0186, 0.0186, -0.160, -0.157, z=zs, seg=40)
        make_obj(n + "_lens", lens, "glass", P, C, bevel=0.0)
        tur = G()
        tur.cyl(0.0105, 0.0105, zs + 0.012, zs + 0.034, y=0.09, z=0.0, axis="Z", seg=28)
        tur.cyl(0.0105, 0.0105, 0.012, 0.034, y=0.09, z=zs, axis="Y", seg=28)
        tur.cyl(0.0105, 0.0105, -0.034, -0.012, y=0.09, z=zs, axis="Y", seg=28)
        make_obj(n + "_turrets", tur, "metal2", P, C, bevel=0.0012)
        saddle = G().box(0.075, 0.105, zs - 0.004, zs + 0.016, 0.036)
        make_obj(n + "_saddle", saddle, "metal", P, C, bevel=0.002)
        rings = G()
        for x in (0.0, 0.17):
            rings.cyl(0.0205, 0.0205, x - 0.008, x + 0.008, z=zs, seg=32)
            rings.box(x - 0.009, x + 0.009, 0.106, zs - 0.012, 0.024)
        make_obj(n + "_rings", rings, "metal2", P, C, bevel=0.0015)
        bolt = G()
        bolt.cyl(0.0045, 0.0045, -0.024, -0.058, y=-0.075, z=0.068, axis="Y", seg=16)
        make_obj(n + "_bolt", bolt, "dark", P, C, bevel=0.0008)
        make_obj(n + "_boltknob", G().cyl(0.0095, 0.0095, -0.068, -0.054, y=-0.075, z=0.068,
                                          axis="Y", seg=24), "dark", P, C, bevel=0.003)
        make_obj(n + "_shroud", G().cyl(0.017, 0.015, -0.165, -0.12, z=0.068, seg=24),
                 "metal2", P, C, bevel=0.002)
        mg = (0.030, 1.0, -0.072, -0.005)
        mcut = G()
        for z in (-0.022, -0.034, -0.046, -0.058):
            groove_side(mcut, 0.040, 0.104, z, z + 0.0035, mg, depth=0.0022)
        make_obj(n + "_mag", G().prism(
            [(0.030, -0.005), (0.112, -0.005), (0.114, -0.072), (0.032, -0.072)], 0.030),
            "poly", P, C, bevel=0.0025, cuts=mcut)
        make_obj(n + "_magplate", G().prism(
            [(0.026, -0.083), (0.120, -0.078), (0.117, -0.0705), (0.029, -0.0715)], 0.034),
            "metal2", P, C, bevel=0.0018)
        make_obj(n + "_grip", G().prism(
            [(-0.100, -0.004), (-0.050, -0.004), (-0.056, -0.030), (-0.072, -0.130),
             (-0.080, -0.138), (-0.114, -0.138), (-0.118, -0.130), (-0.106, -0.035)], 0.032),
            "poly", P, C, bevel=0.004)
        trigger_group(P, C, n, x=-0.010, z=-0.004)
        sk = G()
        sk.prism([(-0.135, 0.058), (-0.135, 0.092), (-0.46, 0.100), (-0.46, 0.074)], 0.030,
                 taper=0.8)
        sk.prism([(-0.135, -0.004), (-0.135, 0.030), (-0.44, -0.036), (-0.44, -0.066)], 0.030,
                 taper=0.9)
        make_obj(n + "_stock", sk, "poly", P, C, bevel=0.0035)
        make_obj(n + "_stockjoint", G().box(-0.15, -0.12, -0.004, 0.094, 0.036, taper=0.85),
                 "metal2", P, C, bevel=0.003)
        make_obj(n + "_cheek", G().prism(
            [(-0.37, 0.098), (-0.22, 0.095), (-0.225, 0.115), (-0.36, 0.120)], 0.026, taper=0.8),
            "metal", P, C, bevel=0.003)
        make_obj(n + "_cheekpost", G().box(-0.30, -0.29, 0.090, 0.100, 0.012), "dark", P, C,
                 bevel=0.001)
        make_obj(n + "_buttpad", G().box(-0.485, -0.458, -0.072, 0.104, 0.034), "rubber", P, C,
                 bevel=0.004)
        pins(P, C, n + "_stockpins", [(-0.135, 0.075), (-0.135, 0.013)],
             (0.036, 0.85, -0.004, 0.094), r=0.0035)
        bip = G()
        for y in (0.013, -0.013):
            bip.cyl(0.0048, 0.0048, 0.40, 0.60, y=y, z=0.012, seg=16)
        make_obj(n + "_bipod", bip, "dark", P, C, bevel=0.0008)
        make_obj(n + "_bipodmount", G().box(0.585, 0.615, 0.004, 0.026, 0.040), "metal2", P, C,
                 bevel=0.0018)
        accent(P, C, n + "_accent_r", -0.10, 0.21, 0.0755, rec)
        accent(P, C, n + "_accent_f", 0.21, 0.62, 0.0755, fe)
        return (1.043, 0.0, 0.065)

    # ---------------------------------------------------------------- shotgun
    def build_shotgun(P, C):
        n = "shotgun"
        pump_e = empty(n + "_pump", P, C)
        rec = (0.050, 0.78, 0.020, 0.103)
        cut = G()
        groove_side(cut, -0.12, 0.14, 0.081, 0.0822, rec)
        groove_side(cut, 0.10, 0.1015, 0.03, 0.10, rec)
        cut.ybox(-0.02, 0.10, 0.003, 0.03, -0.012, 0.012)            # loading port
        cut.ybox(0.0, 0.08, 0.075, 0.12, -0.04, -0.008)              # ejection port
        make_obj(n + "_receiver", G().prism(
            [(-0.13, 0.020), (0.15, 0.020), (0.15, 0.097), (0.125, 0.103), (-0.10, 0.103),
             (-0.13, 0.090)], rec[0], taper=rec[1]), "metal", P, C, bevel=0.003, cuts=cut)
        make_obj(n + "_lower", G().prism(
            [(-0.11, 0.000), (0.10, 0.000), (0.12, 0.020), (-0.13, 0.020)], 0.044),
            "poly", P, C, bevel=0.0025)
        hw = half_w(rec[0], rec[1], rec[2], rec[3], 0.055)
        make_obj(n + "_carrier", G().ybox(-0.070, 0.062, 0.032, 0.074, hw - 0.001, hw + 0.004),
                 "poly", P, C, bevel=0.0015)
        sb, sh = G(), G()
        for i in range(4):
            x = -0.050 + i * 0.0275
            yy = hw + 0.004 + 0.0105
            sb.cyl(0.0105, 0.0105, 0.040, 0.092, y=x, z=yy, axis="Z", seg=24)
            sh.cyl(0.0112, 0.0112, 0.026, 0.040, y=x, z=yy, axis="Z", seg=24)
        # axis Z: cyl(y=x position, z=y position)
        make_obj(n + "_shells", sb, "shell", P, C, bevel=0.0015)
        make_obj(n + "_shellheads", sh, "head", P, C, bevel=0.0012)
        make_obj(n + "_barrel", G().cyl(0.0145, 0.0145, 0.15, 0.66, z=0.077, seg=36), "dark", P, C,
                 bevel=0.001)
        rib = G()
        rib.box(0.16, 0.655, 0.0935, 0.0965, 0.008)
        x = 0.17
        while x < 0.65:
            rib.box(x, x + 0.006, 0.090, 0.0935, 0.004)
            x += 0.035
        make_obj(n + "_rib", rib, "metal2", P, C, bevel=0.0006, segs=2)
        make_obj(n + "_bead", G().cyl(0.0026, 0.0022, 0.0965, 0.103, y=0.646, z=0.0, axis="Z",
                                      seg=16), "metal2", P, C, bevel=0.0008)
        make_obj(n + "_tube", G().cyl(0.0125, 0.0125, 0.15, 0.60, z=0.045, seg=32), "metal", P, C,
                 bevel=0.001)
        make_obj(n + "_tubecap", G().cyl(0.0145, 0.0135, 0.60, 0.628, z=0.045, seg=10),
                 "metal2", P, C, bevel=0.0015)
        make_obj(n + "_clamp", G().box(0.578, 0.596, 0.034, 0.088, 0.034, taper=0.9), "metal2",
                 P, C, bevel=0.0018)
        chc = G()
        for xx in (0.665, 0.679):
            chc.box(xx, xx + 0.007, 0.084, 0.10, 0.06)
        chc.cyl(0.0105, 0.0105, 0.64, 0.72, z=0.077, seg=24)
        make_obj(n + "_choke", G().cyl(0.0172, 0.0172, 0.655, 0.695, z=0.077, seg=8), "dark",
                 P, C, bevel=0.0018, cuts=chc)
        pf = (0.050, 0.85, 0.022, 0.072)
        pcut = G()
        for i in range(8):
            groove_side(pcut, 0.236 + i * 0.019, 0.242 + i * 0.019, 0.030, 0.066, pf, depth=0.0025)
        make_obj(n + "_forend", G().prism(
            [(0.22, 0.022), (0.40, 0.022), (0.41, 0.032), (0.41, 0.064), (0.40, 0.072),
             (0.22, 0.072), (0.21, 0.064), (0.21, 0.030)], pf[0], taper=pf[1]),
            "poly", pump_e, C, bevel=0.003, cuts=pcut)
        gr = G()
        gr.box(-0.08, 0.12, 0.103, 0.108, 0.020, taper=0.85)
        make_obj(n + "_railbase", gr, "metal", P, C, bevel=0.0012)
        ring_cut = G().cyl(0.0052, 0.0052, -0.11, -0.05, z=0.128, seg=24)
        ghost = G()
        ghost.cyl(0.0095, 0.0095, -0.088, -0.080, z=0.128, seg=28)
        ghost.prism([(-0.094, 0.108), (-0.074, 0.108), (-0.080, 0.122), (-0.088, 0.122)], 0.020)
        make_obj(n + "_ghost", ghost, "metal2", P, C, bevel=0.0012, cuts=ring_cut)
        make_obj(n + "_grip", G().prism(
            [(-0.092, 0.000), (-0.040, 0.000), (-0.050, -0.030), (-0.072, -0.130),
             (-0.080, -0.140), (-0.118, -0.140), (-0.122, -0.130), (-0.100, -0.035)], 0.033),
            "poly", P, C, bevel=0.004)
        trigger_group(P, C, n, x=0.0, z=0.0)
        make_obj(n + "_stocktube", G().cyl(0.0158, 0.0158, -0.31, -0.125, z=0.074, seg=32),
                 "metal", P, C, bevel=0.0015)
        rings = G()
        for x in (-0.20, -0.235, -0.27):
            rings.cyl(0.0172, 0.0172, x - 0.004, x + 0.004, z=0.074, seg=32)
        make_obj(n + "_tuberings", rings, "metal2", P, C, bevel=0.0012)
        make_obj(n + "_endplate", G().box(-0.135, -0.122, 0.040, 0.100, 0.044, taper=0.85),
                 "metal2", P, C, bevel=0.002)
        make_obj(n + "_stock", G().prism(
            [(-0.29, 0.040), (-0.29, 0.100), (-0.46, 0.092), (-0.48, 0.076), (-0.48, -0.075),
             (-0.44, -0.075), (-0.33, 0.040)], 0.040, taper=0.85), "poly", P, C, bevel=0.004)
        accent(P, C, n + "_accent", -0.115, 0.145, 0.088, rec)
        return (0.697, 0.0, 0.077)

    # ---------------------------------------------------------------- sword
    def sword_pattern():
        """Own 16x16 pixel design, drawn on the anti-diagonal (pommel bottom-left,
        tip top-right). s = c + r runs across the blade, t = c - r along it."""
        cells = {}
        for r in range(16):
            for c in range(16):
                s, t = c + r, c - r
                k = None
                if -1 <= t <= 11 and 13 <= s <= 17:
                    k = {13: "px_out", 14: "px_edge", 15: "px_steel", 16: "px_steel2",
                         17: "px_out"}[s]
                    if s == 15 and 0 <= t <= 7:
                        k = "px_fuller"
                    if t == 11 and s in (13, 17):
                        k = "px_out"
                if t == 12 and s in (14, 16):
                    k = "px_out"
                if t == 13 and s == 15:
                    k = "px_out"
                if -4 <= t <= -2 and 10 <= s <= 20:
                    if t == -4 or s in (10, 20) or (t == -2 and s in (11, 19)):
                        k = "px_out"
                    elif t == -3 and s == 15:
                        k = "px_edge"
                    elif t == -3 and s in (13, 17):
                        k = "px_guard2"
                    else:
                        k = "px_guard"
                if -10 <= t <= -5 and 14 <= s <= 17:
                    if s in (14, 17):
                        k = "px_out"
                    else:
                        k = "px_wrap" if t in (-6, -9) else "px_grip"
                if -13 <= t <= -11 and 13 <= s <= 18:
                    if t == -13 or s in (13, 18):
                        k = "px_out"
                    else:
                        k = "px_guard2" if (t == -12 and s in (15, 16)) else "px_guard"
                if k:
                    cells[(c, r)] = k
        return cells

    def build_sword(P, C):
        n = "sword"
        px = 0.032
        cells = sword_pattern()
        # pivot at the handle centre (t = -7.5, s = 15.5) -> c = 4, r = 11.5
        cx, cz = 4.0, 15 - 11.5
        groups = {}
        for (c, r), k in cells.items():
            groups.setdefault(k, G())
            x0 = (c - cx) * px
            z0 = ((15 - r) - cz) * px
            groups[k].box(x0, x0 + px, z0, z0 + px, px * (0.9 if k != "px_edge" else 0.9))
        for k, g in groups.items():
            make_obj(n + "_" + k, g, k, P, C, bevel=px * 0.045, segs=2, angle=40)
        # blade tip (centre of the tip pixel) - used for framing, not a muzzle
        return ((14.5 - cx) * px, 0.0, (14.5 - cz) * px)

    BUILDERS = {"pistol": build_pistol, "rifle": build_rifle, "smg": build_smg,
                "sniper": build_sniper, "shotgun": build_shotgun, "sword": build_sword}

    # Placement in camera space: camera at origin looking +X, Z up, right = -Y.
    # place = (forward, left(+)/right(-), up), rot = (roll, pitch, yaw) degrees.
    # recoil = (kick back m, rise up m, pitch deg, roll deg, yaw deg)
    PLACE = {
        "pistol":  dict(place=(0.215, -0.10, -0.12), rot=(-2, -2.0, 24.0),
                        recoil=(0.030, 0.010, 11.0, 3.0, -1.0)),
        "rifle":   dict(place=(0.36, -0.125, -0.165), rot=(-3, -2.5, 21.0),
                        recoil=(0.040, 0.006, 4.5, 2.0, -0.8)),
        "smg":     dict(place=(0.32, -0.120, -0.160), rot=(-3, -2.5, 20.0),
                        recoil=(0.026, 0.004, 3.5, 1.5, -0.6)),
        "sniper":  dict(place=(0.38, -0.130, -0.190), rot=(-3, -2.0, 18.0),
                        recoil=(0.065, 0.010, 9.0, 3.0, -1.2)),
        "shotgun": dict(place=(0.36, -0.125, -0.170), rot=(-3, -2.5, 20.0),
                        recoil=(0.075, 0.012, 12.0, 4.0, -1.5)),
        "sword":   dict(place=(0.46, -0.215, -0.265), rot=(0, 0, 0),
                        basis=((0.40, 0.55, 0.75), (-1.0, 0.25, 0.15)), recoil=None),
    }

    # The 512 frame is the bottom-right corner of the screen. A shifted lens gives
    # the off-centre perspective of a corner view while keeping the owner's framing
    # (muzzle in the upper-left third, grip bottom-right).
    CAM = dict(lens=36.0, shift=(0.45, -0.25))
    # where the muzzle (sword: tip) sits in the 512 frame at idle
    TARGET = {"_gun": (166.0, 166.0), "pistol": (196.0, 200.0), "smg": (172.0, 176.0),
              "sword": (150.0, 118.0)}
    # where the grip (recoil pivot) sits: keeps the gun diagonal, grip bottom-right
    GRIP_TARGET = {"pistol": (335.0, 368.0), "rifle": (405.0, 425.0), "smg": (368.0, 385.0),
                   "sniper": (410.0, 430.0), "shotgun": (405.0, 425.0),
                   "sword": (390.0, 440.0)}

    def setup_scene(res):
        sc = bpy.context.scene
        for ob in list(bpy.data.objects):
            bpy.data.objects.remove(ob, do_unlink=True)
        try:
            sc.render.engine = "BLENDER_EEVEE"
        except TypeError as e:
            print("engine:", e)
        try:
            sc.view_settings.view_transform = "Standard"
        except TypeError as e:
            print("view_transform:", e)
        sc.view_settings.look = "None"
        sc.view_settings.exposure = 0.0
        sc.view_settings.gamma = 1.0
        print("VIEW_TRANSFORM", sc.view_settings.view_transform)
        sc.render.resolution_x = res
        sc.render.resolution_y = res
        sc.render.resolution_percentage = 100
        sc.render.film_transparent = True
        sc.render.image_settings.file_format = "PNG"
        sc.render.image_settings.color_mode = "RGBA"
        sc.render.image_settings.color_depth = "8"
        ee = sc.eevee
        ee.taa_render_samples = 64
        try:
            ee.use_raytracing = True
        except Exception:
            pass
        ee.shadow_resolution_scale = 1.0
        # world: dark studio gradient, brighter overhead, for metal reflections
        w = bpy.data.worlds.new("Studio")
        sc.world = w
        w.use_nodes = True
        nt = w.node_tree
        bg = next(nd for nd in nt.nodes if nd.type == "BACKGROUND")
        tc = nt.nodes.new("ShaderNodeTexCoord")
        sep = nt.nodes.new("ShaderNodeSeparateXYZ")
        mr = nt.nodes.new("ShaderNodeMapRange")
        mr.inputs["From Min"].default_value = -0.2
        mr.inputs["From Max"].default_value = 1.0
        mix = nt.nodes.new("ShaderNodeMix")
        mix.data_type = "RGBA"
        mix.inputs["A"].default_value = hexcol("#060708")
        mix.inputs["B"].default_value = hexcol("#4A525E")
        nt.links.new(tc.outputs["Generated"], sep.inputs["Vector"])
        nt.links.new(sep.outputs["Z"], mr.inputs["Value"])
        nt.links.new(mr.outputs["Result"], mix.inputs["Factor"])
        # two soft "softbox" panels in the environment: they give the metal real
        # reflections (side faces pick up A, top faces pick up B)
        acc = mix.outputs["Result"]
        for dvec, gain, lo, hi in (((0.55, 0.80, 0.30), 14.0, 0.90, 0.97),
                                   ((0.80, -0.15, 0.60), 16.0, 0.92, 0.98)):
            dv = Vector(dvec).normalized()
            nrm = nt.nodes.new("ShaderNodeVectorMath")
            nrm.operation = "NORMALIZE"
            nt.links.new(tc.outputs["Generated"], nrm.inputs[0])
            dot = nt.nodes.new("ShaderNodeVectorMath")
            dot.operation = "DOT_PRODUCT"
            dot.inputs[1].default_value = dv
            nt.links.new(nrm.outputs["Vector"], dot.inputs[0])
            box = nt.nodes.new("ShaderNodeMapRange")
            box.inputs["From Min"].default_value = lo
            box.inputs["From Max"].default_value = hi
            box.inputs["To Max"].default_value = gain
            nt.links.new(dot.outputs["Value"], box.inputs["Value"])
            add = nt.nodes.new("ShaderNodeMix")
            add.data_type = "RGBA"
            add.blend_type = "ADD"
            add.inputs["Factor"].default_value = 1.0
            comb = nt.nodes.new("ShaderNodeCombineColor")
            nt.links.new(box.outputs["Result"], comb.inputs[0])
            nt.links.new(box.outputs["Result"], comb.inputs[1])
            nt.links.new(box.outputs["Result"], comb.inputs[2])
            nt.links.new(acc, add.inputs["A"])
            nt.links.new(comb.outputs[0], add.inputs["B"])
            acc = add.outputs["Result"]
        nt.links.new(acc, bg.inputs["Color"])
        bg.inputs["Strength"].default_value = 0.13
        try:
            ee.use_fast_gi = True
        except Exception:
            pass
        # camera
        cd = bpy.data.cameras.new("ViewCam")
        cd.lens = CAM["lens"]
        cd.sensor_width = 36.0
        cd.sensor_fit = "HORIZONTAL"
        cd.shift_x, cd.shift_y = CAM["shift"]
        cd.clip_start = 0.01
        cam = bpy.data.objects.new("ViewCam", cd)
        sc.collection.objects.link(cam)
        cam.rotation_euler = Euler((R(90), 0, R(-90)), "XYZ")
        sc.camera = cam

        def area(name, loc, target, energy, size, color):
            ld = bpy.data.lights.new(name, "AREA")
            ld.energy = energy
            ld.size = size
            ld.color = color
            lo = bpy.data.objects.new(name, ld)
            sc.collection.objects.link(lo)
            lo.location = loc
            d = Vector(target) - Vector(loc)
            lo.rotation_euler = d.to_track_quat("-Z", "Y").to_euler()
            return lo

        tgt = (0.55, -0.11, -0.06)
        area("Key", (0.20, -0.75, 0.55), tgt, 14.0, 1.4, (1.0, 0.97, 0.93))
        area("Rim", (1.60, 0.30, 0.45), tgt, 420.0, 0.9, (0.86, 0.92, 1.0))
        area("Fill", (0.05, 0.45, -0.25), tgt, 6.0, 1.8, (0.92, 0.95, 1.0))
        area("Top", (0.55, -0.10, 0.80), tgt, 7.0, 1.6, (1.0, 1.0, 1.0))
        return sc, cam

    def project(sc, cam, co):
        v = world_to_camera_view(sc, cam, co)
        return (v.x * OUT_SIZE, (1.0 - v.y) * OUT_SIZE)

    def build_flash_scene(raw, res_flash):
        """Separate scene: emissive star burst seen down the barrel."""
        fs = bpy.data.scenes.new("Flash")
        fs.render.engine = bpy.context.scene.render.engine
        try:
            fs.view_settings.view_transform = "Standard"
            fs.view_settings.look = "None"
        except TypeError as e:
            print("flash view_transform:", e)
        print("FLASH_VIEW", fs.view_settings.view_transform)
        fs.render.resolution_x = fs.render.resolution_y = res_flash
        fs.render.film_transparent = True
        fs.render.image_settings.file_format = "PNG"
        fs.render.image_settings.color_mode = "RGBA"
        fs.eevee.taa_render_samples = 32
        fw = bpy.data.worlds.new("FlashWorld")
        fw.use_nodes = True
        next(nd for nd in fw.node_tree.nodes if nd.type == "BACKGROUND").inputs["Strength"].default_value = 0.0
        fs.world = fw
        cd = bpy.data.cameras.new("FlashCam")
        cd.type = "ORTHO"
        cd.ortho_scale = 2.2
        cam = bpy.data.objects.new("FlashCam", cd)
        fs.collection.objects.link(cam)
        cam.location = (0, 0, 5)
        fs.camera = cam

        mat = bpy.data.materials.new("FlashMat")
        mat.use_nodes = True
        try:
            mat.surface_render_method = "BLENDED"
        except Exception:
            pass
        nt = mat.node_tree
        for nd in list(nt.nodes):
            nt.nodes.remove(nd)
        out = nt.nodes.new("ShaderNodeOutputMaterial")
        attr = nt.nodes.new("ShaderNodeAttribute")
        attr.attribute_name = "Col"
        em = nt.nodes.new("ShaderNodeEmission")
        tr = nt.nodes.new("ShaderNodeBsdfTransparent")
        mx = nt.nodes.new("ShaderNodeMixShader")
        pw = nt.nodes.new("ShaderNodeMath")
        pw.operation = "POWER"
        pw.inputs[1].default_value = 2.0
        ma = nt.nodes.new("ShaderNodeMath")
        ma.operation = "MULTIPLY_ADD"
        ma.inputs[1].default_value = 2.6
        ma.inputs[2].default_value = 0.9
        nt.links.new(attr.outputs["Color"], em.inputs["Color"])
        nt.links.new(attr.outputs["Alpha"], pw.inputs[0])
        nt.links.new(pw.outputs[0], ma.inputs[0])
        nt.links.new(ma.outputs[0], em.inputs["Strength"])
        ap = nt.nodes.new("ShaderNodeMath")
        ap.operation = "POWER"
        ap.inputs[1].default_value = 0.65
        nt.links.new(attr.outputs["Alpha"], ap.inputs[0])
        nt.links.new(ap.outputs[0], mx.inputs["Fac"])
        nt.links.new(tr.outputs[0], mx.inputs[1])
        nt.links.new(em.outputs[0], mx.inputs[2])
        nt.links.new(mx.outputs[0], out.inputs["Surface"])

        core_c = (1.0, 0.97, 0.86)
        mid_c = (1.0, 0.82, 0.45)
        edge_c = (1.0, 0.62, 0.20)

        def fan(name, ring, center_col, ring_col, z):
            me = bpy.data.meshes.new(name)
            verts = [(0, 0, z)] + [(x, y, z) for x, y, _a in ring]
            faces = [(0, i + 1, (i + 1) % len(ring) + 1) for i in range(len(ring))]
            me.from_pydata(verts, [], faces)
            ca = me.color_attributes.new("Col", "FLOAT_COLOR", "POINT")
            ca.data[0].color = (*center_col, 1.0)
            for i, (_x, _y, a) in enumerate(ring):
                ca.data[i + 1].color = (*ring_col, a)
            ob = bpy.data.objects.new(name, me)
            fs.collection.objects.link(ob)
            me.materials.append(mat)
            return ob

        import random
        specs = [(1.0, 0.0, 7, 11), (0.85, 0.42, 6, 23), (0.55, 0.9, 5, 37)]
        files = []
        for fi, (scale, rot, petals, seed) in enumerate(specs):
            for ob in list(fs.collection.objects):
                if ob.type == "MESH":
                    bpy.data.objects.remove(ob, do_unlink=True)
            rnd = random.Random(seed)
            # soft core glow
            ring = []
            for i in range(48):
                a = 2 * math.pi * i / 48
                rr = 0.30 * scale * (1.0 + 0.12 * rnd.random())
                ring.append((rr * math.cos(a), rr * math.sin(a), 0.0))
            fan("core", ring, core_c, mid_c, 0.02)
            ring = []
            for i in range(48):
                a = 2 * math.pi * i / 48
                rr = 0.55 * scale * (1.0 + 0.2 * rnd.random())
                ring.append((rr * math.cos(a), rr * math.sin(a), 0.0))
            fan("halo", ring, (1.0, 0.9, 0.6), edge_c, 0.0)
            # petals: diamond shards radiating out
            for p in range(petals):
                a = rot + 2 * math.pi * p / petals + rnd.uniform(-0.18, 0.18)
                L = scale * rnd.uniform(0.62, 1.0)
                wd = scale * rnd.uniform(0.07, 0.12)
                ca, sa = math.cos(a), math.sin(a)
                px_, py_ = -sa, ca
                b = 0.16 * scale
                pts = [(b * ca + px_ * wd, b * sa + py_ * wd, 0.0),
                       (L * ca, L * sa, 0.0),
                       (b * ca - px_ * wd, b * sa - py_ * wd, 0.0),
                       (-0.02 * ca, -0.02 * sa, 0.0)]
                me = bpy.data.meshes.new("petal")
                me.from_pydata([(0, 0, 0.01)] + pts, [], [(0, 1, 2), (0, 2, 3), (0, 3, 4), (0, 4, 1)])
                cattr = me.color_attributes.new("Col", "FLOAT_COLOR", "POINT")
                cattr.data[0].color = (*core_c, 0.95)
                cattr.data[1].color = (*mid_c, 0.55)
                cattr.data[2].color = (*edge_c, 0.0)
                cattr.data[3].color = (*mid_c, 0.55)
                cattr.data[4].color = (*mid_c, 0.6)
                ob = bpy.data.objects.new("petal", me)
                fs.collection.objects.link(ob)
                me.materials.append(mat)
            fp = os.path.join(raw, "flash%d.png" % fi)
            fs.render.filepath = fp
            bpy.ops.render.render(write_still=True, scene=fs.name)
            files.append(fp)
        return files

    def blender_main():
        argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
        args = parse_args(argv)
        raw = args["raw"]
        os.makedirs(raw, exist_ok=True)
        only = args["only"] or GUNS
        sc, cam = setup_scene(args["res"])
        build_materials()
        info = {}
        colls = {}
        for name in GUNS:
            if name not in only:
                continue
            coll = bpy.data.collections.new("gun_" + name)
            sc.collection.children.link(coll)
            colls[name] = coll
            spec = PLACE[name]
            root = empty(name + "_root", None, coll, spec["place"])
            rr = spec["rot"]
            root.rotation_euler = Euler((R(rr[0]), R(rr[1]), R(rr[2])), "XYZ")
            if "basis" in spec:
                b = Vector(spec["basis"][0]).normalized()
                nv = Vector(spec["basis"][1])
                nv = (nv - b * nv.dot(b)).normalized()
                u = Vector((1, 0, 1)).normalized()
                yv = Vector((0, 1, 0))
                Lm = Matrix((u, yv, u.cross(yv))).transposed()
                Wm = Matrix((b, nv, b.cross(nv))).transposed()
                root.rotation_euler = (Wm @ Lm.transposed()).to_euler("XYZ")
            rec = empty(name + "_recoil", root, coll)
            SEAMS.append(G())
            muzzle_local = BUILDERS[name](rec, coll)
            if SEAMS[-1].bm.verts:
                make_obj(name + "_seams", SEAMS[-1], "seam", rec, coll, bevel=0.0)
            mz = empty(name + "_muzzle" if name != "sword" else name + "_tip", rec, coll,
                       muzzle_local)
            if mz is not None:
                aim = empty(name + "_aim", rec, coll,
                            (muzzle_local[0] + 0.15, muzzle_local[1], muzzle_local[2]))
            info[name] = dict(root=root, rec=rec, mz=mz, aim=aim if mz else None)
            # Framing: slide the gun across the view plane until its muzzle (sword:
            # blade tip) lands on the target pixel - upper-left third of the frame.
            tgt = TARGET.get(name, TARGET["_gun"])
            gtgt = GRIP_TARGET.get(name)
            import numpy as np

            def measure():
                bpy.context.view_layer.update()
                out = list(project(sc, cam, mz.matrix_world.translation))
                if gtgt:
                    out += list(project(sc, cam, rec.matrix_world.translation))
                return np.array(out)

            want = np.array(list(tgt) + (list(gtgt) if gtgt else []))
            # unknowns: lateral, vertical, forward, yaw, pitch of the root. The
            # angles and distance are pulled softly toward the hand-set pose, so the
            # solve only bends it as far as the framing targets need.
            is_sword = name == "sword"
            pref = np.array([root.location[1], root.location[2], root.location[0],
                             root.rotation_euler[2], root.rotation_euler[1]])
            soft = np.array([0.0, 0.0, 120.0, 260.0, 260.0])
            if is_sword:
                soft[3] = soft[4] = 1e5

            def getv():
                return np.array([root.location[1], root.location[2], root.location[0],
                                 root.rotation_euler[2], root.rotation_euler[1]])

            def setv(v):
                root.location[1], root.location[2] = v[0], v[1]
                root.location[0] = min(2.0, max(0.15, v[2]))
                if not is_sword:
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
            print("PLACED", name, tuple(round(v, 4) for v in root.location), "yaw", round(math.degrees(root.rotation_euler[2]), 1), "pitch", round(math.degrees(root.rotation_euler[1]), 1),
                  project(sc, cam, mz.matrix_world.translation),
                  "grip", project(sc, cam, rec.matrix_world.translation))

        raw_meta = {}
        for name, d in info.items():
            for other, c in colls.items():
                c.hide_render = (other != name)
            spec = PLACE[name]
            rec = d["rec"]
            frames, angles = [], []
            gdir = os.path.join(raw, name)
            os.makedirs(gdir, exist_ok=True)
            for f in range(FRAMES):
                rec.location = (0, 0, 0)
                rec.rotation_euler = (0, 0, 0)
                slide = bpy.data.objects.get(name + "_slide")
                pump = bpy.data.objects.get(name + "_pump")
                if spec["recoil"]:
                    kick, rise, pitch, roll, yaw = spec["recoil"]
                    k = recoil_k(f)
                    rec.location = (-kick * k, 0.0, rise * k)
                    rec.rotation_euler = (R(roll * k), R(-pitch * k), R(yaw * k))
                    if slide is not None:
                        sk = [0, 1.0, 0.85, 0.35, 0.08, 0, 0, 0, 0][f]
                        slide.location = (-0.026 * sk, 0, 0)
                    if pump is not None:
                        pk = [0, 0, 0.15, 0.7, 1.0, 0.75, 0.35, 0.1, 0][f]
                        pump.location = (-0.065 * pk, 0, 0)
                else:
                    k = SWING_K[f]
                    rec.location = (0.02 * k, 0.0, -0.05 * k)
                    rec.rotation_euler = (0.0, R(SWING_DEG * k), 0.0)
                bpy.context.view_layer.update()
                if d["mz"] is not None:
                    m = d["mz"].matrix_world.translation
                    a = d["aim"].matrix_world.translation
                    pm = project(sc, cam, m)
                    pa = project(sc, cam, a)
                    frames.append([round(pm[0], 1), round(pm[1], 1)])
                    angles.append(round(math.degrees(math.atan2(pa[1] - pm[1], pa[0] - pm[0])), 1))
                sc.render.filepath = os.path.join(gdir, "f%02d.png" % f)
                bpy.ops.render.render(write_still=True)
            if name == "sword":
                raw_meta[name] = dict(muzzle=None, muzzle_angle=None, tip=frames)
            else:
                raw_meta[name] = dict(muzzle=frames, muzzle_angle=angles)
            # leave the model at rest in the saved file
            rec.location = (0, 0, 0)
            rec.rotation_euler = (0, 0, 0)
            for nm in (name + "_slide", name + "_pump"):
                if nm in bpy.data.objects:
                    bpy.data.objects[nm].location = (0, 0, 0)
        for c in colls.values():
            c.hide_render = False
        first = True
        for name, c in colls.items():
            c.hide_viewport = not first
            first = False

        flashes = build_flash_scene(raw, 2 * FLASH_SIZE)
        raw_meta["_flash"] = [os.path.basename(p) for p in flashes]
        with open(os.path.join(raw, "raw_meta.json"), "w") as fh:
            json.dump(raw_meta, fh, indent=1)
        if args["only"] is None:
            os.makedirs(os.path.dirname(BLEND_OUT), exist_ok=True)
            bpy.ops.wm.save_as_mainfile(filepath=BLEND_OUT, compress=True)
            print("SAVED", BLEND_OUT)
        print("RAW_DONE", raw)


# =============================================================================
# Stage 2: post (normal Python + Pillow)
# =============================================================================
def post(raw, only=None):
    from PIL import Image, ImageDraw, ImageFont

    with open(os.path.join(raw, "raw_meta.json")) as fh:
        meta = json.load(fh)
    man_path = os.path.join(HERE, "manifest.json")
    manifest = {}
    if os.path.exists(man_path):
        with open(man_path) as fh:
            old = json.load(fh)
        manifest = dict(old.get("guns", {}))
    manifest["_format"] = {
        "frame_size": [OUT_SIZE, OUT_SIZE],
        "flash_size": [FLASH_SIZE, FLASH_SIZE],
        "coords": "pixels in the 512x512 frame, origin top-left, x right, y down",
        "anchor": "image bottom-right corner = screen bottom-right corner (right-hand view; mirror x for left hand)",
        "frames": FRAMES_TEXT,
        "muzzle_angle_deg": "screen direction the barrel points at that frame, atan2(dy, dx) in image coords",
        "flash": "draw flash0..2 centred on the muzzle point, one per frame for the first frames",
    }

    def save_small(img, path, max_colors=None):
        if max_colors:
            q = img.quantize(colors=max_colors, method=Image.Quantize.FASTOCTREE,
                             dither=Image.Dither.FLOYDSTEINBERG)
            q.save(path, optimize=True)
        else:
            img.save(path, optimize=True)

    def downsample(src, size):
        im = Image.open(src).convert("RGBA")
        if im.size != (size, size):
            im = im.convert("RGBa").resize((size, size), Image.Resampling.LANCZOS).convert("RGBA")
        return im

    # Gun frames: 256-colour palette PNG with alpha (~25 KB each instead of ~150 KB
    # lossless); set AJ_QUANT=0 for lossless. Flashes stay lossless (soft alpha).
    quant = int(os.environ.get("AJ_QUANT", "256")) or None
    for name in GUNS:
        if only and name not in only:
            continue
        if name not in meta:
            continue
        gdir = os.path.join(HERE, name)
        os.makedirs(gdir, exist_ok=True)
        for f in range(FRAMES):
            im = downsample(os.path.join(raw, name, "f%02d.png" % f), OUT_SIZE)
            save_small(im, os.path.join(gdir, "f%02d.png" % f), quant)
        entry = {"frames": FRAMES, "fps": FPS, "files": ["f%02d.png" % f for f in range(FRAMES)],
                 "muzzle": meta[name]["muzzle"], "muzzle_angle_deg": meta[name]["muzzle_angle"]}
        if meta[name].get("tip"):
            entry["tip"] = meta[name]["tip"]
        if meta[name]["muzzle"]:
            for i, fl in enumerate(meta.get("_flash", [])):
                im = downsample(os.path.join(raw, fl), FLASH_SIZE)
                save_small(im, os.path.join(gdir, "flash%d.png" % i), None)
            entry["flash"] = ["flash%d.png" % i for i in range(len(meta.get("_flash", [])))]
        else:
            entry["flash"] = None
        manifest[name] = entry
    ordered = {"format": manifest.pop("_format"), "guns": {}}
    for name in GUNS:
        if name in manifest:
            ordered["guns"][name] = manifest[name]
    for name, entry in manifest.items():   # keep entries added by build_more.py
        if name not in ordered["guns"]:
            ordered["guns"][name] = entry
    with open(man_path, "w") as fh:
        json.dump(ordered, fh, indent=2)

    # contact sheet: one row per gun, frames f00 / f02 / f05, on a dark screen
    cell = 256
    names = [n for n in GUNS if os.path.exists(os.path.join(HERE, n, "f00.png"))]
    sheet = Image.new("RGB", (cell * 3 + 120, cell * len(names)), (16, 18, 22))
    dr = ImageDraw.Draw(sheet)
    try:
        font = ImageFont.truetype("arial.ttf", 18)
    except OSError:
        font = ImageFont.load_default()
    for row, name in enumerate(names):
        dr.text((10, row * cell + 10), name, fill=(232, 236, 242), font=font)
        for col, f in enumerate((0, 2, 5)):
            im = Image.open(os.path.join(HERE, name, "f%02d.png" % f)).convert("RGBA")
            im = im.resize((cell, cell), Image.Resampling.LANCZOS)
            sheet.paste(im, (120 + col * cell, row * cell), im)
            if row == 0:
                dr.text((120 + col * cell + 8, 6), "f%02d" % f, fill=(150, 156, 166), font=font)
        dr.line([(0, row * cell), (sheet.width, row * cell)], fill=(40, 44, 52))
    sheet.save(os.path.join(HERE, "contact_sheet.png"), optimize=True)

    total = 0
    for root, _d, files in os.walk(HERE):
        for fn in files:
            if fn.endswith(".png"):
                total += os.path.getsize(os.path.join(root, fn))
    print("TOTAL_PNG_BYTES", total)


def run_blender(raw, only, res):
    cmd = [BLENDER_EXE, "-b", "--factory-startup", "-P", os.path.abspath(__file__), "--",
           "--raw", raw, "--res", str(res)]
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
    if not a["post_only"]:
        run_blender(a["raw"], a["only"], a["res"])
    post(a["raw"], a["only"])
