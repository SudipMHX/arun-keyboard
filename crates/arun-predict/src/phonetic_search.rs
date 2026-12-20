//! Avro-compatible phonetic regex builder, partitioned search, suffix attachment,
//! and Levenshtein candidate ranking (`uRegExPhoneticSearch` + `uSimilarSort`).

use std::collections::{BTreeSet, HashMap};
use std::sync::{Arc, OnceLock};

use arun_core::{is_kar, is_vowel, ANUSVARA, KHANDATTA, ZWJ, ZWNJ};
use arun_phonetic::PhoneticSuggestionProvider;
use regex::{Regex, RegexBuilder};

use crate::dictionary::{WordBucket, WordDictionary};

const INJECT_FOLA: &str = "(?:\u{09CD}[\u{09AF}\u{09AC}\u{09AE}])?";
const INJECT_HASANTA: &str = "(?:\u{09CD})?";
const INJECT_CHANDRA_BISHARGA: &str = "(?:[\u{0983}\u{0981}])?";

#[derive(Debug)]
struct RegexPatterns {
    single: [String; 26],
    r_o_first: String,
    multi: HashMap<&'static str, String>,
}

static PHONETIC_PATTERNS: OnceLock<RegexPatterns> = OnceLock::new();

fn patterns() -> &'static RegexPatterns {
    PHONETIC_PATTERNS.get_or_init(build_pattern_table)
}

