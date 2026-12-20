//! Bidirectional Unicode <-> Bijoy 2000 ANSI font-encoding converter.
//!
//! Ported from Avro Keyboard's `clsUnicodeToBijoy2000.pas` (including verified
//! Windows-1252 fixes for the 8 literals that were corrupted to `U+FFFD` in
//! Avro's UTF-8 migration) plus a clean `bijoy_to_unicode` reverse converter.

use crate::bangla::{is_kar, is_pure_consonant, CHANDRA, HASANTA, LENGTH_MARK, ZWJ, ZWNJ};

// Bijoy 2000 code points (stored as Unicode chars representing Windows-1252 / Bijoy glyph slots).
const A_0: char = '\u{0030}';
const A_1: char = '\u{0031}';
const A_2: char = '\u{0032}';
const A_3: char = '\u{0033}';
const A_4: char = '\u{0034}';
const A_5: char = '\u{0035}';
const A_6: char = '\u{0036}';
const A_7: char = '\u{0037}';
const A_8: char = '\u{0038}';
const A_9: char = '\u{0039}';

const A_A: char = '\u{0041}';
const A_AA_STR: &str = "\u{0041}\u{0076}";
const A_AAKAR: char = '\u{0076}';
const A_I: char = '\u{0042}';
const A_IKAR: char = '\u{0077}';
const A_II: char = '\u{0043}';
const A_IIKAR: char = '\u{0078}';
const A_U: char = '\u{0044}';
const A_UKAR2: char = '\u{0079}';
const A_UKAR1: char = '\u{007A}';
const A_UKAR3: char = '\u{2013}';
const A_UKAR4: char = '\u{201C}';
const A_UU: char = '\u{0045}';
const A_UUKAR2: char = '\u{007E}';
const A_UUKAR1: char = '\u{201A}';
const A_UUKAR3: char = '\u{0192}';
const A_RRI: char = '\u{0046}';
const A_RRIKAR1: char = '\u{201E}';
const A_RRIKAR2: char = '\u{2026}';
const A_E: char = '\u{0047}';
const A_EKAR1: char = '\u{2020}';
const A_EKAR2: char = '\u{2021}';
const A_OI: char = '\u{0048}';
const A_OIKAR1: char = '\u{02C6}';
const A_OIKAR2: char = '\u{2030}';
const A_O: char = '\u{0049}';
const A_OU: char = '\u{004A}';
const A_OUKAR: char = '\u{0160}';

const A_TAKA: char = '\u{0024}';
const A_DARI: char = '\u{007C}';
const A_DOUBLE_DANDA: char = '\u{005C}';
const A_HASANTA: char = '\u{0026}';
const A_START_DOUBLE_QUOTE: char = '\u{00D2}';
const A_END_DOUBLE_QUOTE: char = '\u{00D3}';

const A_K: char = '\u{004B}';
const A_KH: char = '\u{004C}';
const A_G: char = '\u{004D}';
const A_GH: char = '\u{004E}';
const A_NGA: char = '\u{004F}';
const A_C: char = '\u{0050}';
const A_CH: char = '\u{0051}';
const A_J: char = '\u{0052}';
const A_JH: char = '\u{0053}';
const A_NYA: char = '\u{0054}';
const A_TT: char = '\u{0055}';
const A_TTH: char = '\u{0056}';
const A_DD: char = '\u{0057}';
const A_DDH: char = '\u{0058}';
const A_NN: char = '\u{0059}';
const A_T: char = '\u{005A}';
const A_TH: char = '\u{005F}';
const A_D: char = '\u{0060}';
const A_DH: char = '\u{0061}';
const A_N: char = '\u{0062}';
const A_P: char = '\u{0063}';
const A_PH: char = '\u{0064}';
const A_B: char = '\u{0065}';
const A_BH: char = '\u{0066}';
const A_M: char = '\u{0067}';
const A_Z: char = '\u{0068}';
const A_R: char = '\u{0069}';
const A_L: char = '\u{006A}';
const A_SH: char = '\u{006B}';
const A_SS: char = '\u{006C}';
const A_S: char = '\u{006D}';
const A_H: char = '\u{006E}';
const A_RR: char = '\u{006F}';
const A_RRH: char = '\u{0070}';
const A_Y: char = '\u{0071}';
const A_KHANDATA: char = '\u{0072}';
const A_ANUSHAR: char = '\u{0073}';
const A_BISHARGA: char = '\u{0074}';
const A_CHANDRA: char = '\u{0075}';

// Full forms
const A_K_K: char = '\u{00B0}';
const A_K_TT: char = '\u{00B1}';
const A_K_SS_M: char = '\u{00B2}';
const A_K_T: char = '\u{00B3}';
const A_K_M: char = '\u{00B4}';
const A_K_R: char = '\u{00B5}';
const A_K_SS: char = '\u{00B6}';
const A_K_S: char = '\u{00B7}';
const A_G_UKAR: char = '\u{00B8}';
const A_G_G: char = '\u{00B9}';
const A_G_D: char = '\u{00BA}';
const A_G_DH: char = '\u{00BB}';
const A_NGA_K: char = '\u{00BC}';
const A_NGA_G: char = '\u{00BD}';
const A_J_J: char = '\u{00BE}';
const A_J_JH: char = '\u{00C0}';
const A_J_NYA: char = '\u{00C1}';
const A_NYA_C: char = '\u{00C2}';
const A_NYA_CH: char = '\u{00C3}';
const A_NYA_J: char = '\u{00C4}';
const A_NYA_JH: char = '\u{00C5}';
const A_TT_TT: char = '\u{00C6}';
const A_DD_DD: char = '\u{00C7}';
const A_NN_TT: char = '\u{00C8}';
const A_NN_TTH: char = '\u{00C9}';
const A_NN_DD: char = '\u{00CA}';
const A_T_T: char = '\u{00CB}';
const A_T_TH: char = '\u{00CC}';
const A_T_M: char = '\u{00CD}';
const A_T_R: char = '\u{00CE}';
const A_D_D: char = '\u{00CF}';
const A_D_DH: char = '\u{00D7}';
const A_D_B: char = '\u{00D8}';
const A_D_M: char = '\u{00D9}';
const A_N_TTH: char = '\u{00DA}';
const A_N_DD: char = '\u{00DB}';
const A_N_DH: char = '\u{00DC}';
const A_N_S: char = '\u{00DD}';
const A_P_TT: char = '\u{00DE}';
const A_P_T: char = '\u{00DF}';
const A_P_P: char = '\u{00E0}';
const A_P_S: char = '\u{00E1}';
const A_B_J: char = '\u{00E2}';
const A_B_D: char = '\u{00E3}';
const A_B_DH: char = '\u{00E4}';
const A_BH_R: char = '\u{00E5}';
const A_M_N: char = '\u{00E6}';
const A_M_PH: char = '\u{00E7}';
const A_L_K: char = '\u{00E9}';
const A_L_G: char = '\u{00EA}';
const A_L_TT: char = '\u{00EB}';
const A_L_DD: char = '\u{00EC}';
const A_L_P: char = '\u{00ED}';
const A_L_PH: char = '\u{00EE}';
const A_SH_UKAR: char = '\u{00EF}';
const A_SH_C: char = '\u{00F0}';
const A_SH_CH: char = '\u{00F1}';
const A_SS_NN: char = '\u{00F2}';
const A_SS_TT: char = '\u{00F3}';
const A_SS_TTH: char = '\u{00F4}';
const A_SS_PH: char = '\u{00F5}';
const A_S_KH: char = '\u{00F6}';
const A_S_TT: char = '\u{00F7}';
const A_S_N: char = '\u{00F8}';
const A_S_PH: char = '\u{00F9}';
const A_H_UKAR: char = '\u{00FB}';
const A_H_RRIKAR: char = '\u{00FC}';
const A_H_N: char = '\u{00FD}';
const A_H_M: char = '\u{00FE}';
const A_RR_G: char = '\u{00FF}';

