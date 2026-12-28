#![no_main]
libfuzzer_sys::fuzz_target!(|data: &[u8]| vq_fuzz_cibles::cible_paquet_e3(data));