fn build_pattern_table() -> RegexPatterns {
    let h = "\u{09CD}";
    let zwj = "\u{200D}";
    let zwnj = "\u{200C}";

    let r_a = format!(
        "(?:[\u{0985}\u{098F}]{h}\u{09AF}\u{09BE}?|[\u{0986}\u{098F}]|[{zwj}{zwnj}]?(?:{h}\u{09AF})?\u{09BE}|\u{09DF}\u{09BE})"
    );
    let r_b = "(\u{09AC})".to_owned();
    let r_c = "[\u{099A}\u{099B}]".to_owned();
    let r_d = "[\u{09A6}\u{09A1}]".to_owned();
    let r_e = format!(
        "(?:\u{098F}{h}\u{09AF}\u{09BE}?|[\u{098F}\u{09C7}]|[{zwj}{zwnj}]?(?:{h}\u{09AF})\u{09BE}|\u{09DF}\u{09C7})"
    );
    let r_f = "\u{09AB}".to_owned();
    let r_g = format!("(?:\u{0997}|\u{099C}{h}\u{099E})");
    let r_h = format!("(?:\u{09B9}|\u{0983}|\u{09B9}{h}{zwnj}?)");
    let r_i = "(?:[\u{0987}\u{0988}\u{09BF}\u{09C0}]|\u{09DF}[\u{09BF}\u{09C0}])".to_owned();
    let r_j = "(?:[\u{099C}\u{09AF}]|\u{099C}\u{09BC})".to_owned();
    let r_k = "\u{0995}".to_owned();
    let r_l = "\u{09B2}".to_owned();
    let r_m = "\u{09AE}".to_owned();
    let r_n = "[\u{09A8}\u{09A3}\u{0981}\u{0999}\u{099E}\u{0982}]".to_owned();
    let r_o_first = format!("(?:[\u{0993}\u{09CB}\u{0985}]|\u{0985}{h}\u{09AF}|\u{09DF}\u{09CB}?)");
    let r_o = format!("{r_o_first}?");
    let r_p = "\u{09AA}".to_owned();
    let r_q = "\u{0995}".to_owned();
    let r_r = format!("(?:[\u{09B0}\u{09DC}\u{09DD}]|\u{09B9}{h}\u{09B0})");
    let r_s = "[\u{09B8}\u{09B6}\u{09B7}]".to_owned();
    let r_t = "[\u{09A4}\u{099F}\u{09CE}]".to_owned();
    let r_u = "(?:[\u{0989}\u{098A}\u{09C1}\u{09C2}]|\u{09DF}[\u{09C1}\u{09C2}])".to_owned();
    let r_v = "\u{09AD}".to_owned();
    let r_w = format!("(?:\u{0993}|\u{0993}\u{09DF}|{h}\u{09AC})");
    let r_x = format!("(?:\u{0995}{h}\u{09B8}|\u{09B7})");
    let r_y = format!("(?:\u{09DF}|\u{0987}\u{09DF}|[{zwj}{zwnj}]?{h}\u{09AF})");
    let r_z = format!("(?:\u{099C}|\u{09AF}|\u{099C}\u{09BC}|[{zwj}{zwnj}]?{h}\u{09AF})");

    // 2-character combinations
    let r_ai = format!("(?:\u{0990}|\u{09C8}|{r_a}{r_i})");
    // Fixed missing alternation '|' between ৌ and r_a+r_u from Phonetic_RegExp_Constants.pas
    let r_au = format!("(?:\u{0994}|\u{09CC}|{r_a}{r_u})");
    let r_az = format!("(?:{r_a}(?:{r_z})?)");
    let r_aa = format!("(?:\u{0986}|\u{09DF}\u{09BE}|\u{09BE}|{r_a}(?:{r_a})?)");

    let r_bh = format!("(?:\u{09AD}|{r_b}{h}?{r_h})");
    let r_bb = format!("(?:{r_b}{h}?(?:{r_b})?)");
    let r_bv = format!("(?:(?:{r_b})?{h}?{r_v})");
    let r_bd = format!("(?:{r_b}{h}?{r_d})");

    let r_ch = format!("(?:\u{099A}|\u{099B}|{r_c}{h}?{r_h})");
    let r_ck = format!("(?:\u{0995}|{r_c}{h}?{r_k})");
    let r_cc = format!("(?:{r_c}{h}?(?:{r_c})?)");
    let r_cn = format!("(?:{r_c}{h}?{r_n})");

    let r_db = format!("(?:{r_d}{h}?{r_b})");
    let r_dd = format!("(?:{r_d}{h}?(?:{r_d})?)");
    let r_dg = format!("(?:{r_d}{h}?{r_g})");
    let r_dh = format!("(?:\u{09A7}|\u{09A2}|{r_d}{h}?{r_h})");

    let r_ey = format!(
        "(?:\u{098F}|\u{0987}|\u{09C7}|\u{09C7}\u{0987}|\u{098F}\u{0987}|\u{0988}|\u{09C0}|{r_e}{r_y})"
    );
    let r_ee =
        format!("(?:\u{0987}|\u{0988}|\u{09BF}|\u{09C0}|\u{09DF}\u{09C7}\u{0987}|{r_e}{r_e})");
    let r_ff = format!("(?:{r_f}{h}?(?:{r_f})?)");
    let r_gh = format!("(?:\u{0998}|{r_g}{h}?{r_h})");
    let r_gg = format!("(?:\u{099C}{h}\u{099E}|{r_g}{h}?(?:{r_g})?)");

    let r_hl = format!("(?:{r_h}{h}?{r_l})");
    let r_hh = format!("(?:{r_h}{h}?{r_h})");
    let r_hm = format!("(?:{r_h}{h}?{r_m})");
    let r_hn = format!("(?:{r_h}{h}?{r_n})");

    let r_ia = format!("(?:\u{099E}\u{09BE}|{r_i}{r_a})");
    let r_jj = format!("(?:\u{09B9}{h}\u{09AF}|{r_j}{h}?(?:{r_j})?)");
    let r_jh = format!("(?:\u{099D}|{r_j}{h}?{r_h})");

    let r_kh = format!("(?:\u{0996}|\u{0995}{h}\u{09B7}|{r_k}{h}?{r_h})");
    let r_kk = format!("(?:{r_k}{h}?(?:{r_k})?)");
    let r_ks = format!("(?:{r_k}{h}?{r_s})");
    let r_kx = format!("(?:\u{0995}{h}\u{09B7}|{r_k}{h}?{r_x})");

    let r_ll = format!("(?:\u{09B9}{h}\u{09B2}|(?:{r_l})?{h}?{r_l}|{r_l}{h}?{r_l})");
    let r_lk = format!("(?:{r_l}{h}?{r_k})");
    let r_lg = format!("(?:{r_l}{h}?{r_g})");
    let r_lp = format!("(?:{r_l}{h}?{r_p})");
    let r_ld = format!("(?:{r_l}{h}?{r_d})");
    let r_lb = format!("(?:{r_l}{h}?{r_b})");

    let r_mm = format!("(?:\u{09B9}{h}\u{09AE}|{r_m}{h}?(?:{r_m})?)");
    let r_mb = format!("(?:{r_m}{h}?{r_b})");
    let r_mp = format!("(?:{r_m}{h}?{r_p})");
    let r_mt = format!("(?:{r_m}{h}?{r_t})");

    let r_nc = format!("(?:\u{099E}{h}\u{099A}|{r_n}{h}?{r_c})");
    let r_nn = format!("(?:\u{09B9}{h}\u{09A3}|\u{09B9}{h}\u{09A8}|{r_n}{h}?(?:{r_n})?)");
    let r_ng = format!("(?:\u{0999}|\u{0982}|\u{099E}|\u{0999}{h}\u{0997}|{r_n}{h}?{r_g})");
    let r_nk = format!("(?:\u{0999}{h}\u{0995}|{r_n}{h}?{r_k})");
    let r_nj = format!("(?:\u{099E}{h}\u{099C}|{r_n}{h}?{r_j})");
    let r_nd = format!("(?:{r_n}{h}?{r_d})");
    let r_nt = format!("(?:{r_n}{h}?{r_t})");

    let r_oo = format!("(?:{r_u}|{r_o}{r_o})");
    let r_oi = format!("(?:\u{0990}|\u{09C8}|{r_o}{r_i})");
    let r_ou = format!("(?:\u{0994}|\u{09CC}|{r_o}{r_u})");

    let r_ph = format!("(?:\u{09AB}|{r_p}{h}?{r_h})");
    let r_pp = format!("(?:{r_p}{h}?(?:{r_p})?)");
    let r_qq = format!("(?:{r_q}{h}?(?:{r_q})?)");

    let r_ri = format!("(?:\u{098B}|\u{09C3}|\u{09B9}\u{09C3}|{r_r}{r_i})");
    let r_rh = format!("(?:{r_r}|{r_r}{h}?{r_h})");

    let r_ss = format!("(?:{r_s}{h}?(?:{r_s})?)");
    let r_sh = format!("(?:\u{09B8}|\u{09B6}|\u{09B7}|{r_s}{h}?{r_h})");

    let r_tt = format!("(?:{r_t}{h}?(?:{r_t})?)");
    let r_th = format!("(?:\u{09A5}|\u{09A0}|{r_t}{h}?{r_h})");

    let r_uu = format!("(?:\u{098A}|\u{09C2}|{r_u}(?:{r_u})?)");
    let r_vv = format!("(?:{r_v}{h}?(?:{r_v})?)");
    let r_xm = format!("(?:{r_x}{h}?{r_m})");
    let r_xn = format!("(?:{r_x}{h}?{r_n})");
    let r_zh = format!("(?:\u{099D}|{r_j}{h}?{r_h})");
    let r_zz = format!("(?:\u{09B9}{h}\u{09AF}|{r_z}{h}?(?:{r_z})?)");

    // 3-character combinations
    let r_bdh = format!("(?:{r_b}{h}?{r_dh}|{r_bd}{h}?{r_h}|{r_b}{h}?{r_d}{h}?{r_h})");
    let r_bhl = format!("(?:{r_bh}{h}?{r_l}|{r_b}{h}?{r_hl}|{r_b}{h}?{r_h}{h}?{r_l})");
    let r_cch = format!("(?:{r_c}{h}?{r_ch}|{r_c}{h}?{r_c}{h}?{r_h})");
    let r_chh = format!("(?:{r_ch}{h}?(?:{r_h})?|{r_c}{h}?{r_hh}|{r_c}{h}?{r_h}{h}?{r_h})");
    let r_cng =
        format!("(?:\u{099A}{h}\u{099E}|{r_c}{h}?{r_ng}|{r_c}{h}?{r_n}{h}?{r_g}|{r_cn}{h}?{r_g})");
    let r_dhm = format!("(?:{r_dh}{h}?{r_m}|{r_d}{h}?{r_hm}|{r_d}{h}?{r_h}{h}?{r_m})");
    let r_dhn = format!("(?:{r_dh}{h}?{r_n}|{r_d}{h}?{r_hn}|{r_d}{h}?{r_h}{h}?{r_n})");
    let r_dbh = format!("(?:{r_d}{h}?{r_bh}|{r_db}{h}?{r_h}|{r_d}{h}?{r_b}{h}?{r_h})");
    let r_ddh = format!("(?:(?:{r_d})?{h}?{r_dh}|{r_dd}{h}?{r_h}|{r_d}{h}?{r_d}{h}?{r_h})");
    let r_dgh = format!("(?:{r_d}{h}?{r_gh}|{r_dg}{h}?{r_h}|{r_d}{h}?{r_g}{h}?{r_h})");
    let r_gdh = format!("(?:{r_g}{h}?{r_dh}|{r_g}{h}?{r_d}{h}?{r_h})");
    let r_ggh = format!("(?:{r_gg}{h}?{r_h}|{r_g}{h}?{r_gh}|{r_g}{h}?{r_g}{h}?{r_h})");
    let r_ghn = format!("(?:{r_gh}{h}?{r_n}|{r_g}{h}?{r_hn}|{r_g}{h}?{r_h}{h}?{r_n})");
    let r_jng = format!("(?:\u{099C}{h}\u{099E}|{r_j}{h}?{r_ng}|{r_j}{h}?{r_n}{h}?{r_g})");
    let r_jjh = format!(
        "(?:(?:{r_j})?{h}?{r_jh}|\u{09B9}{h}\u{09AF}|{r_jj}{h}?{r_h}|{r_j}{h}?{r_j}{h}?{r_h})"
    );
    let r_ksh = format!("(?:{r_k}{h}?{r_sh}|{r_ks}{h}?{r_h}|{r_k}{h}?{r_s}{h}?{r_h})");
    let r_kkh = format!(
        "(?:\u{0995}{h}\u{09B7}|{r_kk}{h}?{r_h}|(?:{r_k})?{h}?{r_kh}|{r_k}{h}?{r_k}{h}?{r_h})"
    );
    let r_kxm = format!("(?:{r_kx}{h}?{r_m}|{r_k}{h}?{r_xm}|{r_k}{h}?{r_x}{h}?{r_m})");
    let r_kxn = format!("(?:{r_kx}{h}?{r_n}|{r_k}{h}?{r_xn}|{r_k}{h}?{r_x}{h}?{r_n})");
    let r_lkh = format!("(?:{r_l}{h}?{r_kh}|{r_lk}{h}?{r_h}|{r_l}{h}?{r_k}{h}?{r_h})");
    let r_lgh = format!("(?:{r_l}{h}?{r_gh}|{r_lg}{h}?{r_h}|{r_l}{h}?{r_g}{h}?{r_h})");
    let r_lph = format!("(?:{r_l}{h}?{r_ph}|{r_lp}{h}?{r_h}|{r_l}{h}?{r_p}{h}?{r_h})");
    let r_ldh = format!("(?:{r_l}{h}?{r_dh}|{r_ld}{h}?{r_h}|{r_l}{h}?{r_d}{h}?{r_h})");
    let r_lbh = format!("(?:{r_l}{h}?{r_bh}|{r_lb}{h}?{r_h}|{r_l}{h}?{r_b}{h}?{r_h})");
    let r_mbh = format!("(?:{r_m}{h}?{r_bh}|{r_mb}{h}?{r_h}|{r_m}{h}?{r_b}{h}?{r_h})");
    let r_mph = format!("(?:{r_m}{h}?{r_ph}|{r_mp}{h}?{r_h}|{r_m}{h}?{r_p}{h}?{r_h})");
    let r_mth = format!("(?:{r_m}{h}?{r_th}|{r_mt}{h}?{r_h}|{r_m}{h}?{r_t}{h}?{r_h})");
    let r_nsh = format!("(?:{r_n}{h}?{r_sh}|{r_n}{h}?{r_s}{h}?{r_h})");
    let r_ndh = format!("(?:{r_n}{h}?{r_dh}|{r_nd}{h}?{r_h}|{r_n}{h}?{r_d}{h}?{r_h})");
    let r_nkh = format!("(?:{r_n}{h}?{r_kh}|{r_nk}{h}?{r_h}|{r_n}{h}?{r_k}{h}?{r_h})");
    let r_nth = format!("(?:{r_n}{h}?{r_th}|{r_nt}{h}?{r_h}|{r_n}{h}?{r_t}{h}?{r_h})");
    let r_ngj = format!("(?:{r_ng}{h}?{r_j}|{r_n}{h}?{r_g}{h}?{r_j})");
    let r_ngm = format!("(?:{r_ng}{h}?{r_m}|{r_n}{h}?{r_g}{h}?{r_m})");
    let r_ngg = format!("(?:\u{0999}{h}\u{0997}|{r_ng}{h}?{r_g}|{r_n}{h}?{r_g}{h}?{r_g})");
    let r_ngx = format!("(?:{r_ng}{h}?{r_x}|{r_n}{h}?{r_g}{h}?{r_x})");
    let r_ngk = format!("(?:{r_ng}{h}?{r_k}|{r_n}{h}?{r_g}{h}?{r_k})");
    let r_ngh = format!("(?:\u{0999}{h}\u{0998}|{r_n}{h}?{r_gh}|{r_n}{h}?{r_g}{h}?{r_h})");
    let r_nch = format!("(?:{r_n}{h}?{r_ch}|{r_nc}{h}?{r_h}|{r_n}{h}?{r_c}{h}?{r_h})");
    let r_njh = format!("(?:{r_n}{h}?{r_jh}|{r_nj}{h}?{r_h}|{r_n}{h}?{r_j}{h}?{r_h})");
    let r_ngc = format!("(?:{r_ng}{h}?{r_c}|{r_n}{h}?{r_g}{h}?{r_c})");
    let r_phl = format!("(?:{r_ph}{h}?{r_l}|{r_p}{h}?{r_hl}|{r_p}{h}?{r_h}{h}?{r_l})");
    let r_rri = format!("(?:\u{098B}|\u{09C3}|{r_r}{r_r}{r_i})");
    let r_ssh = format!("(?:(?:{r_s})?{h}?{r_sh}|{r_s}{h}?{r_s}{h}?{r_h})");
    let r_shm = format!("(?:{r_sh}{h}?{r_m}|{r_s}{h}?{r_hm}|{r_s}{h}?{r_h}{h}?{r_m})");
    let r_shn = format!("(?:{r_sh}{h}?{r_n}|{r_s}{h}?{r_hn}|{r_s}{h}?{r_h}{h}?{r_n})");
    let r_t_acnt = "\u{09CE}".to_owned();
    let r_tth = format!("(?:(?:{r_t})?{h}?{r_th}|{r_tt}{h}?{r_h}|{r_t}{h}?{r_t}{h}?{r_h})");
    let r_zzh =
        format!("(?:\u{09B9}{h}\u{09AF}|{r_z}{h}?{r_zh}|{r_zz}{h}?{r_h}|{r_z}{h}?{r_z}{h}?{r_h})");

    // 4-character combinations
    let r_kshm = format!(
        "(?:{r_ksh}{h}?{r_m}|{r_k}{h}?{r_shm}|{r_ks}{h}?{r_hm}|{r_k}{h}?{r_sh}{h}?{r_m}|{r_k}{h}?{r_s}{h}?{r_h}{h}?{r_m})"
    );
    let r_kkhm = format!(
        "(?:{r_kkh}{h}?{r_m}|{r_kk}{h}?{r_hm}|{r_k}{h}?{r_k}{h}?{r_h}{h}?{r_m}|{r_k}{h}?{r_kh}{h}?{r_m})"
    );
    let r_kshn = format!(
        "(?:{r_ksh}{h}?{r_n}|{r_k}{h}?{r_shn}|{r_ks}{h}?{r_hn}|{r_k}{h}?{r_sh}{h}?{r_n}|{r_k}{h}?{r_s}{h}?{r_h}{h}?{r_n})"
    );
    let r_kkhn = format!(
        "(?:{r_kkh}{h}?{r_n}|{r_kk}{h}?{r_hn}|{r_k}{h}?{r_k}{h}?{r_h}{h}?{r_n}|{r_k}{h}?{r_kh}{h}?{r_n})"
    );
    let r_ngch = format!("(?:{r_ng}{h}?{r_ch}|{r_ngc}{h}?{r_h}|{r_n}{h}?{r_g}{h}?{r_c}{h}?{r_h})");
    let r_nggh = format!(
        "(?:{r_ng}{h}?{r_gh}|{r_n}{h}?{r_gg}{h}?{r_h}|{r_n}{h}?{r_ggh}|{r_n}{h}?{r_g}{h}?{r_g}{h}?{r_h}|{r_ng}{h}?{r_g}{h}?{r_h}|{r_ngg}{h}?{r_h})"
    );
    let r_ngkh = format!(
        "(?:{r_ng}{h}?{r_kh}|{r_ng}{h}?{r_k}{h}?{r_h}|{r_n}{h}?{r_g}{h}?{r_k}{h}?{r_h}|{r_ngk}{h}?{r_h})"
    );
    let r_ngkx = format!(
        "(?:{r_ng}{h}?{r_kx}|{r_ngk}{h}?{r_x}|{r_n}{h}?{r_g}{h}?{r_kx}|{r_n}{h}?{r_g}{h}?{r_k}{h}?{r_x})"
    );
    let r_ngjh = format!("(?:{r_ng}{h}?{r_jh}|{r_ngj}{h}?{r_h}|{r_n}{h}?{r_g}{h}?{r_j}{h}?{r_h})");
    let r_shsh = format!("(?:(?:{r_sh})?{h}?{r_sh}|{r_s}{h}?{r_h}{h}?{r_s}{h}?{r_h})");
    let r_thth =
        format!("(?:\u{09A4}{h}\u{09A5}|(?:{r_th})?{h}?{r_th}|{r_t}{h}?{r_h}{h}?{r_t}{h}?{r_h})");

    // 5-character combinations
    let r_chchh = format!(
        "(?:\u{099A}{h}\u{099B}|{r_ch}{h}?{r_chh}|{r_ch}{h}?{r_ch}{h}?{r_h}|{r_c}{h}?{r_h}{h}?{r_c}{h}?{r_h}{h}?{r_h})"
    );
    let r_ngksh = format!(
        "(?:{r_ngk}{h}?{r_sh}|{r_ng}{h}?{r_k}{h}?{r_sh}|{r_ng}{h}?{r_ksh}|{r_ng}{h}?{r_ks}{h}?{r_h}|{r_n}{h}?{r_g}{h}?{r_k}{h}?{r_s}{h}?{r_h})"
    );
    let r_ngkkh = format!(
        "(?:{r_ng}{h}?{r_kkh}|{r_ngk}{h}?{r_kh}|{r_ng}{h}?{r_k}{h}?{r_kh}|{r_ng}{h}?{r_kk}{h}?{r_h}|{r_n}{h}?{r_g}{h}?{r_k}{h}?{r_k}{h}?{r_h})"
    );

    let single = [
        r_a, r_b, r_c, r_d, r_e, r_f, r_g, r_h, r_i, r_j, r_k, r_l, r_m, r_n, r_o, r_p, r_q, r_r,
        r_s, r_t, r_u, r_v, r_w, r_x, r_y, r_z,
    ];

    let mut multi = HashMap::new();
    for (k, v) in [
        ("aa", r_aa),
        ("au", r_au),
        ("az", r_az),
        ("ai", r_ai),
        ("bdh", r_bdh),
        ("bhl", r_bhl),
        ("bh", r_bh),
        ("bb", r_bb),
        ("bd", r_bd),
        ("bv", r_bv),
        ("chchh", r_chchh),
        ("cch", r_cch),
        ("chh", r_chh),
        ("cng", r_cng),
        ("ch", r_ch),
        ("ck", r_ck),
        ("cc", r_cc),
        ("cn", r_cn),
        ("dhm", r_dhm),
        ("dhn", r_dhn),
        ("dbh", r_dbh),
        ("ddh", r_ddh),
        ("dgh", r_dgh),
        ("db", r_db),
        ("dd", r_dd),
        ("dg", r_dg),
        ("dh", r_dh),
        ("ey", r_ey),
        ("ee", r_ee),
        ("ff", r_ff),
        ("ggh", r_ggh),
        ("gdh", r_gdh),
        ("ghn", r_ghn),
        ("gh", r_gh),
        ("gg", r_gg),
        ("hl", r_hl),
        ("hh", r_hh),
        ("hm", r_hm),
        ("hn", r_hn),
        ("ia", r_ia),
        ("jng", r_jng),
        ("jjh", r_jjh),
        ("jj", r_jj),
        ("jh", r_jh),
        ("kshm", r_kshm),
        ("kkhm", r_kkhm),
        ("kshn", r_kshn),
        ("kkhn", r_kkhn),
        ("ksh", r_ksh),
        ("kkh", r_kkh),
        ("kxm", r_kxm),
        ("kxn", r_kxn),
        ("kh", r_kh),
        ("kk", r_kk),
        ("ks", r_ks),
        ("kx", r_kx),
        ("lkh", r_lkh),
        ("lgh", r_lgh),
        ("lph", r_lph),
        ("ldh", r_ldh),
        ("lbh", r_lbh),
        ("ll", r_ll),
        ("lk", r_lk),
        ("lg", r_lg),
        ("lp", r_lp),
        ("ld", r_ld),
        ("lb", r_lb),
        ("mbh", r_mbh),
        ("mph", r_mph),
        ("mth", r_mth),
        ("mm", r_mm),
        ("mb", r_mb),
        ("mp", r_mp),
        ("mt", r_mt),
        ("ngksh", r_ngksh),
        ("ngkkh", r_ngkkh),
        ("ngch", r_ngch),
        ("nggh", r_nggh),
        ("ngkx", r_ngkx),
        ("ngjh", r_ngjh),
        ("ngkh", r_ngkh),
        ("nsh", r_nsh),
        ("ndh", r_ndh),
        ("nkh", r_nkh),
        ("nth", r_nth),
        ("ngj", r_ngj),
        ("ngm", r_ngm),
        ("ngg", r_ngg),
        ("ngx", r_ngx),
        ("ngk", r_ngk),
        ("ngh", r_ngh),
        ("nch", r_nch),
        ("njh", r_njh),
        ("ngc", r_ngc),
        ("nc", r_nc),
        ("nn", r_nn),
        ("ng", r_ng),
        ("nk", r_nk),
        ("nj", r_nj),
        ("nd", r_nd),
        ("nt", r_nt),
        ("oo", r_oo),
        ("oi", r_oi),
        ("ou", r_ou),
        ("phl", r_phl),
        ("ph", r_ph),
        ("pp", r_pp),
        ("qq", r_qq),
        ("rri", r_rri),
        ("ri", r_ri),
        ("rh", r_rh),
        ("shsh", r_shsh),
        ("ssh", r_ssh),
        ("shm", r_shm),
        ("shn", r_shn),
        ("ss", r_ss),
        ("sh", r_sh),
        ("thth", r_thth),
        ("tth", r_tth),
        ("t``", r_t_acnt),
        ("tt", r_tt),
        ("th", r_th),
        ("uu", r_uu),
        ("vv", r_vv),
        ("xm", r_xm),
        ("xn", r_xn),
        ("zzh", r_zzh),
        ("zh", r_zh),
        ("zz", r_zz),
    ] {
        multi.insert(k, v);
    }

    RegexPatterns {
        single,
        r_o_first,
        multi,
    }
}

