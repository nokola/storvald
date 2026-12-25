//! Instructions for vectors that `core::arch` asks for by name.

#[cfg(target_arch = "x86_64")]
mod of_x86 {
    use std::arch::x86_64::*;
    use std::mem::transmute;

    const BYTES: [i8; 32] = [0, 1, -1, 127, -128, 2, 16, 15, 99, -99, 5, 6, 7, -7, 100, -100, 1, 3, 5, 7, 9, 11, 13, 15, -128, -2, 64, 65, 66, 127, 127, 0];
    const WORDS: [i16; 16] = [0, 1, -1, 32767, -32768, 255, 256, -129, 127, 128, 300, -300, -32768, 32767, 77, 4096];
    const OTHER: [i16; 16] = [5, -5, -32768, 32767, -32768, 1000, -1000, 16384, 1, 2, 3, 4, -32768, -32767, 200, 8];
    const LONG: [i32; 8] = [0, 1, -1, 40000, -40000, i32::MAX, i32::MIN, 65535];

    #[target_feature(enable = "sse2")]
    fn of_floats() {
        let one = _mm_setr_ps(1.0, f32::NAN, 3.0, -0.0);
        let other = _mm_setr_ps(2.0, 2.0, f32::NAN, 0.0);
        let show = |vector: __m128| println!("{:x?}", unsafe { transmute::<__m128, [u32; 4]>(vector) });
        show(_mm_cmpunord_ps(one, other));
        show(_mm_cmpord_ps(one, other));
        show(_mm_cmplt_ss(one, other));
        show(_mm_cmpneq_ss(one, other));
        println!("{:x?}", unsafe { transmute::<__m128d, [u64; 2]>(_mm_cmpunord_pd(_mm_setr_pd(1.0, f64::NAN), _mm_setr_pd(1.0, 1.0))) });
    }

    #[target_feature(enable = "avx")]
    fn of_floats_in_each_way() {
        let one = _mm256_setr_ps(1.0, 2.0, 3.0, f32::NAN, 1.0, f32::NAN, -0.0, f32::INFINITY);
        let other = _mm256_setr_ps(1.0, 3.0, 2.0, 1.0, f32::NAN, f32::NAN, 0.0, f32::INFINITY);
        macro_rules! each {
            ($($how:literal)+) => { $(println!("{} {:08b}", $how, _mm256_movemask_ps(_mm256_cmp_ps::<$how>(one, other)));)+ };
        }
        each!(0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 21 27 31);
    }

    #[target_feature(enable = "ssse3,sse4.1")]
    fn of_16_bytes() {
        let words = |from: &[i16; 16]| unsafe { _mm_loadu_si128(from.as_ptr().cast()) };
        let bytes = unsafe { _mm_loadu_si128(BYTES.as_ptr().cast()) };
        let show = |vector: __m128i| println!("{:?}", unsafe { transmute::<__m128i, [i16; 8]>(vector) });
        show(_mm_mulhrs_epi16(words(&WORDS), words(&OTHER)));
        show(_mm_madd_epi16(words(&WORDS), words(&OTHER)));
        show(_mm_maddubs_epi16(bytes, words(&OTHER)));
        show(_mm_shuffle_epi8(words(&WORDS), bytes));
        show(_mm_packus_epi16(words(&WORDS), words(&OTHER)));
        show(_mm_packs_epi16(words(&WORDS), words(&OTHER)));
        show(_mm_packus_epi32(words(&WORDS), words(&OTHER)));
        show(_mm_packs_epi32(words(&WORDS), words(&OTHER)));
        show(_mm_mulhi_epi16(words(&WORDS), words(&OTHER)));
        show(_mm_mulhi_epu16(words(&WORDS), words(&OTHER)));
        show(_mm_sign_epi8(bytes, words(&OTHER)));
        show(_mm_sign_epi16(words(&OTHER), words(&WORDS)));
        show(_mm_sign_epi32(words(&OTHER), words(&WORDS)));
        let floats = _mm_setr_ps(2.5, -2.5, 3.49, -0.2);
        macro_rules! round {
            ($($how:ident)+) => { $(println!("{:?}", unsafe { transmute::<__m128, [f32; 4]>(_mm_round_ps::<$how>(floats)) });)+ };
        }
        round!(_MM_FROUND_TO_NEAREST_INT _MM_FROUND_TO_NEG_INF _MM_FROUND_TO_POS_INF _MM_FROUND_TO_ZERO _MM_FROUND_CUR_DIRECTION);
    }

