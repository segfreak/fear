
#include <stdint.h>
#include <stdio.h>
#include <stddef.h>
#include <stdlib.h>
#include <stdbool.h>

void putd(int32_t i) {
    printf("%d", i);
}

void putld(int64_t i) {
    printf("%ld", i);
}

void putlx(uint64_t i) {
    printf("0x%lx", i);
}

void putf(float f) {
    printf("%f", f);
}

void putlf(double f) {
    printf("%lf", f);
}

bool randbool() {
    return rand() > (RAND_MAX / 2);
}