fn has_four_identical_ascii_letters(s: &str) -> bool {
    let bytes = s.as_bytes();
    if bytes.len() < 4 {
        return false;
    }
    for w in bytes.windows(4) {
        if w[0].is_ascii_alphabetic() && w[0] == w[1] && w[1] == w[2] && w[2] == w[3] {
            return true;
        }
    }
    false
}

fn strip_special_chars(input: &str) -> String {
    input
        .chars()
        .filter(|&c| {
            !matches!(
                c,
                '\\' | '|'
                    | '('
                    | ')'
                    | '['
                    | ']'
                    | '{'
                    | '}'
                    | '^'
                    | '$'
                    | '*'
                    | '+'
                    | '?'
                    | '.'
                    | '~'
                    | '!'
                    | '@'
                    | '#'
                    | '%'
                    | '&'
                    | '-'
                    | '_'
                    | '='
                    | '\''
                    | '"'
                    | ';'
                    | '<'
                    | '>'
                    | '/'
                    | ','
                    | ':'
                    | '`'
            )
        })
        .collect()
}

fn is_ascii_consonant(c: char) -> bool {
    matches!(
        c.to_ascii_lowercase(),
        'b' | 'c'
            | 'd'
            | 'f'
            | 'g'
            | 'h'
            | 'j'
            | 'k'
            | 'l'
            | 'm'
            | 'n'
            | 'p'
            | 'q'
            | 'r'
            | 's'
            | 't'
            | 'v'
            | 'w'
            | 'x'
            | 'y'
            | 'z'
    )
}

