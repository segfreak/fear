
#include <stdint.h>
#include <stdio.h>
#include <stddef.h>
#include <stdlib.h>
#include <stdbool.h>
#include <time.h>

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
