/* SPDX-License-Identifier: MIT */
/*
 * AimJuster Driver - the directional transform, integer only.
 *
 * Same order as AimJuster's Profile::apply (and Raw Accel): rotate, then scale x / y, where the x
 * scale already includes the left multiplier when the rotated x is negative and the y scale the up
 * multiplier when the rotated y is negative (Windows: negative y = up).
 *
 * Fixed point, so it is safe at DISPATCH_LEVEL with no floating-point state to save:
 *   cos / sin  : Q32  (1.0 = 1 << 32)
 *   scales     : Q16  (1.0 = 1 << 16)
 *   remainders : Q32, carried per device so sub-count movement is never lost.
 * Output = round(exact + remainder); over any movement the total stays within one count of exact
 * (rounding to nearest keeps the error centred, so it doesn't drift one way over long movements).
 *
 * This file is plain C99 (plus __builtin_clzll) and is mirrored in src/core/ajdriver.rs, whose
 * unit tests check it against the floating-point profile; both print the same digests
 * (test/transform_test.c), so every output count is identical.
 *
 * Copyright (c) 2026 FrDevSpeefe. MIT License.
 */
#ifndef AJ_TRANSFORM_H
#define AJ_TRANSFORM_H

#define AJ_PROFILE_VERSION 2
#define AJ_INPUT_LIMIT (1 << 20)
#define AJ_CURVE_POINTS 32
/* Raw Accel's clamps on the time between reports, in milliseconds Q16 (0.0625 ms .. 100 ms). */
#define AJ_DT_MIN_Q16 4096LL
#define AJ_DT_MAX_Q16 6553600LL

typedef struct _AJ_PROFILE {
    long version;      /* AJ_PROFILE_VERSION */
    long enabled;      /* 0 = pass everything through untouched */
    long long cos_q32;
    long long sin_q32;
    long long x_pos_q16; /* overall                     */
    long long x_neg_q16; /* overall * left              */
    long long y_pos_q16; /* overall * vertical          */
    long long y_neg_q16; /* overall * vertical * up     */
    /* Distance correction (speed curve), version 2. curve_points = 0: off. Speeds are counts per
     * millisecond in Q16, ascending; gains are multipliers in Q16. Linear in between, flat outside. */
    long curve_points;
    /* Straight lines (angle snapping): tan(angle) in Q16, 0 = off, at most tan(30 deg). Reports within
     * that angle of an axis are turned onto it, keeping their length (Raw Accel's angle snapping). */
    long snap_tan_q16;
    long long curve_speed_q16[AJ_CURVE_POINTS];
    long long curve_gain_q16[AJ_CURVE_POINTS];
} AJ_PROFILE;

static __inline long aj_clamp_input(long v)
{
    if (v > AJ_INPUT_LIMIT) return AJ_INPUT_LIMIT;
    if (v < -AJ_INPUT_LIMIT) return -AJ_INPUT_LIMIT;
    return v;
}

/* Integer square root of a non-negative 64-bit value (floor). Starts at the highest even bit of v
 * (one instruction) instead of walking down from bit 62: same result, about half the loop. */
static __inline unsigned long long aj_isqrt(unsigned long long v)
{
    unsigned long long r = 0, bit;
    if (v == 0) return 0;
    bit = 1ULL << ((63 - __builtin_clzll(v)) & ~1);
    while (bit != 0) {
        if (v >= r + bit) {
            v -= r + bit;
            r = (r >> 1) + bit;
        } else {
            r >>= 1;
        }
        bit >>= 2;
    }
    return r;
}

/* Gain (Q16) for one report: speed = length / time since the previous report (Raw Accel's
 * definition), looked up in the profile's curve. Returns 65536 (1.0) when the curve is off. */
static __inline long long aj_curve_gain(const AJ_PROFILE *p, long x, long y, long long dt_q16)
{
    long long ix, iy, len_q8, speed_q16;
    int n = (int)p->curve_points, lo, hi;
    if (n < 2) return 65536;
    if (dt_q16 < AJ_DT_MIN_Q16) dt_q16 = AJ_DT_MIN_Q16;
    if (dt_q16 > AJ_DT_MAX_Q16) dt_q16 = AJ_DT_MAX_Q16;
    ix = aj_clamp_input(x);
    iy = aj_clamp_input(y);
    if ((ix | iy) == 0) return p->curve_gain_q16[0]; /* no movement: lowest speed */
    len_q8 = (long long)aj_isqrt((unsigned long long)(ix * ix + iy * iy) << 16); /* |v| in Q8 */
    speed_q16 = (len_q8 << 24) / dt_q16;                                          /* Q8 * 2^24 / Q16 = Q16 */
    if (speed_q16 <= p->curve_speed_q16[0]) return p->curve_gain_q16[0];
    if (speed_q16 > p->curve_speed_q16[n - 1]) return p->curve_gain_q16[n - 1];
    /* Binary search for the first point at or above the speed (5 steps for 32 points instead of a
     * scan of up to 31): the same segment the linear scan finds, so the same result. */
    lo = 1;
    hi = n - 1;
    while (lo < hi) {
        int mid = (lo + hi) >> 1;
        if (speed_q16 <= p->curve_speed_q16[mid]) hi = mid; else lo = mid + 1;
    }
    {
        long long s0 = p->curve_speed_q16[lo - 1], s1 = p->curve_speed_q16[lo];
        long long g0 = p->curve_gain_q16[lo - 1], g1 = p->curve_gain_q16[lo];
        return g0 + (g1 - g0) * (speed_q16 - s0) / (s1 - s0);
    }
}