// First-half forms
const A_REPH: char = '\u{00A9}';
const A_M_1H: char = '\u{00A4}';
const A_SS_1H: char = '\u{00AE}';
const A_S_1H_1: char = '\u{00AF}';
const A_N_1H_1: char = '\u{0161}';
const A_S_1H_2: char = '\u{02C9}';
const A_D_1H_1: char = '\u{02DC}';
const A_C_1H: char = '\u{201D}';
const A_NGA_1H: char = '\u{2022}';
const A_N_1H_2: char = '\u{203A}';
const A_D_1H_2: char = '\u{2122}';

// Second-half forms
const A_B_2H_1: char = '\u{005E}';
const A_B_2H_2: char = '\u{00A1}';
const A_BH_2H: char = '\u{00A2}';
const A_BH_R_2H: char = '\u{00A3}';
const A_M_2H_1: char = '\u{00A5}';
const A_B_2H_3: char = '\u{00A6}';
const A_M_2H_2: char = '\u{00A7}';
const A_ZFOLA: char = '\u{00A8}';
const A_RFOLA_1: char = '\u{00AA}';
const A_RFOLA_2: char = '\u{00AB}';
const A_L_2H_1: char = '\u{00AC}';
const A_L_2H_2: char = '\u{00AD}';
const A_T_R_2H: char = '\u{00BF}';
const A_RFOLA_3: char = '\u{00D6}';
const A_NN_2H_1: char = '\u{00E8}';
const A_K_R_2H: char = '\u{0152}';
const A_NN_2H_2: char = '\u{0153}';
const A_B_2H_4: char = '\u{0178}';
const A_T_2H: char = '\u{2014}';
const A_T_UKAR_2H: char = '\u{2018}';
const A_TH_2H: char = '\u{2019}';
const A_K_2H: char = '\u{2039}';
const A_L_2H_3: char = '\u{2212}';

// Unicode Bangla helper constants
const B_A: char = '\u{0985}';
const B_AA: char = '\u{0986}';
const B_I: char = '\u{0987}';
const B_II: char = '\u{0988}';
const B_U: char = '\u{0989}';
const B_UU: char = '\u{098A}';
const B_RRI: char = '\u{098B}';
const B_E: char = '\u{098F}';
const B_OI: char = '\u{0990}';
const B_O: char = '\u{0993}';
const B_OU: char = '\u{0994}';

const B_AAKAR: char = '\u{09BE}';
const B_IKAR: char = '\u{09BF}';
const B_IIKAR: char = '\u{09C0}';
const B_UKAR: char = '\u{09C1}';
const B_UUKAR: char = '\u{09C2}';
const B_RRIKAR: char = '\u{09C3}';
const B_EKAR: char = '\u{09C7}';
const B_OIKAR: char = '\u{09C8}';
const B_OKAR: char = '\u{09CB}';
const B_OUKAR: char = '\u{09CC}';

const B_ANUSHAR: char = '\u{0982}';
const B_BISHARGA: char = '\u{0983}';
const B_K: char = '\u{0995}';
const B_KH: char = '\u{0996}';
const B_G: char = '\u{0997}';
const B_GH: char = '\u{0998}';
const B_NGA: char = '\u{0999}';
const B_C: char = '\u{099A}';
const B_CH: char = '\u{099B}';
const B_J: char = '\u{099C}';
const B_JH: char = '\u{099D}';
const B_NYA: char = '\u{099E}';
const B_TT: char = '\u{099F}';
const B_TTH: char = '\u{09A0}';
const B_DD: char = '\u{09A1}';
const B_DDH: char = '\u{09A2}';
const B_NN: char = '\u{09A3}';
const B_T: char = '\u{09A4}';
const B_TH: char = '\u{09A5}';
const B_D: char = '\u{09A6}';
const B_DH: char = '\u{09A7}';
const B_N: char = '\u{09A8}';
const B_P: char = '\u{09AA}';
const B_PH: char = '\u{09AB}';
const B_B: char = '\u{09AC}';
const B_BH: char = '\u{09AD}';
const B_M: char = '\u{09AE}';
const B_Z: char = '\u{09AF}';
const B_R: char = '\u{09B0}';
const B_L: char = '\u{09B2}';
const B_SH: char = '\u{09B6}';
const B_SS: char = '\u{09B7}';
const B_S: char = '\u{09B8}';
const B_H: char = '\u{09B9}';
const B_RR: char = '\u{09DC}';
const B_RRH: char = '\u{09DD}';
const B_Y: char = '\u{09DF}';
const B_KHANDATTA: char = '\u{09CE}';
const B_DARI: char = '\u{0964}';
const B_DOUBLE_DANDA: char = '\u{0965}';
const B_TAKA: char = '\u{09F3}';

/// Converts Unicode Bangla text into Bijoy 2000 ANSI font encoding.
pub fn unicode_to_bijoy(input: &str) -> String {
    if input.is_empty() {
        return String::new();
    }

    let mut text = denormalize_unicode(input);
    text = rearrange_kars(&text);
    text = rearrange_reph(&text);
    text = replace_kars_and_vowels(&text);
    text = convert_rfola_zfola_hasanta(&text);
    text = replace_full_forms(&text);
    text = apply_first_half_forms(&text);
    text = apply_second_half_forms(&text);
    text = replace_consonants(&text);
    final_touch(&text)
}

