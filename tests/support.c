
#include <stdint.h>
#include <stdio.h>
#include <stddef.h>
#include <stdlib.h>
#include <stdbool.h>
#include <time.h>
#include <stdint.h>

int isnan(double x) {
    union { double f; uint64_t i; } u = {x};
    return (u.i & 0x7fffffffffffffffULL) > 0x7ff0000000000000ULL;
}

int isnanf(float x) {
    union { float f; uint32_t i; } u = {x};
    return (u.i & 0x7fffffffU) > 0x7f800000U;
}

double fmod(double x, double y) {
    union { double f; uint64_t i; } ux = {x}, uy = {y};
    int ex = (ux.i >> 52) & 0x7ff;
    int ey = (uy.i >> 52) & 0x7ff;
    uint64_t sx = ux.i & (1ULL << 63);
    uint64_t i;
    uint64_t uxi = ux.i;

    if (uy.i << 1 == 0 || isnan(y) || ex == 0x7ff)
        return (x * y) / (x * y);

    if (uxi << 1 <= uy.i << 1) {
        if (uxi << 1 == uy.i << 1)
            return 0.0 * x;
        return x;
    }

    if (!ex) {
        for (i = uxi << 12; (i >> 63) == 0; ex--, i <<= 1);
        uxi <<= -ex + 1;
    } else {
        uxi &= -1ULL >> 12;
        uxi |= 1ULL << 52;
    }

    if (!ey) {
        for (i = uy.i << 12; (i >> 63) == 0; ey--, i <<= 1);
        uy.i <<= -ey + 1;
    } else {
        uy.i &= -1ULL >> 12;
        uy.i |= 1ULL << 52;
    }

    for (; ex > ey; ex--) {
        i = uxi - uy.i;
        if ((i >> 63) == 0) {
            if (i == 0)
                return 0.0 * x;
            uxi = i;
        }
        uxi <<= 1;
    }
    i = uxi - uy.i;
    if ((i >> 63) == 0) {
        if (i == 0)
            return 0.0 * x;
        uxi = i;
    }

    for (; (uxi >> 52) == 0; uxi <<= 1, ex--);

    if (ex > 0) {
        uxi -= 1ULL << 52;
        uxi |= (uint64_t)ex << 52;
    } else {
        uxi >>= -ex + 1;
    }
    uxi |= sx;
    ux.i = uxi;
    return ux.f;
}

float fmodf(float x, float y) {
    union { float f; uint32_t i; } ux = {x}, uy = {y};
    int ex = (ux.i >> 23) & 0xff;
    int ey = (uy.i >> 23) & 0xff;
    uint32_t sx = ux.i & 0x80000000U;
    uint32_t i;
    uint32_t uxi = ux.i;

    if (uy.i << 1 == 0 || (uy.i & 0x7fffffffU) > 0x7f800000U || ex == 0xff)
        return (x * y) / (x * y);

    if (uxi << 1 <= uy.i << 1) {
        if (uxi << 1 == uy.i << 1)
            return 0.0f * x;
        return x;
    }

    if (!ex) {
        for (i = uxi << 9; (i >> 31) == 0; ex--, i <<= 1);
        uxi <<= -ex + 1;
    } else {
        uxi &= -1U >> 9;
        uxi |= 1U << 23;
    }

    if (!ey) {
        for (i = uy.i << 9; (i >> 31) == 0; ey--, i <<= 1);
        uy.i <<= -ey + 1;
    } else {
        uy.i &= -1U >> 9;
        uy.i |= 1U << 23;
    }

    for (; ex > ey; ex--) {
        i = uxi - uy.i;
        if ((i >> 31) == 0) {
            if (i == 0)
                return 0.0f * x;
            uxi = i;
        }
        uxi <<= 1;
    }
    i = uxi - uy.i;
    if ((i >> 31) == 0) {
        if (i == 0)
            return 0.0f * x;
        uxi = i;
    }

    for (; (uxi >> 23) == 0; uxi <<= 1, ex--);

    if (ex > 0) {
        uxi -= 1U << 23;
        uxi |= (uint32_t)ex << 23;
    } else {
        uxi >>= -ex + 1;
    }
    uxi |= sx;
    ux.i = uxi;
    return ux.f;
}


void putd(int32_t i) {
    printf("%d", i);
}

void putld(int64_t i) {
    printf("%ld", i);
}

void putlx(uint64_t i) {
    printf("%lx", i);
}

void putf(float f) {
    printf("%f", f);
}

void putlf(double f) {
    printf("%lf", f);
}

void putbool(bool b) {
    printf("%s", b ? "true" : "false");
}

unsigned int rgenseed() {
    return (unsigned int)time(NULL);
}

void rseed(unsigned int seed) {
    srand(seed);
}

void rinit() {
    rseed(rgenseed());
}

bool rbit() {
    return rand() > (RAND_MAX / 2);
}
