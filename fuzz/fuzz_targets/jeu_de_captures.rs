#![no_main]
libfuzzer_sys::fuzz_target!(|data: &[u8]| vq_fuzz_cibles::cible_jeu_de_captures(data));
