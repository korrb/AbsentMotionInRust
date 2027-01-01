// am::Easing implemented by the Rust crate shared/rust/am_easing. easing.cpp is the C++ original.
#include "easing.h"

#include <cstddef>

static_assert(sizeof(am::Easing) == 44 && offsetof(am::Easing, p) == 4 && offsetof(am::Easing, count) == 36,
              "am::Easing no longer matches CEasing in am_easing");

extern "C" {
void am_parse_easing(const char* text, am::Easing* out);
float am_ease(const am::Easing* easing, float time);
double am_simplex_noise2(double x, double y, bool standard);
}

namespace am {

Easing ParseEasing(const char* text) {
    Easing e;
    am_parse_easing(text, &e);
    return e;
}

float Ease(const Easing& easing, float u) { return am_ease(&easing, u); }

double SimplexNoise2(double x, double y, bool standard) { return am_simplex_noise2(x, y, standard); }

}