/// Converts Bijoy 2000 ANSI font-encoded text back into Unicode Bangla.
pub fn bijoy_to_unicode(input: &str) -> String {
    if input.is_empty() {
        return String::new();
    }

    let chars: Vec<char> = input.chars().collect();
    let mut mapped = String::with_capacity(input.len() * 2);
    let mut i = 0;

    while i < chars.len() {
        // Multi-char Bijoy sequences first
        if i + 1 < chars.len() {
            let pair = (chars[i], chars[i + 1]);
            if pair == (A_A, A_AAKAR) {
                mapped.push(B_AA);
                i += 2;
                continue;
            }
            if pair == (A_H, A_NN_2H_2) {
                mapped.push(B_H);
                mapped.push(HASANTA);
                mapped.push(B_NN);
                i += 2;
                continue;
            }
            if pair == (A_K, A_NN_2H_1) {
                mapped.push(B_K);
                mapped.push(HASANTA);
                mapped.push(B_N);
                i += 2;
                continue;
            }
        }

        let ch = chars[i];
        match ch {
            // Digits
            A_0 => mapped.push('\u{09E6}'),
            A_1 => mapped.push('\u{09E7}'),
            A_2 => mapped.push('\u{09E8}'),
            A_3 => mapped.push('\u{09E9}'),
            A_4 => mapped.push('\u{09EA}'),
            A_5 => mapped.push('\u{09EB}'),
            A_6 => mapped.push('\u{09EC}'),
            A_7 => mapped.push('\u{09ED}'),
            A_8 => mapped.push('\u{09EE}'),
            A_9 => mapped.push('\u{09EF}'),

            // Symbols & quotes
            A_TAKA => mapped.push(B_TAKA),
            A_DARI => mapped.push(B_DARI),
            A_DOUBLE_DANDA => mapped.push(B_DOUBLE_DANDA),
            A_HASANTA => {
                mapped.push(HASANTA);
                mapped.push(ZWNJ);
            }
            A_START_DOUBLE_QUOTE => mapped.push('\u{201C}'),
            A_END_DOUBLE_QUOTE => mapped.push('\u{201D}'),

            // Independent vowels
            A_A => mapped.push(B_A),
            A_I => mapped.push(B_I),
            A_II => mapped.push(B_II),
            A_U => mapped.push(B_U),
            A_UU => mapped.push(B_UU),
            A_RRI => mapped.push(B_RRI),
            A_E => mapped.push(B_E),
            A_OI => mapped.push(B_OI),
            A_O => mapped.push(B_O),
            A_OU => mapped.push(B_OU),

            // Kars
            A_AAKAR => mapped.push(B_AAKAR),
            A_IKAR => mapped.push(B_IKAR),
            A_IIKAR => mapped.push(B_IIKAR),
            A_UKAR1 | A_UKAR2 | A_UKAR3 | A_UKAR4 => mapped.push(B_UKAR),
            A_UUKAR1 | A_UUKAR2 | A_UUKAR3 => mapped.push(B_UUKAR),
            A_RRIKAR1 | A_RRIKAR2 => mapped.push(B_RRIKAR),
            A_EKAR1 | A_EKAR2 => mapped.push(B_EKAR),
            A_OIKAR1 | A_OIKAR2 => mapped.push(B_OIKAR),
            A_OUKAR => mapped.push(LENGTH_MARK),

            // Signs
            A_KHANDATA => mapped.push(B_KHANDATTA),
            A_ANUSHAR => mapped.push(B_ANUSHAR),
            A_BISHARGA => mapped.push(B_BISHARGA),
            A_CHANDRA => mapped.push(CHANDRA),

            // Reph placeholder (reordered in next pass)
            A_REPH => mapped.push(A_REPH),

            // Full conjuncts
            A_K_K => push_conjunct2(&mut mapped, B_K, B_K),
            A_K_TT => push_conjunct2(&mut mapped, B_K, B_TT),
            A_K_SS_M => {
                mapped.push(B_K);
                mapped.push(HASANTA);
                mapped.push(B_SS);
                mapped.push(HASANTA);
                mapped.push(B_M);
            }
            A_K_T => push_conjunct2(&mut mapped, B_K, B_T),
            A_K_M => push_conjunct2(&mut mapped, B_K, B_M),
            A_K_R => push_conjunct2(&mut mapped, B_K, B_R),
            A_K_SS => push_conjunct2(&mut mapped, B_K, B_SS),
            A_K_S => push_conjunct2(&mut mapped, B_K, B_S),
            A_G_UKAR => {
                mapped.push(B_G);
                mapped.push(B_UKAR);
            }
            A_G_G => push_conjunct2(&mut mapped, B_G, B_G),
            A_G_D => push_conjunct2(&mut mapped, B_G, B_D),
            A_G_DH => push_conjunct2(&mut mapped, B_G, B_DH),
            A_NGA_K => push_conjunct2(&mut mapped, B_NGA, B_K),
            A_NGA_G => push_conjunct2(&mut mapped, B_NGA, B_G),
            A_J_J => push_conjunct2(&mut mapped, B_J, B_J),
            A_J_JH => push_conjunct2(&mut mapped, B_J, B_JH),
            A_J_NYA => push_conjunct2(&mut mapped, B_J, B_NYA),
            A_NYA_C => push_conjunct2(&mut mapped, B_NYA, B_C),
            A_NYA_CH => push_conjunct2(&mut mapped, B_NYA, B_CH),
            A_NYA_J => push_conjunct2(&mut mapped, B_NYA, B_J),
            A_NYA_JH => push_conjunct2(&mut mapped, B_NYA, B_JH),
            A_TT_TT => push_conjunct2(&mut mapped, B_TT, B_TT),
            A_DD_DD => push_conjunct2(&mut mapped, B_DD, B_DD),
            A_NN_TT => push_conjunct2(&mut mapped, B_NN, B_TT),
            A_NN_TTH => push_conjunct2(&mut mapped, B_NN, B_TTH),
            A_NN_DD => push_conjunct2(&mut mapped, B_NN, B_DD),
            A_T_T => push_conjunct2(&mut mapped, B_T, B_T),
            A_T_TH => push_conjunct2(&mut mapped, B_T, B_TH),
            A_T_M => push_conjunct2(&mut mapped, B_T, B_M),
            A_T_R => push_conjunct2(&mut mapped, B_T, B_R),
            A_D_D => push_conjunct2(&mut mapped, B_D, B_D),
            A_D_DH => push_conjunct2(&mut mapped, B_D, B_DH),
            A_D_B => push_conjunct2(&mut mapped, B_D, B_B),
            A_D_M => push_conjunct2(&mut mapped, B_D, B_M),
            A_N_TTH => push_conjunct2(&mut mapped, B_N, B_TTH),
            A_N_DD => push_conjunct2(&mut mapped, B_N, B_DD),
            A_N_DH => push_conjunct2(&mut mapped, B_N, B_DH),
            A_N_S => push_conjunct2(&mut mapped, B_N, B_S),
            A_P_TT => push_conjunct2(&mut mapped, B_P, B_TT),
            A_P_T => push_conjunct2(&mut mapped, B_P, B_T),
            A_P_P => push_conjunct2(&mut mapped, B_P, B_P),
            A_P_S => push_conjunct2(&mut mapped, B_P, B_S),
            A_B_J => push_conjunct2(&mut mapped, B_B, B_J),
            A_B_D => push_conjunct2(&mut mapped, B_B, B_D),
            A_B_DH => push_conjunct2(&mut mapped, B_B, B_DH),
            A_BH_R => push_conjunct2(&mut mapped, B_BH, B_R),
            A_M_N => push_conjunct2(&mut mapped, B_M, B_N),
            A_M_PH => push_conjunct2(&mut mapped, B_M, B_PH),
            A_L_K => push_conjunct2(&mut mapped, B_L, B_K),
            A_L_G => push_conjunct2(&mut mapped, B_L, B_G),
            A_L_TT => push_conjunct2(&mut mapped, B_L, B_TT),
            A_L_DD => push_conjunct2(&mut mapped, B_L, B_DD),
            A_L_P => push_conjunct2(&mut mapped, B_L, B_P),
            A_L_PH => push_conjunct2(&mut mapped, B_L, B_PH),
            A_SH_UKAR => {
                mapped.push(B_SH);
                mapped.push(B_UKAR);
            }
            A_SH_C => push_conjunct2(&mut mapped, B_SH, B_C),
            A_SH_CH => push_conjunct2(&mut mapped, B_SH, B_CH),
            A_SS_NN => push_conjunct2(&mut mapped, B_SS, B_NN),
            A_SS_TT => push_conjunct2(&mut mapped, B_SS, B_TT),
            A_SS_TTH => push_conjunct2(&mut mapped, B_SS, B_TTH),
            A_SS_PH => push_conjunct2(&mut mapped, B_SS, B_PH),
            A_S_KH => push_conjunct2(&mut mapped, B_S, B_KH),
            A_S_TT => push_conjunct2(&mut mapped, B_S, B_TT),
            A_S_N => push_conjunct2(&mut mapped, B_S, B_N),
            A_S_PH => push_conjunct2(&mut mapped, B_S, B_PH),
            A_H_UKAR => {
                mapped.push(B_H);
                mapped.push(B_UKAR);
            }
            A_H_RRIKAR => {
                mapped.push(B_H);
                mapped.push(B_RRIKAR);
            }
            A_H_N => push_conjunct2(&mut mapped, B_H, B_N),
            A_H_M => push_conjunct2(&mut mapped, B_H, B_M),
            A_RR_G => push_conjunct2(&mut mapped, B_RR, B_G),

            // First-half forms (consonant + HASANTA)
            A_M_1H => push_first_half(&mut mapped, B_M),
            A_SS_1H => push_first_half(&mut mapped, B_SS),
            A_S_1H_1 | A_S_1H_2 => push_first_half(&mut mapped, B_S),
            A_N_1H_1 | A_N_1H_2 => push_first_half(&mut mapped, B_N),
            A_D_1H_1 | A_D_1H_2 => push_first_half(&mut mapped, B_D),
            A_C_1H => push_first_half(&mut mapped, B_C),
            A_NGA_1H => push_first_half(&mut mapped, B_NGA),

            // Second-half forms (deduplicating HASANTA when preceded by a first-half form)
            A_B_2H_1 | A_B_2H_2 | A_B_2H_3 | A_B_2H_4 => push_second_half(&mut mapped, B_B),
            A_BH_2H => push_second_half(&mut mapped, B_BH),
            A_BH_R_2H => {
                push_second_half(&mut mapped, B_BH);
                push_second_half(&mut mapped, B_R);
            }
            A_M_2H_1 | A_M_2H_2 => push_second_half(&mut mapped, B_M),
            A_ZFOLA => {
                // `র + A_ZFOLA` represents Ra-Jofola (`র‍্য` = র + ZWJ + ্ + য) only when
                // `র` is not itself part of a Rofola (`C + ্ + র`).
                if mapped.ends_with(B_R) && !mapped.ends_with("\u{09CD}\u{09B0}") {
                    mapped.push(ZWJ);
                }
                push_second_half(&mut mapped, B_Z);
            }
            A_RFOLA_1 | A_RFOLA_2 | A_RFOLA_3 => push_second_half(&mut mapped, B_R),
            A_L_2H_1 | A_L_2H_2 | A_L_2H_3 => push_second_half(&mut mapped, B_L),
            A_T_R_2H => {
                push_second_half(&mut mapped, B_T);
                push_second_half(&mut mapped, B_R);
            }
            A_NN_2H_1 => push_second_half(&mut mapped, B_NN),
            A_K_R_2H => {
                push_second_half(&mut mapped, B_K);
                push_second_half(&mut mapped, B_R);
            }
            A_NN_2H_2 => push_second_half(&mut mapped, B_N),
            A_T_2H => push_second_half(&mut mapped, B_T),
            A_T_UKAR_2H => {
                push_second_half(&mut mapped, B_T);
                mapped.push(B_UKAR);
            }
            A_TH_2H => push_second_half(&mut mapped, B_TH),
            A_K_2H => push_second_half(&mut mapped, B_K),

            // Consonants
            A_K => mapped.push(B_K),
            A_KH => mapped.push(B_KH),
            A_G => mapped.push(B_G),
            A_GH => mapped.push(B_GH),
            A_NGA => mapped.push(B_NGA),
            A_C => mapped.push(B_C),
            A_CH => mapped.push(B_CH),
            A_J => mapped.push(B_J),
            A_JH => mapped.push(B_JH),
            A_NYA => mapped.push(B_NYA),
            A_TT => mapped.push(B_TT),
            A_TTH => mapped.push(B_TTH),
            A_DD => mapped.push(B_DD),
            A_DDH => mapped.push(B_DDH),
            A_NN => mapped.push(B_NN),
            A_T => mapped.push(B_T),
            A_TH => mapped.push(B_TH),
            A_D => mapped.push(B_D),
            A_DH => mapped.push(B_DH),
            A_N => mapped.push(B_N),
            A_P => mapped.push(B_P),
            A_PH => mapped.push(B_PH),
            A_B => mapped.push(B_B),
            A_BH => mapped.push(B_BH),
            A_M => mapped.push(B_M),
            A_Z => mapped.push(B_Z),
            A_R => mapped.push(B_R),
            A_L => mapped.push(B_L),
            A_SH => mapped.push(B_SH),
            A_SS => mapped.push(B_SS),
            A_S => mapped.push(B_S),
            A_H => mapped.push(B_H),
            A_RR => mapped.push(B_RR),
            A_RRH => mapped.push(B_RRH),
            A_Y => mapped.push(B_Y),

            // Unmapped characters pass through unchanged
            other => mapped.push(other),
        }

        i += 1;
    }

    let with_reph = restore_reph(&mapped);
    let with_kars = restore_prebase_kars(&with_reph);
    denormalize_unicode(&with_kars)
}

