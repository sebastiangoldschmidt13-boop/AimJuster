/* SPDX-License-Identifier: MIT */
/* Runs the driver's real aj_transform on a fixed pseudo-random stream and prints a digest.
 * src/core/ajdriver.rs has a test that must print the same digest (bit-identical maths). */
#include <stdio.h>
#include "../src/aj_transform.h"

static unsigned long long state = 0x9E3779B97F4A7C15ULL;
static long next_count(void) {
    state = state * 6364136223846793005ULL + 1442695040888963407ULL;
    return (long)((state >> 33) % 801) - 400; /* -400..400 */
}

int main(void) {
    AJ_PROFILE p;
    int k;
    for (k = 0; k < (int)sizeof(p); k++) ((unsigned char *)&p)[k] = 0;
    p.version = AJ_PROFILE_VERSION; p.enabled = 1; p.cos_q32 = 4285193460LL; p.sin_q32 = -149876941LL;
    p.x_pos_q16 = 60949; p.x_neg_q16 = 63387; p.y_pos_q16 = 57901; p.y_neg_q16 = 56164;
    long long rx = 0, ry = 0, sx = 0, sy = 0;
    unsigned long long digest = 1469598103934665603ULL;
    int i;
    for (i = 0; i < 100000; i++) {
        long x = next_count(), y = next_count();
        aj_transform(&p, &rx, &ry, &x, &y, aj_curve_gain(&p, x, y, 65536));
        sx += x; sy += y;
        digest = (digest ^ (unsigned long long)(long long)x) * 1099511628211ULL;
        digest = (digest ^ (unsigned long long)(long long)y) * 1099511628211ULL;
    }
    printf("%lld %lld %llu\n", sx, sy, digest);

    /* Same stream with a speed curve and varying report intervals. */
    p.curve_points = 4;
    p.curve_speed_q16[0] = 6554; p.curve_speed_q16[1] = 65536; p.curve_speed_q16[2] = 655360; p.curve_speed_q16[3] = 6553600;
    p.curve_gain_q16[0] = 52429; p.curve_gain_q16[1] = 62259; p.curve_gain_q16[2] = 75366; p.curve_gain_q16[3] = 91750;
    state = 0x9E3779B97F4A7C15ULL;
    rx = ry = sx = sy = 0;
    digest = 1469598103934665603ULL;
    for (i = 0; i < 100000; i++) {
        long x = next_count(), y = next_count();
        long long dt = 4096 + (long long)((state >> 40) % 200000);
        aj_transform(&p, &rx, &ry, &x, &y, aj_curve_gain(&p, x, y, dt));
        sx += x; sy += y;
        digest = (digest ^ (unsigned long long)(long long)x) * 1099511628211ULL;
        digest = (digest ^ (unsigned long long)(long long)y) * 1099511628211ULL;
    }
    printf("%lld %lld %llu\n", sx, sy, digest);

    /* Same again with straight lines (angle snapping, tan(15 deg) = 17560 in Q16). */
    p.snap_tan_q16 = 17560;
    state = 0x9E3779B97F4A7C15ULL;
    rx = ry = sx = sy = 0;
    digest = 1469598103934665603ULL;
    for (i = 0; i < 100000; i++) {
        long x = next_count(), y = next_count();
        long long dt = 4096 + (long long)((state >> 40) % 200000);
        aj_transform(&p, &rx, &ry, &x, &y, aj_curve_gain(&p, x, y, dt));
        sx += x; sy += y;
        digest = (digest ^ (unsigned long long)(long long)x) * 1099511628211ULL;
        digest = (digest ^ (unsigned long long)(long long)y) * 1099511628211ULL;
    }
    printf("%lld %lld %llu\n", sx, sy, digest);
    return 0;
}