/// Builds an anchored phonetic search regex `^...$` matching `TEnglishToRegEx.Convert`.
pub fn build_phonetic_regex(english_input: &str) -> Option<Regex> {
    let inner = build_phonetic_regex_pattern(english_input)?;
    let full = format!("^{inner}$");
    RegexBuilder::new(&full)
        .size_limit(32 * 1024 * 1024)
        .build()
        .ok()
}

/// Generates the unanchored regex pattern string matching `TEnglishToRegEx.Convert`.
pub fn build_phonetic_regex_pattern(english_input: &str) -> Option<String> {
    if english_input.is_empty() || has_four_identical_ascii_letters(english_input) {
        return None;
    }

    let cleaned = strip_special_chars(&english_input.to_ascii_lowercase());
    if cleaned.is_empty() {
        return None;
    }

    let pat_table = patterns();
    let chars: Vec<char> = cleaned.chars().collect();
    let mut rs = String::with_capacity(cleaned.len() * 24);
    let mut pos = 0usize;

    while pos < chars.len() {
        let ch = chars[pos];
        if ch == '`' {
            pos += 1;
            continue;
        }

        if let Some(num_pat) = match ch {
            '0' => Some("(?:০|0|শূন্য)"),
            '1' => Some("(?:১|1|এক)"),
            '2' => Some("(?:২|2|দুই)"),
            '3' => Some("(?:৩|3|তিন)"),
            '4' => Some("(?:৪|4|চার)"),
            '5' => Some("(?:৫|5|পাঁচ)"),
            '6' => Some("(?:6|৬|ছয়)"),
            '7' => Some("(?:৭|7|সাত)"),
            '8' => Some("(?:৮|8|আট)"),
            '9' => Some("(?:৯|9|নয়)"),
            _ => None,
        } {
            append_block(&mut rs, &chars, pos, 1, num_pat);
            pos += 1;
            continue;
        }

        if ch.is_ascii_lowercase() {
            // Try longest multi-char pattern up to length 5
            let mut matched = None;
            let remaining = chars.len() - pos;
            for len in [5usize, 4, 3, 2] {
                if len <= remaining {
                    let slice: String = chars[pos..pos + len].iter().collect();
                    if let Some(pat) = pat_table.multi.get(slice.as_str()) {
                        matched = Some((len, pat.as_str()));
                        break;
                    }
                }
            }

            if let Some((len, pat)) = matched {
                append_block(&mut rs, &chars, pos, len, pat);
                pos += len;
                continue;
            }

            let is_beginning = pos == 0 || !chars[pos - 1].is_ascii_alphanumeric();
            let pat = if ch == 'o' && is_beginning {
                pat_table.r_o_first.as_str()
            } else {
                pat_table.single[(ch as u8 - b'a') as usize].as_str()
            };
            append_block(&mut rs, &chars, pos, 1, pat);
            pos += 1;
        } else {
            let escaped = regex::escape(&ch.to_string());
            append_block(&mut rs, &chars, pos, 1, &escaped);
            pos += 1;
        }
    }

    Some(rs)
}