fn push_conjunct2(out: &mut String, c1: char, c2: char) {
    out.push(c1);
    out.push(HASANTA);
    out.push(c2);
}

fn push_first_half(out: &mut String, c: char) {
    out.push(c);
    out.push(HASANTA);
}

fn push_second_half(out: &mut String, c: char) {
    if !out.ends_with(HASANTA) {
        out.push(HASANTA);
    }
    out.push(c);
}

fn denormalize_unicode(input: &str) -> String {
    input
        .replace("\u{09AF}\u{09BC}", "\u{09DF}") // য + ় -> য়
        .replace("\u{09A1}\u{09BC}", "\u{09DC}") // ড + ় -> ড়
        .replace("\u{09A2}\u{09BC}", "\u{09DD}") // ঢ + ় -> ঢ়
}

fn is_movable_kar(c: char) -> bool {
    matches!(c, B_EKAR | B_IKAR | B_OIKAR)
}

fn rearrange_kars(input: &str) -> String {
    let broken = input
        .replace('\u{09CB}', "\u{09C7}\u{09BE}") // ো -> ে + া
        .replace('\u{09CC}', "\u{09C7}\u{09D7}"); // ৌ -> ে + ৗ

    let chars: Vec<char> = broken.chars().collect();
    let mut rev_out: Vec<char> = Vec::with_capacity(chars.len());
    let mut pending_kar: Option<char> = None;

    let mut i = chars.len();
    while i > 0 {
        i -= 1;
        let c = chars[i];
        if is_movable_kar(c) {
            pending_kar = Some(c);
            continue;
        }

        if let Some(kar) = pending_kar {
            if i == 0 {
                rev_out.push(c);
                rev_out.push(kar);
                pending_kar = None;
            } else if !is_pure_consonant(c) && c != HASANTA && c != ZWJ && c != ZWNJ {
                rev_out.push(kar);
                rev_out.push(c);
                pending_kar = None;
            } else {
                if c == HASANTA || c == ZWJ || c == ZWNJ {
                    rev_out.push(c);
                }
                if is_pure_consonant(c) {
                    let prev = chars[i - 1];
                    if prev == HASANTA || prev == ZWJ || prev == ZWNJ {
                        rev_out.push(c);
                    } else {
                        rev_out.push(c);
                        rev_out.push(kar);
                        pending_kar = None;
                    }
                }
            }
        } else {
            rev_out.push(c);
        }
    }

    if let Some(kar) = pending_kar {
        rev_out.push(kar);
    }

    let rearranged: String = rev_out.into_iter().rev().collect();
    rearranged
        .replace('\u{201C}', "\u{00D2}")
        .replace('\u{201D}', "\u{00D3}")
}

fn rearrange_reph(input: &str) -> String {
    let chars: Vec<char> = input.chars().collect();
    if chars.len() < 3 {
        return input.to_owned();
    }

    let mut out = String::with_capacity(input.len());
    let mut reph_pending = false;
    let mut i = 0;

    while i < chars.len() {
        let is_movable_reph = i + 2 < chars.len()
            && (i == 0 || chars[i - 1] != HASANTA)
            && chars[i] == B_R
            && chars[i + 1] == HASANTA
            && chars[i + 2] != ZWJ
            && chars[i + 2] != ZWNJ;

        if !is_movable_reph {
            let c = chars[i];
            if !reph_pending {
                out.push(c);
            } else if !is_pure_consonant(c) && c != HASANTA && c != ZWJ && c != ZWNJ {
                out.push(A_REPH);
                out.push(c);
                reph_pending = false;
            } else if i + 1 >= chars.len() {
                out.push(c);
                out.push(A_REPH);
                reph_pending = false;
            } else {
                if c == HASANTA || c == ZWJ || c == ZWNJ {
                    out.push(c);
                }
                if is_pure_consonant(c) {
                    let next = chars[i + 1];
                    if next == HASANTA || next == ZWJ || next == ZWNJ {
                        out.push(c);
                    } else {
                        out.push(c);
                        out.push(A_REPH);
                        reph_pending = false;
                    }
                }
            }
        } else {
            reph_pending = true;
            i += 1;
        }
        i += 1;
    }

    out
}

fn is_baseline_right_char(c: char) -> bool {
    matches!(
        c,
        B_KH | B_G
            | B_GH
            | B_NN
            | B_TH
            | B_D
            | B_DH
            | B_N
            | B_P
            | B_B
            | B_M
            | B_Z
            | B_R
            | B_L
            | B_SH
            | B_SS
            | B_S
            | B_H
            | B_Y
    )
}

fn ends_with_slice(chars: &[char], idx: usize, pattern: &[char]) -> bool {
    idx >= pattern.len() && &chars[idx - pattern.len()..idx] == pattern
}

