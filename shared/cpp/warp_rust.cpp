// am::warp implemented by the Rust crate shared/rust/am_warp. warp.cpp is the C++ original.
#include "warp.h"

#include <cstddef>

using am::warp::Pin;

namespace {

struct Motion {
    double centerX, centerY, ar, ai, tx, ty, power;
};

static_assert(sizeof(Pin) == 28 && offsetof(Pin, mode) == 16 && offsetof(Pin, scale) == 24, "warp::Pin no longer matches Pin in am_warp");

}

extern "C" {
am::warp::Spot am_warp_along(float distance, float length, bool closed);
float am_warp_anchor(int align, float left, float right);
am::warp::Start am_warp_top_start(const float* x, size_t nx, const float* y, size_t ny, float length);
bool am_warp_at_rest(const Pin* pins, size_t n);
double am_warp_power(float falloff);
size_t am_warp_solve(const Pin* pins, size_t n, float falloff, Motion* motion, double* points);
void am_warp_source(const Motion* motion, const double* px, const double* py, const double* cx, const double* cy, size_t n, double x, double y, double* out);
void am_warp_mesh_angles(const Pin* pins, size_t n, float* out);
void am_warp_mesh_source(const Pin* pins, size_t n, const float* angles, float falloff, double x, double y, double* out);
}

namespace am::warp {

Spot Along(float distance, float length, bool closed) { return am_warp_along(distance, length, closed); }

float Anchor(int align, float left, float right) { return am_warp_anchor(align, left, right); }

Start TopStart(const std::vector<float>& x, const std::vector<float>& y, float length) {
    return am_warp_top_start(x.data(), x.size(), y.data(), y.size(), length);
}

bool AtRest(const std::vector<Pin>& pins) { return am_warp_at_rest(pins.data(), pins.size()); }

double Power(float falloff) { return am_warp_power(falloff); }

Bend Solve(const std::vector<Pin>& pins, float falloff) {
    Motion m;
    double points[4 * kMaxPins];
    const size_t n = am_warp_solve(pins.data(), pins.size(), falloff, &m, points);
    Bend bend;
    bend.x.assign(points, points + n);
    bend.y.assign(points + kMaxPins, points + kMaxPins + n);
    bend.cx.assign(points + 2 * kMaxPins, points + 2 * kMaxPins + n);
    bend.cy.assign(points + 3 * kMaxPins, points + 3 * kMaxPins + n);
    bend.centerX = m.centerX;
    bend.centerY = m.centerY;
    bend.ar = m.ar;
    bend.ai = m.ai;
    bend.tx = m.tx;
    bend.ty = m.ty;
    bend.power = m.power;
    return bend;
}

void Source(const Bend& bend, double x, double y, double* sourceX, double* sourceY) {
    const Motion m{bend.centerX, bend.centerY, bend.ar, bend.ai, bend.tx, bend.ty, bend.power};
    double out[2];
    am_warp_source(&m, bend.x.data(), bend.y.data(), bend.cx.data(), bend.cy.data(), bend.cx.size(), x, y, out);
    *sourceX = out[0];
    *sourceY = out[1];
}

std::vector<float> MeshAngles(const std::vector<Pin>& pins) {
    std::vector<float> angles(pins.size() * 2, 0);
    am_warp_mesh_angles(pins.data(), pins.size(), angles.data());
    return angles;
}

void MeshSource(const std::vector<Pin>& pins, const std::vector<float>& angles, float falloff, double x, double y, double* sourceX, double* sourceY) {
    double out[2];
    am_warp_mesh_source(pins.data(), pins.size(), angles.data(), falloff, x, y, out);
    *sourceX = out[0];
    *sourceY = out[1];
}

}