fn append_block(rs: &mut String, chars: &[char], pos: usize, block_len: usize, block_pat: &str) {
    let last_of_block = chars[pos + block_len - 1];
    let next_after_block = chars.get(pos + block_len).copied();

    rs.push_str(block_pat);
    if is_ascii_consonant(last_of_block) && next_after_block.is_some_and(is_ascii_consonant) {
        rs.push_str(INJECT_HASANTA);
    } else if next_after_block.is_some() {
        rs.push_str(INJECT_FOLA);
        rs.push_str(INJECT_CHANDRA_BISHARGA);
    } else {
        rs.push_str(INJECT_CHANDRA_BISHARGA);
    }
}

/// Returns the partitioned word buckets to scan for a query starting with `first_ascii`
/// (exact port of `uRegExPhoneticSearch.pas` with FastSearch enabled).
pub fn partition_buckets_for_ascii(first_ascii: char) -> &'static [WordBucket] {
    use WordBucket::*;
    match first_ascii.to_ascii_lowercase() {
        'a' => &[A, AA, E, OI, O, NYA, Y],
        'b' => &[B, BH],
        'c' => &[C, CH, K],
        'd' => &[D, Dh, Dd, Ddh],
        'e' => &[I, II, E, Y],
        'f' => &[PH],
        'g' => &[G, Gh, J],
        'h' => &[H],
        'i' => &[AA, I, II, Y],
        'j' => &[J, JH, Z],
        'k' => &[K, KH],
        'l' => &[L],
        'm' => &[H, M],
        'n' => &[N, NGA, NYA, NN],
        'o' => &[A, U, UU, OI, O, OU, Y],
        'p' => &[P, PH],
        'q' => &[K],
        'r' => &[RRI, H, R, RR, RRH],
        's' => &[S, SH, SS],
        't' => &[T, TH, TT, TTH, Khandatta],
        'u' => &[U, UU, Y],
        'v' => &[BH],
        'w' => &[O],
        'x' => &[E, K],
        'y' => &[I, Y],
        'z' => &[H, J, JH, Z],
        _ => &[],
    }
}