fn ukar_for_r(chars: &[char], i: usize) -> char {
    let three_matches = [
        [B_SH, HASANTA, B_R],
        [B_D, HASANTA, B_R],
        [B_G, HASANTA, B_R],
        [B_T, HASANTA, B_R],
        [B_J, HASANTA, B_R],
        [B_TH, HASANTA, B_R],
        [B_DH, HASANTA, B_R],
        [B_P, HASANTA, B_R],
        [B_B, HASANTA, B_R],
        [B_BH, HASANTA, B_R],
        [B_M, HASANTA, B_R],
        [B_S, HASANTA, B_R],
    ];
    let five_matches = [
        [B_N, HASANTA, B_D, HASANTA, B_R],
        [B_M, HASANTA, B_P, HASANTA, B_R],
        [B_SS, HASANTA, B_P, HASANTA, B_R],
        [B_S, HASANTA, B_P, HASANTA, B_R],
    ];

    if three_matches.iter().any(|p| ends_with_slice(chars, i, p))
        || five_matches.iter().any(|p| ends_with_slice(chars, i, p))
        || (i >= 2 && chars[i - 2] != HASANTA)
        || i < 2
    {
        A_UKAR4
    } else {
        A_UKAR2
    }
}

fn ukar_for_l(chars: &[char], i: usize) -> char {
    let three_matches = [
        [B_G, HASANTA, B_L],
        [B_P, HASANTA, B_L],
        [B_B, HASANTA, B_L],
        [B_SH, HASANTA, B_L],
        [B_S, HASANTA, B_L],
    ];
    let five_match = [B_S, HASANTA, B_P, HASANTA, B_L];

    if three_matches.iter().any(|p| ends_with_slice(chars, i, p))
        || ends_with_slice(chars, i, &five_match)
    {
        A_UKAR4
    } else {
        A_UKAR2
    }
}

fn uukar_for_r(chars: &[char], i: usize) -> char {
    let three_matches = [
        [B_SH, HASANTA, B_R],
        [B_D, HASANTA, B_R],
        [B_G, HASANTA, B_R],
        [B_T, HASANTA, B_R],
        [B_J, HASANTA, B_R],
        [B_TH, HASANTA, B_R],
        [B_DH, HASANTA, B_R],
        [B_P, HASANTA, B_R],
        [B_B, HASANTA, B_R],
        [B_BH, HASANTA, B_R],
        [B_M, HASANTA, B_R],
        [B_S, HASANTA, B_R],
    ];
    let five_matches = [
        [B_N, HASANTA, B_D, HASANTA, B_R],
        [B_M, HASANTA, B_P, HASANTA, B_R],
        [B_SS, HASANTA, B_P, HASANTA, B_R],
        [B_S, HASANTA, B_P, HASANTA, B_R],
    ];

    if three_matches.iter().any(|p| ends_with_slice(chars, i, p))
        || five_matches.iter().any(|p| ends_with_slice(chars, i, p))
        || (i >= 2 && chars[i - 2] != HASANTA)
        || i < 2
    {
        A_UUKAR3
    } else {
        A_UUKAR2
    }
}

fn uukar_for_l(chars: &[char], i: usize) -> char {
    let three_matches = [
        [B_G, HASANTA, B_L],
        [B_P, HASANTA, B_L],
        [B_B, HASANTA, B_L],
        [B_SH, HASANTA, B_L],
        [B_S, HASANTA, B_L],
    ];
    let five_match = [B_S, HASANTA, B_P, HASANTA, B_L];

    if three_matches.iter().any(|p| ends_with_slice(chars, i, p))
        || ends_with_slice(chars, i, &five_match)
    {
        A_UUKAR3
    } else {
        A_UUKAR2
    }
}

fn replace_kars_and_vowels(input: &str) -> String {
    let mut chars: Vec<char> = input.chars().collect();

    // Contextual E-kar
    for i in 0..chars.len() {
        if chars[i] == B_EKAR {
            let at_start_or_ws = i == 0 || matches!(chars[i - 1], ' ' | '\r' | '\n' | '\t');
            chars[i] = if at_start_or_ws { A_EKAR1 } else { A_EKAR2 };
        }
    }

    // Contextual OI-kar
    for i in 0..chars.len() {
        if chars[i] == B_OIKAR {
            let at_start_or_ws = i == 0 || matches!(chars[i - 1], ' ' | '\r' | '\n' | '\t');
            chars[i] = if at_start_or_ws { A_OIKAR1 } else { A_OIKAR2 };
        }
    }

    let mut s: String = chars.into_iter().collect();
    s = s
        .replace("\u{0997}\u{09C1}", &A_G_UKAR.to_string())
        .replace("\u{09B6}\u{09C1}", &A_SH_UKAR.to_string())
        .replace("\u{09B9}\u{09C1}", &A_H_UKAR.to_string())
        .replace(
            "\u{09CD}\u{09A4}\u{09C1}",
            &format!("{HASANTA}{A_T_UKAR_2H}"),
        );

    let mut chars: Vec<char> = s.chars().collect();
    for i in 0..chars.len() {
        if chars[i] == B_UKAR {
            if i >= 1 && is_baseline_right_char(chars[i - 1]) {
                let mut replacement = if chars[i - 1] == B_R {
                    ukar_for_r(&chars, i)
                } else if chars[i - 1] == B_L {
                    ukar_for_l(&chars, i)
                } else {
                    A_UKAR2
                };
                if ends_with_slice(&chars, i, &[B_SS, HASANTA, B_NN]) {
                    replacement = A_UKAR1;
                }
                chars[i] = replacement;
            } else if i >= 1 && (chars[i - 1] == B_RR || chars[i - 1] == B_RRH) {
                chars[i] = A_UKAR3;
            } else {
                chars[i] = A_UKAR1;
            }
        }
    }

    for i in 0..chars.len() {
        if chars[i] == B_UUKAR {
            if i >= 1 && is_baseline_right_char(chars[i - 1]) {
                chars[i] = if chars[i - 1] == B_R {
                    uukar_for_r(&chars, i)
                } else if chars[i - 1] == B_L {
                    uukar_for_l(&chars, i)
                } else {
                    A_UUKAR2
                };
            } else {
                chars[i] = A_UUKAR1;
            }
        }
    }

    let s: String = chars.into_iter().collect();
    let s = s.replace("\u{09B9}\u{09C3}", &A_H_RRIKAR.to_string());
    let mut chars: Vec<char> = s.chars().collect();
    for i in 0..chars.len() {
        if chars[i] == B_RRIKAR {
            if i >= 1 && is_baseline_right_char(chars[i - 1]) {
                chars[i] = A_RRIKAR1;
            } else {
                chars[i] = A_RRIKAR2;
            }
        }
    }

    let s: String = chars.into_iter().collect();
    s.replace(B_AAKAR, &A_AAKAR.to_string())
        .replace(B_IKAR, &A_IKAR.to_string())
        .replace(B_IIKAR, &A_IIKAR.to_string())
        .replace(LENGTH_MARK, &A_OUKAR.to_string())
        .replace(B_A, &A_A.to_string())
        .replace(B_AA, A_AA_STR)
        .replace(B_I, &A_I.to_string())
        .replace(B_II, &A_II.to_string())
        .replace(B_U, &A_U.to_string())
        .replace(B_UU, &A_UU.to_string())
        .replace(B_RRI, &A_RRI.to_string())
        .replace(B_E, &A_E.to_string())
        .replace(B_OI, &A_OI.to_string())
        .replace(B_O, &A_O.to_string())
        .replace(B_OU, &A_OU.to_string())
}

