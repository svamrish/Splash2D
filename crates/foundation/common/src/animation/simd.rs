//! Architecture-agnostic SIMD interpolation primitives.
//!
//! Provides hardware SIMD-accelerated lerp across:
//! - WebAssembly: WASM SIMD128 (`target_arch = "wasm32"`, `target_feature = "simd128"`)
//! - x86_64: SSE (`target_arch = "x86_64"`)
//! - x86: SSE (`target_arch = "x86"`, `target_feature = "sse"`)
//! - AArch64: ARM NEON (`target_arch = "aarch64"`)
//! - ARM 32-bit: ARM NEON (`target_arch = "arm"`, `target_feature = "neon"`)
//! - Universal scalar fallback for any other architecture or when SIMD features are absent.

#[cfg(all(target_arch = "wasm32", target_feature = "simd128"))]
mod imp {
    use core::arch::wasm32::*;

    #[inline(always)]
    pub unsafe fn lerp_4(a: *const f32, b: *const f32, out: *mut f32, t: f32) {
        let prog = f32x4_splat(t);
        let va = v128_load(a as *const v128);
        let vb = v128_load(b as *const v128);
        let diff = f32x4_sub(vb, va);
        let step = f32x4_mul(diff, prog);
        let res = f32x4_add(va, step);
        v128_store(out as *mut v128, res);
    }
}

#[cfg(target_arch = "x86_64")]
mod imp {
    use core::arch::x86_64::*;

    #[inline(always)]
    pub unsafe fn lerp_4(a: *const f32, b: *const f32, out: *mut f32, t: f32) {
        let prog = _mm_set1_ps(t);
        let va = _mm_loadu_ps(a);
        let vb = _mm_loadu_ps(b);
        let diff = _mm_sub_ps(vb, va);
        let step = _mm_mul_ps(diff, prog);
        let res = _mm_add_ps(va, step);
        _mm_storeu_ps(out, res);
    }
}

#[cfg(all(target_arch = "x86", target_feature = "sse"))]
mod imp {
    use core::arch::x86::*;

    #[inline(always)]
    pub unsafe fn lerp_4(a: *const f32, b: *const f32, out: *mut f32, t: f32) {
        let prog = _mm_set1_ps(t);
        let va = _mm_loadu_ps(a);
        let vb = _mm_loadu_ps(b);
        let diff = _mm_sub_ps(vb, va);
        let step = _mm_mul_ps(diff, prog);
        let res = _mm_add_ps(va, step);
        _mm_storeu_ps(out, res);
    }
}

#[cfg(target_arch = "aarch64")]
mod imp {
    use core::arch::aarch64::*;

    #[inline(always)]
    pub unsafe fn lerp_4(a: *const f32, b: *const f32, out: *mut f32, t: f32) {
        let prog = vdupq_n_f32(t);
        let va = vld1q_f32(a);
        let vb = vld1q_f32(b);
        let diff = vsubq_f32(vb, va);
        let step = vmulq_f32(diff, prog);
        let res = vaddq_f32(va, step);
        vst1q_f32(out, res);
    }
}

#[cfg(all(target_arch = "arm", target_feature = "neon"))]
mod imp {
    use core::arch::arm::*;

    #[inline(always)]
    pub unsafe fn lerp_4(a: *const f32, b: *const f32, out: *mut f32, t: f32) {
        let prog = vdupq_n_f32(t);
        let va = vld1q_f32(a);
        let vb = vld1q_f32(b);
        let diff = vsubq_f32(vb, va);
        let step = vmulq_f32(diff, prog);
        let res = vaddq_f32(va, step);
        vst1q_f32(out, res);
    }
}

#[cfg(not(any(
    all(target_arch = "wasm32", target_feature = "simd128"),
    target_arch = "x86_64",
    all(target_arch = "x86", target_feature = "sse"),
    target_arch = "aarch64",
    all(target_arch = "arm", target_feature = "neon"),
)))]
mod imp {
    #[inline(always)]
    pub unsafe fn lerp_4(a: *const f32, b: *const f32, out: *mut f32, t: f32) {
        *out.add(0) = *a.add(0) + (*b.add(0) - *a.add(0)) * t;
        *out.add(1) = *a.add(1) + (*b.add(1) - *a.add(1)) * t;
        *out.add(2) = *a.add(2) + (*b.add(2) - *a.add(2)) * t;
        *out.add(3) = *a.add(3) + (*b.add(3) - *a.add(3)) * t;
    }
}

/// Interpolates a 4-float array `a` towards `b` by factor `t` using SIMD where available.
#[inline(always)]
pub fn lerp_f32x4(a: [f32; 4], b: [f32; 4], t: f32) -> [f32; 4] {
    let mut out = [0.0f32; 4];
    unsafe {
        imp::lerp_4(a.as_ptr(), b.as_ptr(), out.as_mut_ptr(), t);
    }
    out
}

/// Interpolates a 4-float array `a` in-place towards `b` by factor `t` using SIMD where available.
#[inline(always)]
pub fn lerp_f32x4_in_place(a: &mut [f32; 4], b: &[f32; 4], t: f32) {
    unsafe {
        imp::lerp_4(a.as_ptr(), b.as_ptr(), a.as_mut_ptr(), t);
    }
}

/// Interpolates contiguous slices of `f32`s from `a` towards `b` into `out` by factor `t`.
///
/// Chunks of 4 floats are accelerated via 128-bit SIMD, and any trailing elements are processed
/// with scalar lerp.
#[inline]
pub fn lerp_slice(a: &[f32], b: &[f32], out: &mut [f32], t: f32) {
    let len = a.len().min(b.len()).min(out.len());
    let chunks = len / 4;
    let remainder = len % 4;

    let p_a = a.as_ptr();
    let p_b = b.as_ptr();
    let p_out = out.as_mut_ptr();

    unsafe {
        for i in 0..chunks {
            let offset = i * 4;
            imp::lerp_4(p_a.add(offset), p_b.add(offset), p_out.add(offset), t);
        }

        let rem_offset = chunks * 4;
        for i in 0..remainder {
            let idx = rem_offset + i;
            let va = *p_a.add(idx);
            let vb = *p_b.add(idx);
            *p_out.add(idx) = va + (vb - va) * t;
        }
    }
}
