// cutout.h implemented by shared/rust/am_cutout; replaces cutout.cpp in the build.
#include "cutout.h"

extern "C" {
void am_cutout_letterbox(int width, int height, int size, int *out);
void am_cutout_unpremultiply(uint8_t *rgba, size_t stride, int width, int height);
bool am_cutout_net_input(const uint8_t *rgba, size_t stride, int width, int height, int size, const int *box, float *planes);
void am_cutout_clean(float *alpha, int w, int h);
int am_cutout_refine(uint8_t *rgba, size_t stride, int width, int height, const float *alpha, int w, int h, const void *cancel);
}

namespace cutout {

static_assert(sizeof(Letterbox) == 4 * sizeof(int));
static_assert(sizeof(std::atomic<bool>) == 1);

Letterbox letterbox(int width, int height, int size) {
    Letterbox box;
    am_cutout_letterbox(width, height, size, &box.left);
    return box;
}

void unpremultiply(uint8_t *rgba, size_t stride, int width, int height) { am_cutout_unpremultiply(rgba, stride, width, height); }

bool netInput(const uint8_t *rgba, size_t stride, int width, int height, int size, const Letterbox &box, float *planes) {
    return am_cutout_net_input(rgba, stride, width, height, size, &box.left, planes);
}

void clean(float *alpha, int w, int h) { am_cutout_clean(alpha, w, h); }

int refine(uint8_t *rgba, size_t stride, int width, int height, const float *alpha, int w, int h, const std::atomic<bool> &cancel) {
    return am_cutout_refine(rgba, stride, width, height, alpha, w, h, &cancel);
}

}