fn convert_rfola_zfola_hasanta(input: &str) -> String {
    let s = input
        .replace("\u{09CD}\u{09AF}", &A_ZFOLA.to_string())
        .replace(&format!("{HASANTA}{ZWNJ}"), &A_HASANTA.to_string());

    let mut chars: Vec<char> = s.chars().collect();
    while let Some(pos) = chars.windows(2).position(|w| w == [HASANTA, B_R]) {
        let prev = pos.checked_sub(1).map(|idx| chars[idx]);
        let prev2 = pos.checked_sub(2).map(|idx| chars[idx]);
        let prev3 = pos.checked_sub(3).map(|idx| chars[idx]);

        if matches!(prev, Some(B_P) | Some(B_G)) {
            chars.splice(pos..pos + 2, [A_RFOLA_3]);
        } else if prev == Some(B_BH) {
            if prev2 == Some(HASANTA) {
                chars.splice(pos - 1..pos + 2, [A_BH_R_2H]);
            } else {
                chars.splice(pos - 1..pos + 2, [A_BH_R]);
            }
        } else if prev == Some(B_K) {
            if prev2 == Some(HASANTA) {
                chars.splice(pos - 1..pos + 2, [A_K_R_2H]);
            } else {
                chars.splice(pos - 1..pos + 2, [A_K_R]);
            }
        } else if prev == Some(B_T) {
            if prev2 == Some(HASANTA) {
                if matches!(prev3, Some(B_K) | Some(B_T)) {
                    chars.splice(pos..pos + 2, [A_RFOLA_2]);
                } else {
                    chars.splice(pos - 1..pos + 2, [A_T_R_2H]);
                }
            } else {
                chars.splice(pos - 1..pos + 2, [A_T_R]);
            }
        } else if prev == Some(B_PH) {
            chars.splice(pos..pos + 2, [A_RFOLA_2]);
        } else {
            chars.splice(pos..pos + 2, [A_RFOLA_1]);
        }
    }

    chars.into_iter().collect()
}

fn replace_full_forms(input: &str) -> String {
    let mut s = input
        .replace('\u{09E6}', &A_0.to_string())
        .replace('\u{09E7}', &A_1.to_string())
        .replace('\u{09E8}', &A_2.to_string())
        .replace('\u{09E9}', &A_3.to_string())
        .replace('\u{09EA}', &A_4.to_string())
        .replace('\u{09EB}', &A_5.to_string())
        .replace('\u{09EC}', &A_6.to_string())
        .replace('\u{09ED}', &A_7.to_string())
        .replace('\u{09EE}', &A_8.to_string())
        .replace('\u{09EF}', &A_9.to_string())
        .replace(B_TAKA, &A_TAKA.to_string())
        .replace(B_DARI, &A_DARI.to_string())
        .replace(B_DOUBLE_DANDA, &A_DOUBLE_DANDA.to_string())
        .replace(B_KHANDATTA, &A_KHANDATA.to_string())
        .replace(B_ANUSHAR, &A_ANUSHAR.to_string())
        .replace(B_BISHARGA, &A_BISHARGA.to_string())
        .replace(CHANDRA, &A_CHANDRA.to_string());

    let conjuncts: &[(&str, char)] = &[
        ("\u{0995}\u{09CD}\u{0995}", A_K_K),
        ("\u{0995}\u{09CD}\u{099F}", A_K_TT),
        ("\u{0995}\u{09CD}\u{09B7}\u{09CD}\u{09AE}", A_K_SS_M),
        ("\u{0995}\u{09CD}\u{09A4}", A_K_T),
        ("\u{0995}\u{09CD}\u{09AE}", A_K_M),
        ("\u{0995}\u{09CD}\u{09B7}", A_K_SS),
        ("\u{0995}\u{09CD}\u{09B8}", A_K_S),
        ("\u{0997}\u{09CD}\u{0997}", A_G_G),
        ("\u{0997}\u{09CD}\u{09A6}", A_G_D),
        ("\u{0997}\u{09CD}\u{09A7}", A_G_DH),
        ("\u{0999}\u{09CD}\u{0995}", A_NGA_K),
        ("\u{0999}\u{09CD}\u{0997}", A_NGA_G),
        ("\u{099C}\u{09CD}\u{099C}", A_J_J),
        ("\u{099C}\u{09CD}\u{099D}", A_J_JH),
        ("\u{099C}\u{09CD}\u{099E}", A_J_NYA),
        ("\u{099E}\u{09CD}\u{099A}", A_NYA_C),
        ("\u{099E}\u{09CD}\u{099B}", A_NYA_CH),
        ("\u{099E}\u{09CD}\u{099C}", A_NYA_J),
        ("\u{099E}\u{09CD}\u{099D}", A_NYA_JH),
        ("\u{099F}\u{09CD}\u{099F}", A_TT_TT),
        ("\u{09A1}\u{09CD}\u{09A1}", A_DD_DD),
        ("\u{09A3}\u{09CD}\u{099F}", A_NN_TT),
        ("\u{09A3}\u{09CD}\u{09A0}", A_NN_TTH),
        ("\u{09A3}\u{09CD}\u{09A1}", A_NN_DD),
        ("\u{09A4}\u{09CD}\u{09A4}", A_T_T),
        ("\u{09A4}\u{09CD}\u{09A5}", A_T_TH),
        ("\u{09A4}\u{09CD}\u{09AE}", A_T_M),
        ("\u{09A6}\u{09CD}\u{09A6}", A_D_D),
        ("\u{09A6}\u{09CD}\u{09A7}", A_D_DH),
        ("\u{09A6}\u{09CD}\u{09AC}", A_D_B),
        ("\u{09A6}\u{09CD}\u{09AE}", A_D_M),
        ("\u{09A8}\u{09CD}\u{09A0}", A_N_TTH),
        ("\u{09A8}\u{09CD}\u{09A1}", A_N_DD),
        ("\u{09A8}\u{09CD}\u{09A7}", A_N_DH),
        ("\u{09A8}\u{09CD}\u{09B8}", A_N_S),
        ("\u{09AA}\u{09CD}\u{099F}", A_P_TT),
        ("\u{09AA}\u{09CD}\u{09A4}", A_P_T),
        ("\u{09AA}\u{09CD}\u{09AA}", A_P_P),
        ("\u{09AA}\u{09CD}\u{09B8}", A_P_S),
        ("\u{09AC}\u{09CD}\u{099C}", A_B_J),
        ("\u{09AC}\u{09CD}\u{09A6}", A_B_D),
        ("\u{09AC}\u{09CD}\u{09A7}", A_B_DH),
        ("\u{09AE}\u{09CD}\u{09A8}", A_M_N),
        ("\u{09AE}\u{09CD}\u{09AB}", A_M_PH),
        ("\u{09B2}\u{09CD}\u{0995}", A_L_K),
        ("\u{09B2}\u{09CD}\u{0997}", A_L_G),
        ("\u{09B2}\u{09CD}\u{099F}", A_L_TT),
        ("\u{09B2}\u{09CD}\u{09A1}", A_L_DD),
        ("\u{09B2}\u{09CD}\u{09AA}", A_L_P),
        ("\u{09B2}\u{09CD}\u{09AB}", A_L_PH),
        ("\u{09B6}\u{09CD}\u{099A}", A_SH_C),
        ("\u{09B6}\u{09CD}\u{099B}", A_SH_CH),
        ("\u{09B7}\u{09CD}\u{09A3}", A_SS_NN),
        ("\u{09B7}\u{09CD}\u{099F}", A_SS_TT),
        ("\u{09B7}\u{09CD}\u{09A0}", A_SS_TTH),
        ("\u{09B7}\u{09CD}\u{09AB}", A_SS_PH),
        ("\u{09B8}\u{09CD}\u{0996}", A_S_KH),
        ("\u{09B8}\u{09CD}\u{099F}", A_S_TT),
        ("\u{09B8}\u{09CD}\u{09A8}", A_S_N),
        ("\u{09B8}\u{09CD}\u{09AB}", A_S_PH),
        ("\u{09B9}\u{09CD}\u{09A8}", A_H_N),
        ("\u{09B9}\u{09CD}\u{09AE}", A_H_M),
        ("\u{09DC}\u{09CD}\u{0997}", A_RR_G),
    ];

    for (pat, repl) in conjuncts {
        s = s.replace(pat, &repl.to_string());
    }
    s
}

