/* SPDX-License-Identifier: MIT */
/*
 * Speed of the driver's per-packet work (aj_curve_gain + aj_transform), user mode, one core.
 * Usage: build\bench.exe   (driver\build.ps1 builds and runs it)
 *
 * Copyright (c) 2026 FrDevSpeefe. MIT License.
 */
#include <stdio.h>
#include <windows.h>
#include "../src/aj_transform.h"

static AJ_PROFILE make(int curve)
{
    AJ_PROFILE p;
    int i;
    memset(&p, 0, sizeof p);
    p.version = AJ_PROFILE_VERSION;
    p.enabled = 1;
    p.cos_q32 = 4294311370LL; /* rotation ~1 degree */
    p.sin_q32 = 74957515LL;
    p.x_pos_q16 = 65536;
    p.x_neg_q16 = 68157;
    p.y_pos_q16 = 58982;
    p.y_neg_q16 = 61604;
    if (curve) {
        p.curve_points = AJ_CURVE_POINTS;
        for (i = 0; i < AJ_CURVE_POINTS; i++) {
            p.curve_speed_q16[i] = 1311LL << (i / 2) | (long long)i; /* ascending, log-ish */
            p.curve_gain_q16[i] = 49152 + i * 1536;
        }
    }
    return p;
}

static double run(const AJ_PROFILE *p, long n)
{
    LARGE_INTEGER f, a, b;
    long long rx = 0, ry = 0, sink = 0;
    unsigned int s = 12345;
    long i;
    QueryPerformanceFrequency(&f);
    QueryPerformanceCounter(&a);
    for (i = 0; i < n; i++) {
        long x, y;
        long long dt;
        s = s * 1103515245u + 12345u;
        x = (long)((s >> 8) % 81) - 40;
        y = (long)((s >> 16) % 61) - 30;
        dt = 8192 + (long long)(s % 64) * 1024; /* 0.125 .. 1.1 ms, 1-8 kHz polling */
        aj_transform(p, &rx, &ry, &x, &y, aj_curve_gain(p, x, y, dt));
        sink += x + y;
    }
    QueryPerformanceCounter(&b);
    if (sink == 42) printf(" ");
    return (double)(b.QuadPart - a.QuadPart) * 1e9 / (double)f.QuadPart / (double)n;
}

int main(void)
{
    AJ_PROFILE plain = make(0), curved = make(1);
    long n = 20000000;
    double t0, t1;
    run(&curved, 1000000); /* warm up */
    t0 = run(&plain, n);
    t1 = run(&curved, n);
    printf("per packet: %.1f ns directional, %.1f ns with the 32-point distance curve\n", t0, t1);
    printf("at 8000 Hz that is %.3f%% of one core\n", t1 * 8000.0 / 1e9 * 100.0);
    return 0;
}