/// Unicode scalar `char`-granular Levenshtein edit distance (`Levenshtein.LD`).
pub fn levenshtein_chars(a: &str, b: &str) -> usize {
    let a_chars: Vec<char> = a.chars().collect();
    let b_chars: Vec<char> = b.chars().collect();
    let n = a_chars.len();
    let m = b_chars.len();
    if n == 0 {
        return m;
    }
    if m == 0 {
        return n;
    }

    let mut prev: Vec<usize> = (0..=m).collect();
    let mut curr = vec![0usize; m + 1];

    for (i, &ac) in a_chars.iter().enumerate() {
        curr[0] = i + 1;
        for (j, &bc) in b_chars.iter().enumerate() {
            let cost = usize::from(ac != bc);
            curr[j + 1] = (prev[j + 1] + 1).min(curr[j] + 1).min(prev[j] + cost);
        }
        std::mem::swap(&mut prev, &mut curr);
    }

    prev[m]
}

fn fix_zwnj_zwj(word: &str) -> String {
    word.replace(
        &format!("\u{09B0}{ZWNJ}\u{09CD}\u{09AF}"),
        &format!("\u{09B0}{ZWJ}\u{09CD}\u{09AF}"),
    )
}

/// Partitioned phonetic dictionary search & ranking engine.
#[derive(Debug, Clone)]
pub struct PhoneticSearchEngine {
    dict: Arc<WordDictionary>,
}