/* Floor division by 2^32 of a signed 64-bit value, without relying on signed shifts. */
static __inline long long aj_floor_q32(long long v)
{
    long long q = v / 4294967296LL;
    if (v < 0 && q * 4294967296LL != v) q -= 1;
    return q;
}

/* Round a Q32 value to whole counts (nearest, ties up). */
static __inline long long aj_round_q32(long long v)
{
    return aj_floor_q32(v + 2147483648LL);
}

/* Q32 -> Q16, rounded to nearest, symmetric for both signs. */
static __inline long long aj_round_q16(long long v)
{
    return v >= 0 ? (v + 32768LL) / 65536LL : -((-v + 32768LL) / 65536LL);
}

/* Transform one relative movement in place. `gain_q16` comes from aj_curve_gain (65536 = none). */
static __inline void aj_transform(const AJ_PROFILE *p, long long *rem_x, long long *rem_y, long *x, long *y, long long gain_q16)
{
    long long ix = aj_clamp_input(*x);
    long long iy = aj_clamp_input(*y);
    long long rx = p->cos_q32 * ix - p->sin_q32 * iy; /* Q32, |value| < 2^53 */
    long long ry = p->sin_q32 * ix + p->cos_q32 * iy;
    long long sx = rx < 0 ? p->x_neg_q16 : p->x_pos_q16;
    long long sy = ry < 0 ? p->y_neg_q16 : p->y_pos_q16;
    long long qx = aj_round_q16(rx), qy = aj_round_q16(ry); /* Q16 */
    if (p->snap_tan_q16 > 0) { /* straight lines: snap near-axis reports onto the axis, same length */
        long long ax = qx < 0 ? -qx : qx, ay = qy < 0 ? -qy : qy;
        int horiz = ay * 65536 <= ax * p->snap_tan_q16;
        int vert = !horiz && ax * 65536 <= ay * p->snap_tan_q16;
        if (horiz || vert) {
            long long m = ax > ay ? ax : ay, len;
            int s = 0;
            while ((m >> s) >= (1LL << 31)) s++;
            len = (long long)aj_isqrt((unsigned long long)((ax >> s) * (ax >> s)) + (unsigned long long)((ay >> s) * (ay >> s))) << s;
            if (horiz) { qx = qx < 0 ? -len : len; qy = 0; }
            else { qy = qy < 0 ? -len : len; qx = 0; }
        }
    }
    long long ox, oy;
    if (gain_q16 != 65536) { /* the speed curve is a scalar: apply it to the rotated vector */
        qx = aj_round_q16(qx * gain_q16);
        qy = aj_round_q16(qy * gain_q16);
    }
    ox = qx * sx + *rem_x; /* Q16 * Q16 = Q32 */
    oy = qy * sy + *rem_y;
    long long fx = aj_round_q32(ox);
    long long fy = aj_round_q32(oy);
    *rem_x = ox - fx * 4294967296LL;
    *rem_y = oy - fy * 4294967296LL;
    *x = (long)fx;
    *y = (long)fy;
}

/* A profile is accepted only inside AimJuster's safety limits (scales 0.25x .. 4x). */
static __inline int aj_profile_valid(const AJ_PROFILE *p)
{
    const long long lo = 16384, hi = 262144; /* 0.25 and 4.0 in Q16 */
    const long long one = 4294967296LL;
    if (p->version != AJ_PROFILE_VERSION) return 0;
    if (p->cos_q32 < -one || p->cos_q32 > one || p->sin_q32 < -one || p->sin_q32 > one) return 0;
    if (p->x_pos_q16 < lo || p->x_pos_q16 > hi || p->x_neg_q16 < lo || p->x_neg_q16 > hi) return 0;
    if (p->y_pos_q16 < lo || p->y_pos_q16 > hi || p->y_neg_q16 < lo || p->y_neg_q16 > hi) return 0;
    if (p->snap_tan_q16 < 0 || p->snap_tan_q16 > 37838) return 0; /* tan(30 deg) */
    if (p->curve_points != 0) {
        int i;
        if (p->curve_points < 2 || p->curve_points > AJ_CURVE_POINTS) return 0;
        for (i = 0; i < p->curve_points; i++) {
            if (p->curve_gain_q16[i] < lo || p->curve_gain_q16[i] > hi) return 0;
            if (p->curve_speed_q16[i] <= 0 || p->curve_speed_q16[i] > (1LL << 40)) return 0;
            if (i > 0 && p->curve_speed_q16[i] <= p->curve_speed_q16[i - 1]) return 0;
        }
    }
    return 1;
}

#endif
