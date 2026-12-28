#![no_main]
libfuzzer_sys::fuzz_target!(|data: &[u8]| vq_fuzz_cibles::cible_catalogue_d1(data));