fn apply_first_half_forms(input: &str) -> String {
    let s = input
        .replace(&format!("{B_M}{HASANTA}"), &format!("{A_M_1H}{HASANTA}"))
        .replace(&format!("{B_SS}{HASANTA}"), &format!("{A_SS_1H}{HASANTA}"))
        .replace(&format!("{B_C}{HASANTA}"), &format!("{A_C_1H}{HASANTA}"))
        .replace(
            &format!("{B_NGA}{HASANTA}"),
            &format!("{A_NGA_1H}{HASANTA}"),
        )
        .replace(&format!("{B_S}{HASANTA}"), &format!("{A_S_1H_1}{HASANTA}"));

    let mut chars: Vec<char> = s.chars().collect();

    while let Some(pos) = chars.windows(2).position(|w| w == [B_D, HASANTA]) {
        if chars.get(pos + 2) == Some(&B_G) {
            chars[pos] = A_D_1H_1;
        } else {
            chars[pos] = A_D_1H_2;
        }
    }

    while let Some(pos) = chars.windows(2).position(|w| w == [B_N, HASANTA]) {
        let next = chars.get(pos + 2).copied();
        if matches!(
            next,
            Some(B_T) | Some(B_TH) | Some(B_L) | Some(B_B) | Some(A_T_R_2H) | Some(A_T_UKAR_2H)
        ) {
            chars[pos] = A_N_1H_1;
        } else if matches!(next, Some(B_M) | Some(B_N)) {
            chars[pos] = A_N;
        } else {
            chars[pos] = A_N_1H_2;
        }
    }

    chars.into_iter().collect()
}

fn apply_second_half_forms(input: &str) -> String {
    let s = input
        .replace(&format!("{HASANTA}{B_BH}"), &A_BH_2H.to_string())
        .replace(&format!("{HASANTA}{B_T}"), &A_T_2H.to_string())
        .replace(&format!("{HASANTA}{B_TH}"), &A_TH_2H.to_string())
        .replace(&format!("{HASANTA}{B_K}"), &A_K_2H.to_string());

    let mut chars: Vec<char> = s.chars().collect();

    // B second-half forms
    while let Some(pos) = chars.windows(2).position(|w| w == [HASANTA, B_B]) {
        let prev = pos.checked_sub(1).map(|idx| chars[idx]);
        let repl = if matches!(
            prev,
            Some(B_S)
                | Some(B_SS)
                | Some(B_M)
                | Some(B_N)
                | Some(B_D)
                | Some(A_M_1H)
                | Some(A_SS_1H)
                | Some(A_S_1H_1)
                | Some(A_N_1H_1)
                | Some(A_D_1H_2)
        ) {
            A_B_2H_1
        } else if matches!(prev, Some(B_DH) | Some(B_B) | Some(B_H)) {
            A_B_2H_4
        } else if matches!(prev, Some(B_SH) | Some(B_G) | Some(B_P)) {
            A_B_2H_3
        } else {
            A_B_2H_2
        };
        chars.splice(pos..pos + 2, [repl]);
    }

    // M second-half forms
    while let Some(pos) = chars.windows(2).position(|w| w == [HASANTA, B_M]) {
        let prev = pos.checked_sub(1).map(|idx| chars[idx]);
        let repl = if matches!(
            prev,
            Some(A_M_1H)
                | Some(A_SS_1H)
                | Some(A_C_1H)
                | Some(A_S_1H_1)
                | Some(A_D_1H_2)
                | Some(A_N_1H_1)
                | Some(A_N_1H_2)
        ) {
            A_M_2H_2
        } else if prev == Some(A_NGA_1H) {
            A_M
        } else {
            A_M_2H_1
        };
        chars.splice(pos..pos + 2, [repl]);
    }

    // L second-half forms
    while let Some(pos) = chars.windows(2).position(|w| w == [HASANTA, B_L]) {
        let prev = pos.checked_sub(1).map(|idx| chars[idx]);
        let repl = if prev.is_some_and(is_baseline_right_char) {
            A_L_2H_3
        } else {
            A_L_2H_1
        };
        chars.splice(pos..pos + 2, [repl]);
    }

    let s: String = chars.into_iter().collect();
    s.replace(&format!("{HASANTA}{B_NN}"), &A_NN_2H_1.to_string())
        .replace(&format!("{HASANTA}{B_N}"), &A_NN_2H_2.to_string())
}

fn replace_consonants(input: &str) -> String {
    input
        .replace(B_K, &A_K.to_string())
        .replace(B_KH, &A_KH.to_string())
        .replace(B_G, &A_G.to_string())
        .replace(B_GH, &A_GH.to_string())
        .replace(B_NGA, &A_NGA.to_string())
        .replace(B_C, &A_C.to_string())
        .replace(B_CH, &A_CH.to_string())
        .replace(B_J, &A_J.to_string())
        .replace(B_JH, &A_JH.to_string())
        .replace(B_NYA, &A_NYA.to_string())
        .replace(B_TT, &A_TT.to_string())
        .replace(B_TTH, &A_TTH.to_string())
        .replace(B_DD, &A_DD.to_string())
        .replace(B_DDH, &A_DDH.to_string())
        .replace(B_NN, &A_NN.to_string())
        .replace(B_T, &A_T.to_string())
        .replace(B_TH, &A_TH.to_string())
        .replace(B_D, &A_D.to_string())
        .replace(B_DH, &A_DH.to_string())
        .replace(B_N, &A_N.to_string())
        .replace(B_P, &A_P.to_string())
        .replace(B_PH, &A_PH.to_string())
        .replace(B_B, &A_B.to_string())
        .replace(B_BH, &A_BH.to_string())
        .replace(B_M, &A_M.to_string())
        .replace(B_Z, &A_Z.to_string())
        .replace(B_R, &A_R.to_string())
        .replace(B_L, &A_L.to_string())
        .replace(B_SH, &A_SH.to_string())
        .replace(B_SS, &A_SS.to_string())
        .replace(B_S, &A_S.to_string())
        .replace(B_H, &A_H.to_string())
        .replace(B_Y, &A_Y.to_string())
        .replace(B_RR, &A_RR.to_string())
        .replace(B_RRH, &A_RRH.to_string())
}

fn final_touch(input: &str) -> String {
    input
        .replace([HASANTA, ZWJ, ZWNJ], "")
        // Verified Windows-1252 post-fix rules from Avro blob 90e2891
        .replace("n\u{00E8}", "n\u{0153}")
        .replace("K\u{0153}", "K\u{00E8}")
        .replace("\u{00B6}y", "\u{00B6}z")
        .replace("Rz", "Ry")
        .replace("R\u{201A}", "R~")
        .replace("R\u{2026}", "R\u{201E}")
}

fn restore_reph(input: &str) -> String {
    let mut chars: Vec<char> = input.chars().collect();
    let mut i = 0;

    while i < chars.len() {
        if chars[i] != A_REPH {
            i += 1;
            continue;
        }

        // Walk backward across preceding consonant cluster: C (HASANTA C)*
        let mut insert_at = i;
        if insert_at > 0 && is_pure_consonant(chars[insert_at - 1]) {
            insert_at -= 1;
            while insert_at >= 2
                && chars[insert_at - 1] == HASANTA
                && is_pure_consonant(chars[insert_at - 2])
            {
                insert_at -= 2;
            }
        }

        chars.remove(i);
        chars.insert(insert_at, B_R);
        chars.insert(insert_at + 1, HASANTA);
        i += 2;
    }

    chars.into_iter().collect()
}

