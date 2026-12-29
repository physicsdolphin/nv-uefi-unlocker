// Locked GeForce Ada issues FP16 mma.sync with FP32 accumulate at half the rate
// of FP16 accumulate. The ratio is clock-independent: ~0.5 locked, ~1.0 unlocked.
#include <cstdio>
#include <cstdlib>
#include <chrono>
#include <cuda_runtime.h>
#define CK(x) do { cudaError_t e = (x); if (e) { fprintf(stderr, "%s\n", cudaGetErrorString(e)); exit(2); } } while (0)
constexpr int UNROLL = 32;

template <bool ACC32> __global__ void run(int iters, unsigned* out) {
  unsigned a = threadIdx.x & 1, z = 0;
  float f[8][4] = {}; unsigned h[8][2] = {};
  for (int i = 0; i < iters; i++) {
#pragma unroll
    for (int u = 0; u < UNROLL; u++) {
      int k = u & 7;
      if (ACC32)
        asm volatile("mma.sync.aligned.m16n8k16.row.col.f32.f16.f16.f32 {%0,%1,%2,%3},{%4,%4,%4,%4},{%5,%5},{%0,%1,%2,%3};"
                     : "+f"(f[k][0]), "+f"(f[k][1]), "+f"(f[k][2]), "+f"(f[k][3]) : "r"(a), "r"(z));
      else
        asm volatile("mma.sync.aligned.m16n8k16.row.col.f16.f16.f16.f16 {%0,%1},{%2,%2,%2,%2},{%3,%3},{%0,%1};"
                     : "+r"(h[k][0]), "+r"(h[k][1]) : "r"(a), "r"(z));
    }
  }
  unsigned s = 0;
  for (int k = 0; k < 8; k++) s += ACC32 ? (unsigned)(f[k][0] + f[k][1] + f[k][2] + f[k][3]) : h[k][0] + h[k][1];
  if (s == 0xdeadbeef) *out = s;
}

template <bool ACC32> double tflops(int blocks, unsigned* out) {
  const int iters = 40000;
  run<ACC32><<<blocks, 256>>>(iters, out); CK(cudaDeviceSynchronize());
  double best = 0;
  for (int r = 0; r < 5; r++) {
    auto t = std::chrono::steady_clock::now();
    run<ACC32><<<blocks, 256>>>(iters, out); CK(cudaDeviceSynchronize());
    double s = std::chrono::duration<double>(std::chrono::steady_clock::now() - t).count();
    double v = 4096.0 * UNROLL * iters * (256 / 32) * blocks / s / 1e12;
    if (v > best) best = v;
  }
  return best;
}

int main() {
  cudaDeviceProp p; CK(cudaGetDeviceProperties(&p, 0));
  unsigned* out; CK(cudaMalloc(&out, 4));
  int blocks = p.multiProcessorCount * 4;
  double a32 = tflops<true>(blocks, out), a16 = tflops<false>(blocks, out), r = a32 / a16;
  const char* v = r > 0.8 ? "UNLOCKED" : r < 0.65 ? "LOCKED" : "UNCLEAR";
  printf("%s ratio=%.3f fp16_acc32=%.1f fp16_acc16=%.1f TFLOPS sm=%d %s\n", p.name, r, a32, a16, p.multiProcessorCount, v);
  return r > 0.8 ? 0 : 1;
}
