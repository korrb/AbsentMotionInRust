// am::textanim implemented by the Rust crate shared/rust/am_textanim. textanim.cpp is the C++ original.
#include "textanim.h"

#include <cstddef>

using Sink = void (*)(void* out, const void* data, size_t n);
using am::textanim::Wiggle;

static_assert(sizeof(Wiggle) == 12 && offsetof(Wiggle, angle) == 8, "Wiggle no longer matches am_textanim");

namespace {

// Copies a Rust result into a std::string or std::vector.
template <class C>
void fill(void* out, const void* data, size_t n) {
    const auto* p = static_cast<const typename C::value_type*>(data);
    static_cast<C*>(out)->assign(p, p + n);
}

const uint8_t* bytes(const std::string& s) { return reinterpret_cast<const uint8_t*>(s.data()); }

using Ints = std::vector<int>;
using Floats = std::vector<float>;

}

extern "C" {
void am_text_fill_ints(void* out, const int* data, size_t n) { fill<Ints>(out, data, n); }
uint64_t am_text_mix(uint64_t x);
bool am_text_space(uint32_t c);
bool am_text_spaceless(uint32_t c);
float am_text_reveal(float progress, int rank, int steps, float softness);
float am_text_range_weight(int shape, int index, int count, float start, float end);
double am_text_frame_ms(double ms, int fps);
bool am_text_picked(int index, uint64_t seed, float seconds, float fraction, float every);
Wiggle am_text_shake(int style, int index, uint64_t seed, float seconds, float speed, float cycles, float spread, float amount, float turn);
void am_text_code_points(const uint8_t* text, size_t n, Sink sink, void* out, void* starts);
void am_text_utf8(uint32_t c, Sink sink, void* out);
int am_text_split(const uint8_t* text, size_t n, const int* breaks, size_t nb, Sink sink, void* character, void* word, int* words);
int am_text_ranks(int count, int direction, uint64_t seed, Sink sink, void* out);
void am_text_shuffled_ranks(int count, float seed, Sink sink, void* out);
void am_text_count_numbers(const uint8_t* text, size_t n, double add, double multiply, int decimals, int separator, Sink sink, void* out);
void am_text_timecode(double seconds, double fps, int format, Sink sink, void* out);
void am_text_scramble(const uint8_t* text, size_t n, float progress, int direction, uint64_t seed, int64_t tick, int charset,
                      const uint8_t* custom, size_t nc, bool keepSpaces, float amount, float start, float end, Sink sink, void* out);
void am_text_space_rows(float before, float space, int count, float width, Sink sink, void* out);
void am_text_type_times(const uint8_t* text, size_t n, float speed, float pause, Sink sink, void* out);
void am_text_blip_times(const uint8_t* text, size_t n, float speed, float pause, int every, Sink sink, void* out);
}

namespace am::textanim {

uint64_t Mix(uint64_t x) { return am_text_mix(x); }
bool Space(uint32_t c) { return am_text_space(c); }
bool Spaceless(uint32_t c) { return am_text_spaceless(c); }

std::vector<uint32_t> CodePoints(const std::string& utf8, std::vector<int>* starts) {
    std::vector<uint32_t> out;
    // Like the original, starts is appended to, not replaced.
    Ints found;
    am_text_code_points(bytes(utf8), utf8.size(), fill<std::vector<uint32_t>>, &out, starts ? &found : nullptr);
    if (starts) starts->insert(starts->end(), found.begin(), found.end());
    return out;
}

std::string Utf8(uint32_t c) {
    std::string out;
    am_text_utf8(c, fill<std::string>, &out);
    return out;
}

Segments Split(const std::string& utf8, const std::vector<int>& wordBreaks) {
    Segments s;
    s.characters = am_text_split(bytes(utf8), utf8.size(), wordBreaks.data(), wordBreaks.size(), fill<Ints>, &s.character, &s.word, &s.words);
    return s;
}

std::vector<int> Ranks(int count, int direction, uint64_t seed, int* steps) {
    Ints out;
    const int n = am_text_ranks(count, direction, seed, fill<Ints>, &out);
    if (steps) *steps = n;
    return out;
}

std::vector<int> ShuffledRanks(int count, float seed) {
    Ints out;
    am_text_shuffled_ranks(count, seed, fill<Ints>, &out);
    return out;
}

float Reveal(float progress, int rank, int steps, float softness) { return am_text_reveal(progress, rank, steps, softness); }
float RangeWeight(int shape, int index, int count, float start, float end) { return am_text_range_weight(shape, index, count, start, end); }

std::string CountNumbers(const std::string& text, double add, double multiply, int decimals, int separator) {
    std::string out;
    am_text_count_numbers(bytes(text), text.size(), add, multiply, decimals, separator, fill<std::string>, &out);
    return out;
}

double FrameMs(double ms, int fps) { return am_text_frame_ms(ms, fps); }

std::string FormatTimecode(double seconds, double fps, int format) {
    std::string out;
    am_text_timecode(seconds, fps, format, fill<std::string>, &out);
    return out;
}

std::string Scramble(const std::string& text, float progress, int direction, uint64_t seed, int64_t tick, int charset,
                     const std::string& custom, bool keepSpaces, float amount, float start, float end) {
    std::string out;
    am_text_scramble(bytes(text), text.size(), progress, direction, seed, tick, charset, bytes(custom), custom.size(), keepSpaces, amount, start, end,
                     fill<std::string>, &out);
    return out;
}

std::vector<int> SpaceRows(float before, float space, int count, float width) {
    Ints out;
    am_text_space_rows(before, space, count, width, fill<Ints>, &out);
    return out;
}

std::vector<float> TypeTimes(const std::string& text, float speed, float pause) {
    Floats out;
    am_text_type_times(bytes(text), text.size(), speed, pause, fill<Floats>, &out);
    return out;
}

std::vector<float> BlipTimes(const std::string& text, float speed, float pause, int every) {
    Floats out;
    am_text_blip_times(bytes(text), text.size(), speed, pause, every, fill<Floats>, &out);
    return out;
}

bool Picked(int index, uint64_t seed, float seconds, float fraction, float every) { return am_text_picked(index, seed, seconds, fraction, every); }

Wiggle Shake(int style, int index, uint64_t seed, float seconds, float speed, float cycles, float spread, float amount, float turn) {
    return am_text_shake(style, index, seed, seconds, speed, cycles, spread, amount, turn);
}

}