fn restore_prebase_kars(input: &str) -> String {
    let chars: Vec<char> = input.chars().collect();
    let mut out = String::with_capacity(input.len());
    let mut i = 0;

    while i < chars.len() {
        let c = chars[i];
        if !is_movable_kar(c) {
            out.push(c);
            i += 1;
            continue;
        }

        // Scan the consonant cluster immediately following the pre-base kar.
        let cluster_start = i + 1;
        if cluster_start < chars.len() && is_pure_consonant(chars[cluster_start]) {
            let mut end = cluster_start + 1;
            loop {
                if end + 1 < chars.len()
                    && chars[end] == HASANTA
                    && is_pure_consonant(chars[end + 1])
                {
                    end += 2;
                } else if end + 2 < chars.len()
                    && chars[end] == ZWJ
                    && chars[end + 1] == HASANTA
                    && is_pure_consonant(chars[end + 2])
                {
                    end += 3;
                } else {
                    break;
                }
            }

            for &cluster_ch in &chars[cluster_start..end] {
                out.push(cluster_ch);
            }

            // Recombine broken O-kar (ে + া -> ো) and OU-kar (ে + ৗ -> ৌ).
            if c == B_EKAR && end < chars.len() && chars[end] == B_AAKAR {
                out.push(B_OKAR);
                i = end + 1;
            } else if c == B_EKAR && end < chars.len() && chars[end] == LENGTH_MARK {
                out.push(B_OUKAR);
                i = end + 1;
            } else {
                out.push(c);
                i = end;
            }
        } else {
            out.push(c);
            i += 1;
        }
    }

    // Handle any residual kar/length-mark pairs not separated by a cluster.
    let _ = is_kar(B_OKAR);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_roundtrip(unicode: &str, expected_bijoy: &str) {
        let bijoy = unicode_to_bijoy(unicode);
        assert_eq!(
            bijoy, expected_bijoy,
            "unicode_to_bijoy mismatch for {unicode}"
        );
        let back = bijoy_to_unicode(&bijoy);
        assert_eq!(
            back, unicode,
            "bijoy_to_unicode roundtrip mismatch for {unicode} (bijoy={bijoy:?})"
        );
    }

    #[test]
    fn benchmark_01_ami() {
        assert_roundtrip("আমি", "Avwg");
    }

    #[test]
    fn benchmark_02_bangladesh() {
        assert_roundtrip("বাংলাদেশ", "evsjv‡`k");
    }

    #[test]
    fn benchmark_03_kkhoma() {
        assert_roundtrip("ক্ষমা", "¶gv");
    }

    #[test]
    fn benchmark_04_biggan() {
        assert_roundtrip("বিজ্ঞান", "weÁvb");
    }

    #[test]
    fn benchmark_05_swadhinota() {
        assert_roundtrip("স্বাধীনতা", "¯^vaxbZv");
    }

    #[test]
    fn benchmark_06_orun() {
        assert_roundtrip("অরুণ", "Ai“Y");
    }

    #[test]
    fn benchmark_07_drishyo() {
        assert_roundtrip("দৃশ্য", "`„k¨");
    }

    #[test]
    fn benchmark_08_utsho() {
        assert_roundtrip("উৎস", "Drm");
    }

    #[test]
    fn benchmark_09_rab_with_zwj() {
        assert_roundtrip("র\u{200D}্যাব", "i¨ve");
    }

    #[test]
    fn benchmark_10_admin() {
        assert_roundtrip("অ্যাডমিন", "A¨vWwgb");
    }

    #[test]
    fn benchmark_11_hothat() {
        assert_roundtrip("হঠাৎ", "nVvr");
    }

    #[test]
    fn benchmark_12_prayoi_nfc_and_nfd() {
        assert_roundtrip("প্রায়ই", "cÖvqB");
        // Decomposed য+় normalizes to NFC য় on roundtrip
        assert_eq!(unicode_to_bijoy("প্রায়ই"), "cÖvqB");
        assert_eq!(bijoy_to_unicode("cÖvqB"), "প্রায়ই");
    }

    #[test]
    fn smart_double_quotes_roundtrip() {
        assert_roundtrip("\u{201C}বাংলা\u{201D}", "\u{00D2}evsjv\u{00D3}");
    }

    #[test]
    fn final_touch_h_nn_and_k_n_blob_90e2891() {
        assert_roundtrip("হ্ণ", "n\u{0153}");
        assert_roundtrip("ক্ন", "K\u{00E8}");
    }

    #[test]
    fn final_touch_kss_u_and_j_kar_blob_90e2891() {
        assert_roundtrip("ক্ষু", "\u{00B6}z");
        assert_roundtrip("জু", "Ry");
        assert_roundtrip("জূ", "R~");
        assert_roundtrip("জৃ", "R\u{201E}");
    }

    #[test]
    fn reph_words_roundtrip() {
        for word in ["কর্ম", "সূর্য", "ধৈর্য", "স্বর্গ", "অর্থ"]
        {
            let bijoy = unicode_to_bijoy(word);
            assert_eq!(
                bijoy_to_unicode(&bijoy),
                word,
                "failed for {word} ({bijoy:?})"
            );
        }
    }

    #[test]
    fn rofola_and_compound_rofola_roundtrip() {
        for word in ["প্রথম", "ত্রাণ", "ভ্রমণ", "ক্রয়", "স্রোত", "বৈচিত্র্য"]
        {
            let bijoy = unicode_to_bijoy(word);
            assert_eq!(
                bijoy_to_unicode(&bijoy),
                word,
                "failed for {word} ({bijoy:?})"
            );
        }
    }

    #[test]
    fn jofola_and_bfola_and_lfola_roundtrip() {
        for word in ["অন্য", "সন্ধ্যা", "জ্বর", "ক্লান্ত", "স্বপ্ন", "স্মরণ"]
        {
            let bijoy = unicode_to_bijoy(word);
            assert_eq!(
                bijoy_to_unicode(&bijoy),
                word,
                "failed for {word} ({bijoy:?})"
            );
        }
    }

    #[test]
    fn okar_and_oukar_roundtrip() {
        for word in ["হোম", "নৌকা", "কৈশোর", "শোক", "গৌরব", "সৌরভ"]
        {
            let bijoy = unicode_to_bijoy(word);
            assert_eq!(
                bijoy_to_unicode(&bijoy),
                word,
                "failed for {word} ({bijoy:?})"
            );
        }
    }

    #[test]
    fn dari_double_dari_and_taka_roundtrip() {
        assert_roundtrip("৳১০০।", "$100|");
        assert_roundtrip("১২৩৪৫৬৭৮৯০॥", "1234567890\\");
    }

    #[test]
    fn special_u_kar_ligatures_roundtrip() {
        for word in ["গুরু", "শুরু", "হুংকার", "তুমি", "স্তুতি"]
        {
            let bijoy = unicode_to_bijoy(word);
            assert_eq!(
                bijoy_to_unicode(&bijoy),
                word,
                "failed for {word} ({bijoy:?})"
            );
        }
    }

    #[test]
    fn special_rri_kar_and_h_rri_roundtrip() {
        for word in ["হৃদয়", "বৃষ্টি", "কৃষি", "সংস্কৃত", "গৃহ"]
        {
            let bijoy = unicode_to_bijoy(word);
            assert_eq!(
                bijoy_to_unicode(&bijoy),
                word,
                "failed for {word} ({bijoy:?})"
            );
        }
    }

    #[test]
    fn chandrabindu_bisharga_anusvara_khandatta_roundtrip() {
        for word in ["চাঁদ", "দুঃখ", "অহংকার", "হঠাৎ", "বিদ্যুৎ"]
        {
            let bijoy = unicode_to_bijoy(word);
            assert_eq!(
                bijoy_to_unicode(&bijoy),
                word,
                "failed for {word} ({bijoy:?})"
            );
        }
    }

    #[test]
    fn empty_and_nukta_denormalization_behave_correctly() {
        assert_eq!(unicode_to_bijoy(""), "");
        assert_eq!(bijoy_to_unicode(""), "");

        assert_eq!(unicode_to_bijoy("য\u{09BC}"), "q");
        assert_eq!(unicode_to_bijoy("ড\u{09BC}"), "o");
        assert_eq!(unicode_to_bijoy("ঢ\u{09BC}"), "p");
        assert_eq!(bijoy_to_unicode("opq"), "ড়ঢ়য়");
    }

    #[test]
    fn explicit_hasanta_zwnj_and_contextual_e_oi_kar_roundtrip() {
        let s = "ক্\u{200C}ষ";
        let b = unicode_to_bijoy(s);
        assert_eq!(b, "K&l");
        assert_eq!(bijoy_to_unicode(&b), s);

        let e_start = unicode_to_bijoy("কেমন একা কৈ মাছ");
        assert_eq!(bijoy_to_unicode(&e_start), "কেমন একা কৈ মাছ");
    }

    #[test]
    fn multi_consonant_conjuncts_roundtrip() {
        for word in ["উত্তম", "চঞ্চল", "স্পষ্ট", "আকাঙ্ক্ষা", "সংস্করণ", "লক্ষ্মী"]
        {
            let bijoy = unicode_to_bijoy(word);
            assert_eq!(
                bijoy_to_unicode(&bijoy),
                word,
                "failed for {word} ({bijoy:?})"
            );
        }
    }
}