impl PhoneticSearchEngine {
    /// Creates a new [`PhoneticSearchEngine`] backed by `dict`.
    pub fn new(dict: Arc<WordDictionary>) -> Self {
        Self { dict }
    }

    /// Returns a reference to the underlying [`WordDictionary`].
    pub fn dictionary(&self) -> &WordDictionary {
        &self.dict
    }

    /// Searches for Bangla dictionary matches (including suffix-inflected forms)
    /// for `raw_middle`, ranked by Levenshtein similarity against `phonetic_bangla`.
    pub fn search(&self, raw_middle: &str, phonetic_bangla: &str) -> Vec<String> {
        let mut results = BTreeSet::new();

        for w in self.search_base(raw_middle) {
            results.insert(w);
        }

        // Suffix decomposition (`AddSuffix`): computes prefix matches directly
        // without depending on prior-keystroke cache population.
        let char_indices: Vec<(usize, char)> = raw_middle.char_indices().collect();
        if char_indices.len() >= 2 {
            for &(split_byte, _) in char_indices.iter().skip(1) {
                let eng_suffix = raw_middle[split_byte..].to_ascii_lowercase();
                if let Some(b_suffix) = self.dict.suffix_bangla(&eng_suffix) {
                    let eng_prefix = &raw_middle[..split_byte];
                    let prefix_matches = self.search_base(eng_prefix);
                    let suffix_starts_kar = b_suffix.chars().next().is_some_and(is_kar);

                    for stem in prefix_matches {
                        let last_char = stem.chars().last();
                        if last_char.is_some_and(is_vowel) && suffix_starts_kar {
                            results.insert(format!("{stem}\u{09DF}{b_suffix}"));
                        } else if last_char == Some(KHANDATTA) {
                            let mut trimmed = stem;
                            trimmed.pop();
                            trimmed.push('\u{09A4}');
                            trimmed.push_str(b_suffix);
                            results.insert(trimmed);
                        } else if last_char == Some(ANUSVARA) {
                            let mut trimmed = stem;
                            trimmed.pop();
                            trimmed.push('\u{0999}');
                            trimmed.push_str(b_suffix);
                            results.insert(trimmed);
                        } else {
                            results.insert(format!("{stem}{b_suffix}"));
                        }
                    }
                }
            }
        }

        let mut ranked: Vec<(usize, String)> = results
            .into_iter()
            .map(|cand| (levenshtein_chars(phonetic_bangla, &cand), cand))
            .collect();
        ranked.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
        ranked.into_iter().map(|(_, cand)| cand).collect()
    }

    fn search_base(&self, raw_middle: &str) -> Vec<String> {
        let Some(first) = raw_middle.chars().next() else {
            return Vec::new();
        };
        let Some(re) = build_phonetic_regex(raw_middle) else {
            return Vec::new();
        };

        let mut matches = Vec::new();
        for &bucket in partition_buckets_for_ascii(first) {
            for word in self.dict.bucket_words(bucket) {
                if re.is_match(word) {
                    matches.push(fix_zwnj_zwj(word));
                }
            }
        }
        matches
    }
}

impl PhoneticSuggestionProvider for PhoneticSearchEngine {
    fn suggest(&self, raw_middle: &str, phonetic_bangla: &str) -> Vec<String> {
        self.search(raw_middle, phonetic_bangla)
    }
}