    #[target_feature(enable = "avx2")]
    fn of_32_bytes() {
        let words = |from: &[i16; 16]| unsafe { _mm256_loadu_si256(from.as_ptr().cast()) };
        let bytes = unsafe { _mm256_loadu_si256(BYTES.as_ptr().cast()) };
        let long = unsafe { _mm256_loadu_si256(LONG.as_ptr().cast()) };
        let show = |vector: __m256i| println!("{:?}", unsafe { transmute::<__m256i, [i16; 16]>(vector) });
        show(_mm256_mulhrs_epi16(words(&WORDS), words(&OTHER)));
        show(_mm256_madd_epi16(words(&WORDS), words(&OTHER)));
        show(_mm256_maddubs_epi16(bytes, words(&OTHER)));
        show(_mm256_sad_epu8(bytes, words(&OTHER)));
        show(_mm256_shuffle_epi8(words(&WORDS), bytes));
        show(_mm256_packus_epi16(words(&WORDS), words(&OTHER)));
        show(_mm256_packs_epi16(words(&WORDS), words(&OTHER)));
        show(_mm256_packus_epi32(long, words(&OTHER)));
        show(_mm256_packs_epi32(long, words(&OTHER)));
        show(_mm256_avg_epu8(bytes, words(&OTHER)));
        show(_mm256_avg_epu16(words(&WORDS), words(&OTHER)));
        show(_mm256_mulhi_epi16(words(&WORDS), words(&OTHER)));
        show(_mm256_mulhi_epu16(words(&WORDS), words(&OTHER)));
        show(_mm256_sign_epi8(bytes, words(&OTHER)));
        show(_mm256_sign_epi16(words(&OTHER), words(&WORDS)));
        show(_mm256_sign_epi32(words(&OTHER), words(&WORDS)));
        show(unsafe { _mm256_lddqu_si256(BYTES.as_ptr().cast()) });
        let places = _mm256_setr_epi32(7, 0, 9, -1, 3, 3, 100, 5);
        show(_mm256_permutevar8x32_epi32(long, places));
        show(_mm256_castps_si256(_mm256_permutevar8x32_ps(_mm256_castsi256_ps(long), places)));
        let bits = _mm256_setr_epi32(0, 1, 31, 32, 33, -1, 5, 16);
        show(_mm256_sllv_epi32(long, bits));
        show(_mm256_srlv_epi32(long, bits));
        show(_mm256_srav_epi32(long, bits));
        let bits = _mm256_setr_epi64x(0, 63, 64, -1);
        show(_mm256_sllv_epi64(long, bits));
        show(_mm256_srlv_epi64(long, bits));
        for by in [0, 3, 15, 16, 40, 70] {
            let by = _mm_cvtsi64_si128(by);
            show(_mm256_sll_epi16(words(&WORDS), by));
            show(_mm256_srl_epi16(words(&WORDS), by));
            show(_mm256_sra_epi16(words(&WORDS), by));
            show(_mm256_sll_epi32(long, by));
            show(_mm256_srl_epi32(long, by));
            show(_mm256_sra_epi32(long, by));
            show(_mm256_sll_epi64(long, by));
            show(_mm256_srl_epi64(long, by));
        }
    }

    pub fn show_all() {
        // Safe: only where the processor has them.
        unsafe {
            of_floats();
            if is_x86_feature_detected!("avx") {
                of_floats_in_each_way();
            }
            if is_x86_feature_detected!("ssse3") && is_x86_feature_detected!("sse4.1") {
                of_16_bytes();
            }
            if is_x86_feature_detected!("avx2") {
                of_32_bytes();
            }
        }
    }
}

fn main() {
    #[cfg(target_arch = "x86_64")]
    of_x86::show_all();
}
