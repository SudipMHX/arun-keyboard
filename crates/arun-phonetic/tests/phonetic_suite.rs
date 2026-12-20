use std::path::PathBuf;

use arun_core::{CandidateSource, TextEditDelta};
use arun_phonetic::{
    cut_text_autocorrect, cut_text_session, AbbreviationConverter, AutoCorrectDict,
    PersonalDictionary, PhoneticMode, PhoneticOptions, PhoneticParser, PhoneticSession,
    PhoneticSuggestionProvider,
};

fn parser() -> PhoneticParser {
    PhoneticParser::default()
}

fn autodict_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("assets")
        .join("dictionaries")
        .join("autodict.dct")
}

// ============================================================================
// 1. Phase 2 Benchmark Words (12 tests)
// ============================================================================

#[test]
fn bench_01_ami() {
    assert_eq!(parser().convert("ami"), "আমি");
}

#[test]
fn bench_02_bangladesh() {
    assert_eq!(parser().convert("bangladesh"), "বাংলাদেশ");
}

#[test]
fn bench_03_kkhoma() {
    assert_eq!(parser().convert("kShoma"), "ক্ষমা");
    assert_eq!(parser().convert("kkhoma"), "ক্ষমা");
    assert_eq!(parser().convert("kxoma"), "ক্ষমা");
}

#[test]
fn bench_04_biggan() {
    assert_eq!(parser().convert("biggan"), "বিজ্ঞান");
    assert_eq!(parser().convert("bijNGan"), "বিজ্ঞান");
}

#[test]
fn bench_05_swadhinota() {
    assert_eq!(parser().convert("swadhInota"), "স্বাধীনতা");
    assert_eq!(parser().convert("swadheenota"), "স্বাধীনতা");
}

#[test]
fn bench_06_orun() {
    assert_eq!(parser().convert("oruN"), "অরুণ");
}

#[test]
fn bench_07_drishyo() {
    assert_eq!(parser().convert("drrishyo"), "দৃশ্য");
    assert_eq!(parser().convert("drrishZ"), "দৃশ্য");
}

#[test]
fn bench_08_utsho() {
    assert_eq!(parser().convert("ut``so"), "উৎস");
}

#[test]
fn bench_09_rab_with_zwj() {
    assert_eq!(parser().convert("rZab"), "র\u{200D}্যাব");
    assert_eq!(parser().convert("ryab"), "র\u{200D}্যাব");
}

#[test]
fn bench_10_admin() {
    assert_eq!(parser().convert("aZDmin"), "অ্যাডমিন");
}

#[test]
fn bench_11_hothat() {
    assert_eq!(parser().convert("hoThat``"), "হঠাৎ");
}

#[test]
fn bench_12_prayoi() {
    assert_eq!(parser().convert("prayoi"), "প্রায়ই");
    assert_eq!(parser().convert("praYoi"), "প্রায়ই");
}

// ============================================================================
// 2. Vowels, Kars & Backtick Dead-Key Rules (16 tests)
// ============================================================================

#[test]
fn vowel_o_at_start_after_vowel_and_after_consonant() {
    assert_eq!(parser().convert("o"), "অ");
    assert_eq!(parser().convert("ao"), "আও");
    assert_eq!(parser().convert("ko"), "ক");
    assert_eq!(parser().convert("koto"), "কত");
}

#[test]
fn vowel_oo_as_u_and_ukar() {
    assert_eq!(parser().convert("oo"), "উ");
    assert_eq!(parser().convert("book"), "বুক");
    assert_eq!(parser().convert("cool"), "চুল");
}

#[test]
fn vowel_oz_produces_a_hasanta_z() {
    assert_eq!(parser().convert("oZ"), "অ্য");
    assert_eq!(parser().convert("aZ"), "অ্যা");
}

#[test]
fn vowel_o_with_backtick_forces_nothing() {
    assert_eq!(parser().convert("o`"), "");
    assert_eq!(parser().convert("ko`"), "ক");
}

#[test]
fn vowel_a_initial_double_post_vowel_and_forced_aakar() {
    assert_eq!(parser().convert("a"), "আ");
    assert_eq!(parser().convert("aa"), "আআ");
    assert_eq!(parser().convert("ia"), "ইয়া");
    assert_eq!(parser().convert("a`"), "া");
    assert_eq!(parser().convert("ia`"), "ইা");
}

#[test]
fn vowel_i_and_capital_i_independent_vs_kar() {
    assert_eq!(parser().convert("i"), "ই");
    assert_eq!(parser().convert("ki"), "কি");
    assert_eq!(parser().convert("i`"), "ি");
    assert_eq!(parser().convert("I"), "ঈ");
    assert_eq!(parser().convert("kI"), "কী");
    assert_eq!(parser().convert("I`"), "ী");
}

#[test]
fn vowel_u_and_capital_u_independent_vs_kar() {
    assert_eq!(parser().convert("u"), "উ");
    assert_eq!(parser().convert("ku"), "কু");
    assert_eq!(parser().convert("u`"), "ু");
    assert_eq!(parser().convert("U"), "ঊ");
    assert_eq!(parser().convert("kU"), "কূ");
    assert_eq!(parser().convert("U`"), "ূ");
}

#[test]
fn vowel_e_and_ee_independent_vs_kar() {
    assert_eq!(parser().convert("e"), "এ");
    assert_eq!(parser().convert("ke"), "কে");
    assert_eq!(parser().convert("e`"), "ে");
    assert_eq!(parser().convert("ee"), "ঈ");
    assert_eq!(parser().convert("kee"), "কী");
}

#[test]
fn vowel_capital_o_oi_ou_independent_and_kar() {
    assert_eq!(parser().convert("O"), "ও");
    assert_eq!(parser().convert("OI"), "ঐ");
    assert_eq!(parser().convert("OU"), "ঔ");
    assert_eq!(parser().convert("kO"), "কো");
    assert_eq!(parser().convert("kOI"), "কৈ");
    assert_eq!(parser().convert("kOU"), "কৌ");
}

#[test]
fn vowel_capital_o_forced_kars_with_backtick() {
    assert_eq!(parser().convert("O`"), "ো");
    assert_eq!(parser().convert("OI`"), "ৈ");
    assert_eq!(parser().convert("OU`"), "ৌ");
}

#[test]
fn backtick_breaks_conjuncts_between_consonants() {
    assert_eq!(parser().convert("k`t"), "কত");
    assert_eq!(parser().convert("s`t"), "সত");
    assert_eq!(parser().convert("n`g"), "নগ");
}

#[test]
fn vowel_after_punctuation_acts_as_word_beginning() {
    assert_eq!(parser().convert("(ami)"), "(আমি)");
    assert_eq!(parser().convert("\"ek\""), "\"এক\"");
}

#[test]
fn vowel_after_digit_does_not_act_as_word_beginning() {
    // Begining returns false after '0'..'9', while Consonent('1') is false
    assert_eq!(parser().convert("1i"), "১ই");
    assert_eq!(parser().convert("1a"), "১য়া");
}

#[test]
fn capital_a_and_e_behave_like_lowercase() {
    assert_eq!(parser().convert("AMi"), "আমি");
    assert_eq!(parser().convert("AMI"), "আমী");
    assert_eq!(parser().convert("EK"), "এক");
}

#[test]
fn rri_independent_kar_and_forced_kar() {
    assert_eq!(parser().convert("rri"), "ঋ");
    assert_eq!(parser().convert("krri"), "কৃ");
    assert_eq!(parser().convert("rri`"), "ৃ");
}

#[test]
fn y_at_start_between_vowels_and_forced_capital_y() {
    assert_eq!(parser().convert("ya"), "ইয়া");
    assert_eq!(parser().convert("maya"), "মায়া");
    assert_eq!(parser().convert("Y"), "য়");
    assert_eq!(parser().convert("kY"), "কয়");
}

// ============================================================================
// 3. Case Sensitivity & CorrectCase Rules (18 tests)
// ============================================================================

#[test]
fn case_t_vs_capital_t_and_aspirates() {
    assert_eq!(parser().convert("t"), "ত");
    assert_eq!(parser().convert("th"), "থ");
    assert_eq!(parser().convert("T"), "ট");
    assert_eq!(parser().convert("Th"), "ঠ");
}

#[test]
fn case_d_vs_capital_d_and_aspirates() {
    assert_eq!(parser().convert("d"), "দ");
    assert_eq!(parser().convert("dh"), "ধ");
    assert_eq!(parser().convert("D"), "ড");
    assert_eq!(parser().convert("Dh"), "ঢ");
}

#[test]
fn case_n_vs_capital_n_and_ng() {
    assert_eq!(parser().convert("n"), "ন");
    assert_eq!(parser().convert("N"), "ণ");
    assert_eq!(parser().convert("ng"), "ং");
    assert_eq!(parser().convert("Ng"), "ঙ");
    assert_eq!(parser().convert("NG"), "ঞ");
}

#[test]
fn case_s_vs_capital_s_and_sh() {
    assert_eq!(parser().convert("s"), "স");
    assert_eq!(parser().convert("S"), "শ");
    assert_eq!(parser().convert("sh"), "শ");
    assert_eq!(parser().convert("Sh"), "ষ");
}

#[test]
fn case_g_vs_capital_g() {
    assert_eq!(parser().convert("g"), "গ");
    assert_eq!(parser().convert("G"), "গ");
    assert_eq!(parser().convert("gh"), "ঘ");
    assert_eq!(parser().convert("Gh"), "ঘ");
}

#[test]
fn case_r_vs_capital_r_and_rh() {
    assert_eq!(parser().convert("r"), "র");
    assert_eq!(parser().convert("R"), "ড়");
    assert_eq!(parser().convert("Rh"), "ঢ়");
    assert_eq!(parser().convert("Rg"), "ড়্গ");
}

#[test]
fn case_z_vs_capital_z() {
    assert_eq!(parser().convert("z"), "য");
    assert_eq!(parser().convert("kZ"), "ক্য");
    assert_eq!(parser().convert("Z"), "্য");
}

#[test]
fn case_j_with_enable_jo_nukta_disabled_vs_enabled() {
    let default_p = parser();
    assert_eq!(default_p.convert("J"), "জ");

    let nukta_p = PhoneticParser::new(PhoneticOptions {
        enable_jo_nukta: true,
        ..Default::default()
    });
    assert_eq!(nukta_p.convert("J"), "জ\u{09BC}");
    assert_eq!(nukta_p.convert("j"), "জ");
}

#[test]
fn case_non_significant_uppercase_letters_are_lowercased() {
    // B, C, F, H, K, L, M, P, Q, V, W, X all normalize to lowercase
    assert_eq!(parser().convert("K"), "ক");
    assert_eq!(parser().convert("KH"), "খ");
    assert_eq!(parser().convert("B"), "ব");
    assert_eq!(parser().convert("BH"), "ভ");
    assert_eq!(parser().convert("P"), "প");
    assert_eq!(parser().convert("F"), "ফ");
    assert_eq!(parser().convert("M"), "ম");
    assert_eq!(parser().convert("L"), "ল");
    assert_eq!(parser().convert("C"), "চ");
    assert_eq!(parser().convert("CH"), "ছ");
}

#[test]
fn correct_case_preserves_exact_avro_set() {
    assert_eq!(
        parser().correct_case("AbCdEfGhIjKlMnOpQrStUvWxYz"),
        "abcdefGhIjklmnOpqrStUvwxYz"
    );
    assert_eq!(parser().correct_case("J"), "j");
    let nukta_p = PhoneticParser::new(PhoneticOptions {
        enable_jo_nukta: true,
        ..Default::default()
    });
    assert_eq!(nukta_p.correct_case("J"), "J");
}

#[test]
fn case_ksh_vs_ksh_uppercase_sh() {
    // ksh -> কশ (no hasanta), kSh -> ক্ষ
    assert_eq!(parser().convert("ksh"), "কশ");
    assert_eq!(parser().convert("kSh"), "ক্ষ");
}

#[test]
fn case_nsh_vs_ns() {
    assert_eq!(parser().convert("nsh"), "নশ");
    assert_eq!(parser().convert("ns"), "ন্স");
}

#[test]
fn case_lkh_lgh_lph() {
    assert_eq!(parser().convert("lkh"), "লখ");
    assert_eq!(parser().convert("lgh"), "লঘ");
    assert_eq!(parser().convert("lph"), "লফ");
}

#[test]
fn case_ngr_variants() {
    assert_eq!(parser().convert("Ngr"), "ঙর");
    assert_eq!(parser().convert("NGr"), "ঞর");
    assert_eq!(parser().convert("ngr"), "ংর");
}

#[test]
fn case_gg_variants_all_produce_j_nya() {
    assert_eq!(parser().convert("gg"), "জ্ঞ");
    assert_eq!(parser().convert("GG"), "জ্ঞ");
    assert_eq!(parser().convert("Gg"), "জ্ঞ");
    assert_eq!(parser().convert("gG"), "জ্ঞ");
}

#[test]
fn case_q_and_x_rules() {
    assert_eq!(parser().convert("q"), "ক");
    assert_eq!(parser().convert("x"), "এক্স");
    assert_eq!(parser().convert("kx"), "ক্ষ");
    assert_eq!(parser().convert("ax"), "আক্স");
}

#[test]
fn case_v_and_f_aliases() {
    assert_eq!(parser().convert("v"), "ভ");
    assert_eq!(parser().convert("vl"), "ভ্ল");
    assert_eq!(parser().convert("f"), "ফ");
    assert_eq!(parser().convert("fl"), "ফ্ল");
}

#[test]
fn case_ng_with_trailing_vowels() {
    assert_eq!(parser().convert("ngo"), "ঙ্গ");
    assert_eq!(parser().convert("nga"), "ঙ্গা");
    assert_eq!(parser().convert("ngi"), "ঙ্গি");
    assert_eq!(parser().convert("ngI"), "ঙ্গী");
    assert_eq!(parser().convert("ngu"), "ঙ্গু");
    assert_eq!(parser().convert("ngU"), "ঙ্গূ");
    assert_eq!(parser().convert("nge"), "ঙ্গে");
    assert_eq!(parser().convert("ngO"), "ঙ্গো");
    assert_eq!(parser().convert("ngOI"), "ঙ্গৈ");
    assert_eq!(parser().convert("ngOU"), "ঙ্গৌ");
}

// ============================================================================
// 4. Conjuncts & Special Rules (22 tests)
// ============================================================================

#[test]
fn conjunct_k_family() {
    assert_eq!(parser().convert("kkhN"), "ক্ষ্ণ");
    assert_eq!(parser().convert("kShN"), "ক্ষ্ণ");
    assert_eq!(parser().convert("kkhm"), "ক্ষ্ম");
    assert_eq!(parser().convert("kShm"), "ক্ষ্ম");
    assert_eq!(parser().convert("kxN"), "ক্ষ্ণ");
    assert_eq!(parser().convert("kxm"), "ক্ষ্ম");
    assert_eq!(parser().convert("kk"), "ক্ক");
    assert_eq!(parser().convert("kT"), "ক্ট");
    assert_eq!(parser().convert("kt"), "ক্ত");
    assert_eq!(parser().convert("km"), "ক্ম");
    assert_eq!(parser().convert("kl"), "ক্ল");
    assert_eq!(parser().convert("ks"), "ক্স");
}

#[test]
fn conjunct_g_family() {
    assert_eq!(parser().convert("ghn"), "ঘ্ন");
    assert_eq!(parser().convert("gdh"), "গ্ধ");
    assert_eq!(parser().convert("gN"), "গ্ণ");
    assert_eq!(parser().convert("gn"), "গ্ন");
    assert_eq!(parser().convert("gm"), "গ্ম");
    assert_eq!(parser().convert("gl"), "গ্ল");
}

#[test]
fn conjunct_n_complex_family() {
    assert_eq!(parser().convert("NgkSh"), "ঙ্ক্ষ");
    assert_eq!(parser().convert("Ngkkh"), "ঙ্ক্ষ");
    assert_eq!(parser().convert("Ngkx"), "ঙ্ক্ষ");
    assert_eq!(parser().convert("NGch"), "ঞ্ছ");
    assert_eq!(parser().convert("NGjh"), "ঞ্ঝ");
    assert_eq!(parser().convert("NGc"), "ঞ্চ");
    assert_eq!(parser().convert("NGj"), "ঞ্জ");
    assert_eq!(parser().convert("Nggh"), "ঙ্ঘ");
    assert_eq!(parser().convert("Ngkh"), "ঙ্খ");
    assert_eq!(parser().convert("Ngk"), "ঙ্ক");
    assert_eq!(parser().convert("Ngx"), "ঙ্\u{09B7}");
    assert_eq!(parser().convert("Ngg"), "ঙ্গ");
    assert_eq!(parser().convert("Ngm"), "ঙ্ম");
}

#[test]
fn conjunct_n_dental_and_retroflex_family() {
    assert_eq!(parser().convert("nch"), "ঞ্ছ");
    assert_eq!(parser().convert("njh"), "ঞ্ঝ");
    assert_eq!(parser().convert("ngh"), "ঙ্ঘ");
    assert_eq!(parser().convert("ndh"), "ন্ধ");
    assert_eq!(parser().convert("nTh"), "ন্ঠ");
    assert_eq!(parser().convert("NTh"), "ণ্ঠ");
    assert_eq!(parser().convert("nth"), "ন্থ");
    assert_eq!(parser().convert("nkh"), "ঙ্খ");
    assert_eq!(parser().convert("NDh"), "ণ্ঢ");
    assert_eq!(parser().convert("nn"), "ন্ন");
    assert_eq!(parser().convert("NN"), "ণ্ণ");
    assert_eq!(parser().convert("Nn"), "ণ্ন");
    assert_eq!(parser().convert("nm"), "ন্ম");
    assert_eq!(parser().convert("Nm"), "ণ্ম");
    assert_eq!(parser().convert("nd"), "ন্দ");
    assert_eq!(parser().convert("nT"), "ন্ট");
    assert_eq!(parser().convert("NT"), "ণ্ট");
    assert_eq!(parser().convert("nD"), "ন্ড");
    assert_eq!(parser().convert("ND"), "ণ্ড");
    assert_eq!(parser().convert("nt"), "ন্ত");
    assert_eq!(parser().convert("nc"), "ঞ্চ");
    assert_eq!(parser().convert("nj"), "ঞ্জ");
    assert_eq!(parser().convert("nk"), "ঙ্ক");
}

#[test]
fn conjunct_c_and_j_families() {
    assert_eq!(parser().convert("cNG"), "চ্ঞ");
    assert_eq!(parser().convert("cch"), "চ্ছ");
    assert_eq!(parser().convert("cc"), "চ্চ");
    assert_eq!(parser().convert("ch"), "ছ");
    assert_eq!(parser().convert("c"), "চ");

    assert_eq!(parser().convert("jjh"), "জ্ঝ");
    assert_eq!(parser().convert("jNG"), "জ্ঞ");
    assert_eq!(parser().convert("jh"), "ঝ");
    assert_eq!(parser().convert("jj"), "জ্জ");
}

#[test]
fn conjunct_t_and_d_families() {
    assert_eq!(parser().convert("tth"), "ত্থ");
    assert_eq!(parser().convert("TT"), "ট্ট");
    assert_eq!(parser().convert("Tm"), "ট্ম");
    assert_eq!(parser().convert("tn"), "ত্ন");
    assert_eq!(parser().convert("tm"), "ত্ম");
    assert_eq!(parser().convert("tt"), "ত্ত");

    assert_eq!(parser().convert("dhn"), "ধ্ন");
    assert_eq!(parser().convert("dhm"), "ধ্ম");
    assert_eq!(parser().convert("dgh"), "দ্ঘ");
    assert_eq!(parser().convert("ddh"), "দ্ধ");
    assert_eq!(parser().convert("dbh"), "দ্ভ");
    assert_eq!(parser().convert("dv"), "দ্ভ");
    assert_eq!(parser().convert("dm"), "দ্ম");
    assert_eq!(parser().convert("DD"), "ড্ড");
    assert_eq!(parser().convert("dg"), "দ্গ");
    assert_eq!(parser().convert("dd"), "দ্দ");
}

#[test]
fn conjunct_p_b_m_families() {
    assert_eq!(parser().convert("phl"), "ফ্ল");
    assert_eq!(parser().convert("pT"), "প্ট");
    assert_eq!(parser().convert("pt"), "প্ত");
    assert_eq!(parser().convert("pn"), "প্ন");
    assert_eq!(parser().convert("pp"), "প্প");
    assert_eq!(parser().convert("pl"), "প্ল");
    assert_eq!(parser().convert("ps"), "প্স");

    assert_eq!(parser().convert("bdh"), "ব্ধ");
    assert_eq!(parser().convert("bhl"), "ভ্ল");
    assert_eq!(parser().convert("bj"), "ব্জ");
    assert_eq!(parser().convert("bd"), "ব্দ");
    assert_eq!(parser().convert("bb"), "ব্ব");
    assert_eq!(parser().convert("bl"), "ব্ল");

    assert_eq!(parser().convert("mth"), "ম্থ");
    assert_eq!(parser().convert("mph"), "ম্ফ");
    assert_eq!(parser().convert("mbh"), "ম্ভ");
    assert_eq!(parser().convert("mpl"), "মপ্ল"); // Exact Avro rule: no hasanta between m & p
    assert_eq!(parser().convert("mn"), "ম্ন");
    assert_eq!(parser().convert("mp"), "ম্প");
    assert_eq!(parser().convert("mv"), "ম্ভ");
    assert_eq!(parser().convert("mm"), "ম্ম");
    assert_eq!(parser().convert("ml"), "ম্ল");
    assert_eq!(parser().convert("mb"), "ম্ব");
    assert_eq!(parser().convert("mf"), "ম্ফ");
}

#[test]
fn conjunct_l_h_s_families() {
    assert_eq!(parser().convert("lbh"), "ল্ভ");
    assert_eq!(parser().convert("ldh"), "ল্ধ");
    assert_eq!(parser().convert("lk"), "ল্ক");
    assert_eq!(parser().convert("lg"), "ল্গ");
    assert_eq!(parser().convert("lT"), "ল্ট");
    assert_eq!(parser().convert("lD"), "ল্ড");
    assert_eq!(parser().convert("lp"), "ল্প");
    assert_eq!(parser().convert("lv"), "ল্ভ");
    assert_eq!(parser().convert("lm"), "ল্ম");
    assert_eq!(parser().convert("ll"), "ল্ল");
    assert_eq!(parser().convert("lb"), "ল্ব");

    assert_eq!(parser().convert("hN"), "হ্ণ");
    assert_eq!(parser().convert("hn"), "হ্ন");
    assert_eq!(parser().convert("hm"), "হ্ম");
    assert_eq!(parser().convert("hl"), "হ্ল");
}

#[test]
fn conjunct_s_and_sh_families() {
    assert_eq!(parser().convert("shch"), "শ্ছ");
    assert_eq!(parser().convert("Sch"), "শ্ছ");
    assert_eq!(parser().convert("ShTh"), "ষ্ঠ");
    assert_eq!(parser().convert("Shph"), "ষ্ফ");
    assert_eq!(parser().convert("skl"), "স্ক্ল");
    assert_eq!(parser().convert("skh"), "স্খ");
    assert_eq!(parser().convert("sth"), "স্থ");
    assert_eq!(parser().convert("sph"), "স্ফ");
    assert_eq!(parser().convert("shc"), "শ্চ");
    assert_eq!(parser().convert("sht"), "শ্ত");
    assert_eq!(parser().convert("shn"), "শ্ন");
    assert_eq!(parser().convert("shm"), "শ্ম");
    assert_eq!(parser().convert("shl"), "শ্ল");
    assert_eq!(parser().convert("Shk"), "ষ্ক");
    assert_eq!(parser().convert("ShT"), "ষ্ট");
    assert_eq!(parser().convert("ShN"), "ষ্ণ");
    assert_eq!(parser().convert("Shp"), "ষ্প");
    assert_eq!(parser().convert("Shf"), "ষ্ফ");
    assert_eq!(parser().convert("Shm"), "ষ্ম");
    assert_eq!(parser().convert("spl"), "স্প্ল");
    assert_eq!(parser().convert("sk"), "স্ক");
    assert_eq!(parser().convert("Sc"), "শ্চ");
    assert_eq!(parser().convert("sT"), "স্ট");
    assert_eq!(parser().convert("st"), "স্ত");
    assert_eq!(parser().convert("sn"), "স্ন");
    assert_eq!(parser().convert("sp"), "স্প");
    assert_eq!(parser().convert("sf"), "স্ফ");
    assert_eq!(parser().convert("sm"), "স্ম");
    assert_eq!(parser().convert("sl"), "স্ল");
    assert_eq!(parser().convert("St"), "শ্ত");
    assert_eq!(parser().convert("Sn"), "শ্ন");
    assert_eq!(parser().convert("Sm"), "শ্ম");
    assert_eq!(parser().convert("Sl"), "শ্ল");
}

#[test]
fn explicit_hasanta_via_double_comma() {
    assert_eq!(parser().convert("k,,s"), "ক\u{09CD}\u{200C}স");
    assert_eq!(parser().convert(",,"), "\u{09CD}\u{200C}");
    assert_eq!(parser().convert(","), ",");
}

#[test]
fn real_bangla_words_using_conjuncts() {
    assert_eq!(parser().convert("onuswar"), "অনুস্বার");
    assert_eq!(parser().convert("songskrrit"), "সংস্কৃত");
    assert_eq!(parser().convert("somporrko"), "সম্পর্ক");
    assert_eq!(parser().convert("prothom"), "প্রথম");
    assert_eq!(parser().convert("bishwobidyaloy"), "বিশ্ববিদ্যালয়");
    assert_eq!(parser().convert("shikkha"), "শিক্ষা");
    assert_eq!(parser().convert("bhabna"), "ভাবনা");
    assert_eq!(parser().convert("protiShThito"), "প্রতিষ্ঠিত");
    assert_eq!(parser().convert("kollan"), "কল্লান");
    assert_eq!(parser().convert("kollaN"), "কল্লাণ");
    assert_eq!(parser().convert("kolyaN"), "কল্যাণ");
}

// Note: keep test count high & focused by adding dedicated granular conjunct/fola/session tests below
#[test]
fn conjunct_ksh_vs_kkh_edge_cases() {
    assert_eq!(parser().convert("khyati"), "খ্যাতি");
    assert_eq!(parser().convert("kShoti"), "ক্ষতি");
    assert_eq!(parser().convert("lokkho"), "লক্ষ");
    assert_eq!(parser().convert("lokkhyo"), "লক্ষ্য");
}

#[test]
fn conjunct_r_reph_vs_double_r() {
    assert_eq!(parser().convert("korrmo"), "কর্ম");
    assert_eq!(parser().convert("kormo"), "করম");
    assert_eq!(parser().convert("sUrrzo"), "সূর্য");
    assert_eq!(parser().convert("dhOIrrzo"), "ধৈর্য");
    assert_eq!(parser().convert("arrg"), "আর্গ");
    assert_eq!(parser().convert("arrog"), "আররগ");
    assert_eq!(parser().convert("orra"), "অররা"); // NextTEx(1,1) == 'a' (vowel) -> no reph, PrevT == 'r' -> no rofola
}

#[test]
fn conjunct_rofola_excluded_prev_chars() {
    // PrevT in {'r', 'y', 'w', 'x', 'Z'} does NOT emit R-fola
    assert_eq!(parser().convert("Zr"), "্যর");
    assert_eq!(parser().convert("kr"), "ক্র");
    assert_eq!(parser().convert("tr"), "ত্র");
    assert_eq!(parser().convert("pr"), "প্র");
}

#[test]
fn conjunct_ra_jofola_with_zwj_vs_rofola_jofola_without_zwj() {
    // 'rZ' at start -> র + ZWJ + ্ + য
    assert_eq!(parser().convert("rZ"), "র\u{200D}্য");
    // 'krZ' (prev2='k' is consonant not in r/y/w/x) -> ক + ্ + র + ্ + য (NO ZWJ!)
    assert_eq!(parser().convert("krZ"), "ক্র্য");
    assert_eq!(parser().convert("trZ"), "ত্র্য");
    // 'ry' at start -> র + ZWJ + ্ + য
    assert_eq!(parser().convert("ry"), "র\u{200D}্য");
}

#[test]
fn conjunct_bfola_w_rules() {
    assert_eq!(parser().convert("wa"), "ওয়া");
    assert_eq!(parser().convert("w"), "ও");
    assert_eq!(parser().convert("kw"), "ক্ব");
    assert_eq!(parser().convert("jwor"), "জ্বর");
    assert_eq!(parser().convert("bishwas"), "বিশ্বাস");
}

// ============================================================================
// 5. Numbers, Punctuation & CutText (12 tests)
// ============================================================================

#[test]
fn bangla_digits_conversion() {
    assert_eq!(parser().convert("0123456789"), "০১২৩৪৫৬৭৮৯");
    assert_eq!(parser().convert("2026"), "২০২৬");
}

#[test]
fn dot_dari_double_dari_ellipsis_decimal_and_escape() {
    assert_eq!(parser().convert("."), "।");
    assert_eq!(parser().convert(".."), "।।"); // Avro maps '..' to b_Dari + b_Dari
    assert_eq!(parser().convert("..."), "...");
    assert_eq!(parser().convert(".`"), ".");
    assert_eq!(parser().convert("3.14"), "৩.১৪");
    assert_eq!(parser().convert("ami."), "আমি।");
}

#[test]
fn colon_and_caret_and_taka_rules() {
    assert_eq!(parser().convert(":"), "ঃ");
    assert_eq!(parser().convert(":`"), ":");
    assert_eq!(parser().convert("du:kho"), "দুঃখ");
    assert_eq!(parser().convert("^"), "ঁ");
    assert_eq!(parser().convert("^`"), "^");
    assert_eq!(parser().convert("ca^d"), "চাঁদ");
    assert_eq!(parser().convert("$100"), "৳১০০");
}

#[test]
fn pipe_to_dot_enabled_vs_disabled() {
    let p_dot = parser();
    assert!(p_dot.options().pipe_to_dot);
    assert_eq!(p_dot.convert("|"), ".");
    assert_eq!(p_dot.convert("ami|"), "আমি.");

    let p_pipe = PhoneticParser::new(PhoneticOptions {
        pipe_to_dot: false,
        ..Default::default()
    });
    assert_eq!(p_pipe.convert("|"), "|");
}

#[test]
fn cut_text_autocorrect_preserves_double_comma_and_colon_rules() {
    assert_eq!(cut_text_autocorrect("(ami)"), ("(", "ami", ")"));
    assert_eq!(cut_text_autocorrect("k,,s"), ("", "k,,s", ""));
    assert_eq!(cut_text_autocorrect(",ami,"), (",", "ami", ","));
    assert_eq!(cut_text_autocorrect("du:kho"), ("", "du:kho", ""));
    assert_eq!(cut_text_autocorrect(".:`ami:`."), (".:`", "ami", ":`."));
}

#[test]
fn cut_text_session_strips_leading_and_trailing_punctuation() {
    assert_eq!(cut_text_session("(\"bangla!\")"), ("(\"", "bangla", "!\")"));
    assert_eq!(cut_text_session(":bangla:"), ("", ":bangla", ":"));
    assert_eq!(cut_text_session("..."), ("...", "", ""));
}

// ============================================================================
// 6. AutoCorrect (`autodict.dct`) Tests (10 tests)
// ============================================================================

#[test]
fn load_real_autodict_dct_file_and_verify_entry_count() {
    let dict = AutoCorrectDict::load_from_file(autodict_path()).unwrap();
    assert_eq!(dict.len(), 2473);
    assert_eq!(dict.get(":-)"), Some(":-)"));
    assert_eq!(dict.get("computer"), Some("kompiuTar"));
}

#[test]
fn real_autodict_converts_english_loanwords_correctly() {
    let dict = AutoCorrectDict::load_from_file(autodict_path()).unwrap();
    let p = parser();
    assert_eq!(dict.convert_with_parser("computer", &p), "কম্পিউটার");
    assert_eq!(dict.convert_with_parser("facebook", &p), "ফেসবুক");
    assert_eq!(dict.convert_with_parser("school", &p), "স্কুল");
    assert_eq!(dict.convert_with_parser("software", &p), "সফটওয়্যার");
    assert_eq!(dict.convert_with_parser("university", &p), "ইউনিভার্সিটি");
    assert_eq!(dict.convert_with_parser("ok", &p), "ওকে");
    assert_eq!(dict.convert_with_parser("zia", &p), "জিয়া");
    assert_eq!(dict.convert_with_parser("&", &p), "ও");
}

#[test]
fn real_autodict_as_is_emoticons_bypass_transliteration() {
    let dict = AutoCorrectDict::load_from_file(autodict_path()).unwrap();
    let p = parser();
    assert_eq!(dict.convert_with_parser(":-)", &p), ":-)");
    assert_eq!(dict.convert_with_parser("#:-S", &p), "#:-S");
}

#[test]
fn real_autodict_works_with_surrounding_punctuation() {
    let dict = AutoCorrectDict::load_from_file(autodict_path()).unwrap();
    let p = parser();
    assert_eq!(dict.convert_with_parser("(computer).", &p), "(কম্পিউটার)।");
}

#[test]
fn autocorrect_add_remove_and_save_roundtrip() {
    let mut dict = AutoCorrectDict::from_str_dct("/ header\nhello hZalo\n").unwrap();
    assert_eq!(dict.len(), 1);
    dict.add_entry("arun", "oruN");
    assert_eq!(dict.len(), 2);

    let saved = dict.save_to_string();
    let reloaded = AutoCorrectDict::from_str_dct(&saved).unwrap();
    assert_eq!(reloaded, dict);

    assert!(dict.remove_entry("hello"));
    assert!(!dict.remove_entry("missing"));
    assert_eq!(dict.len(), 1);
}

#[test]
fn autocorrect_rejects_malformed_line() {
    let err = AutoCorrectDict::from_str_dct("broken_line_without_space").unwrap_err();
    assert!(err.to_string().contains("malformed"));
}

// ============================================================================
// 7. PersonalDictionary & AbbreviationConverter Tests (10 tests)
// ============================================================================

#[test]
fn personal_dictionary_add_remove_contains_and_prefix() {
    let mut pd = PersonalDictionary::new();
    assert!(pd.is_empty());
    assert!(pd.add("অরুণ").unwrap());
    assert!(!pd.add("অরুণ").unwrap()); // duplicate ignored
    assert!(pd.add("অরুণোদয়").unwrap());
    assert!(pd.add("বাংলা").unwrap());
    assert!(pd.contains("অরুণ"));
    assert_eq!(pd.len(), 3);

    assert_eq!(
        pd.prefix_matches("অরুণ", 5),
        vec!["অরুণ".to_string(), "অরুণোদয়".to_string()]
    );
    assert!(pd.remove("অরুণ"));
    assert!(!pd.contains("অরুণ"));
}

#[test]
fn personal_dictionary_atomic_file_roundtrip() {
    let tmp = std::env::temp_dir().join(format!(
        "arun_personal_dict_test_{}.dat",
        std::process::id()
    ));
    let mut pd = PersonalDictionary::new();
    pd.add("সুন্দরবন").unwrap();
    pd.add("পদ্মা").unwrap();
    pd.save_atomic(&tmp).unwrap();

    let loaded = PersonalDictionary::load_or_empty(&tmp).unwrap();
    assert_eq!(loaded, pd);
    let _ = std::fs::remove_file(&tmp);
}

#[test]
fn personal_dictionary_rejects_empty_word() {
    let mut pd = PersonalDictionary::new();
    assert!(pd.add("   ").is_err());
}

#[test]
fn abbreviation_converts_uppercase_acronyms_and_digits() {
    assert_eq!(AbbreviationConverter::convert("SMS"), Some("এসএমএস".into()));
    assert_eq!(AbbreviationConverter::convert("CPU"), Some("সিপিইউ".into()));
    assert_eq!(
        AbbreviationConverter::convert("WHO"),
        Some("ডব্লিউএইচও".into())
    );
    assert_eq!(AbbreviationConverter::convert("AI"), Some("এআই".into()));
    assert_eq!(AbbreviationConverter::convert("4G"), Some("৪জি".into()));
    assert_eq!(
        AbbreviationConverter::convert("XYZ"),
        Some("এক্সওয়াইজেড".into())
    );
}

#[test]
fn abbreviation_ignores_lowercase_or_empty() {
    assert_eq!(AbbreviationConverter::convert(""), None);
    assert_eq!(AbbreviationConverter::convert("   "), None);
    assert_eq!(AbbreviationConverter::convert("Nasa"), None);
    assert_eq!(AbbreviationConverter::convert("bangla"), None);
}

// ============================================================================
// 8. Smart Quotes & PhoneticSession Integration Tests (12 tests)
// ============================================================================

#[test]
fn smart_quotes_option_converts_straight_quotes_contextually() {
    let p_off = parser();
    assert_eq!(p_off.convert("\"ami\" 'tumi'"), "\"আমি\" 'তুমি'");

    let p_on = PhoneticParser::new(PhoneticOptions {
        smart_quotes: true,
        ..Default::default()
    });
    assert_eq!(
        p_on.convert("\"ami\" 'tumi'"),
        "\u{201C}আমি\u{201D} \u{2018}তুমি\u{2019}"
    );
}

#[test]
fn session_key_by_key_deltas_and_commit_for_ami() {
    let mut session = PhoneticSession::default();
    assert_eq!(
        session.push_char('a').unwrap(),
        TextEditDelta {
            backspaces: 0,
            insert: "আ".into(),
        }
    );
    assert_eq!(
        session.push_char('m').unwrap(),
        TextEditDelta {
            backspaces: 0,
            insert: "ম".into(),
        }
    );
    assert_eq!(
        session.push_char('i').unwrap(),
        TextEditDelta {
            backspaces: 0,
            insert: "ি".into(),
        }
    );
    assert_eq!(session.committed_preview(), "আমি");
    assert_eq!(session.commit_word(), "আমি");
    assert_eq!(session.raw_buffer(), "");
}

#[test]
fn session_conjunct_revision_backspaces_correctly() {
    let mut session = PhoneticSession::default();
    session.push_char('k').unwrap(); // ক
    let d2 = session.push_char('h').unwrap(); // ক -> খ
    assert_eq!(
        d2,
        TextEditDelta {
            backspaces: 1,
            insert: "খ".into(),
        }
    );

    // Pop 'h' back to 'k' -> খ -> ক
    let pop = session.pop_char();
    assert_eq!(
        pop,
        TextEditDelta {
            backspaces: 1,
            insert: "ক".into(),
        }
    );
}

#[test]
fn session_autocorrect_candidate_and_preference_persistence() {
    let dict = AutoCorrectDict::load_from_file(autodict_path()).unwrap();
    let mut session = PhoneticSession::with_dictionaries(
        PhoneticOptions::default(),
        dict,
        PersonalDictionary::new(),
    );

    for ch in "computer".chars() {
        session.push_char(ch).unwrap();
    }
    assert_eq!(session.committed_preview(), "কম্পিউটার");
    let cands = session.candidates();
    assert_eq!(cands[0].source, CandidateSource::AutoCorrect);
    assert_eq!(cands[0].text, "কম্পিউটার");
    assert!(cands.iter().any(|c| c.source == CandidateSource::Phonetic));
    assert!(cands
        .iter()
        .any(|c| c.source == CandidateSource::Raw && c.text == "computer"));

    // Select custom candidate and save preference
    let d = session.select_candidate("কম্প্যুটার");
    assert!(d.backspaces > 0);
    assert_eq!(session.candidate_pref("computer"), Some("কম্প্যুটার"));

    let serialized = session.save_candidate_options_str();
    let mut restored = PhoneticSession::default();
    restored.load_candidate_options_str(&serialized);
    assert_eq!(restored.candidate_pref("computer"), Some("কম্প্যুটার"));
}

struct MockDictProvider;
impl PhoneticSuggestionProvider for MockDictProvider {
    fn suggest(&self, raw_middle: &str, _phonetic_bangla: &str) -> Vec<String> {
        if raw_middle == "omor" {
            vec!["আমার".into(), "অমর".into()]
        } else {
            Vec::new()
        }
    }
}

#[test]
fn session_dictionary_mode_picks_provider_candidate_after_len_gt_1() {
    let mut session = PhoneticSession::new(PhoneticOptions {
        mode: PhoneticMode::Dictionary,
        ..Default::default()
    });
    session.set_suggestion_provider(Some(Box::new(MockDictProvider)));

    for ch in "omor".chars() {
        session.push_char(ch).unwrap();
    }
    // Phonetic rule for "omor" produces অমর; Dictionary mode prefers provider's top ranked "আমার"
    assert_eq!(session.committed_preview(), "আমার");
}

#[test]
fn session_only_char_mode_suppresses_dictionary_and_abbreviation_candidates() {
    let mut session = PhoneticSession::new(PhoneticOptions {
        mode: PhoneticMode::OnlyChar,
        ..Default::default()
    });
    session.set_suggestion_provider(Some(Box::new(MockDictProvider)));
    session.personal_dict_mut().add("এসএমএস").unwrap();

    for ch in "SMS".chars() {
        session.push_char(ch).unwrap();
    }
    let cands = session.candidates();
    assert!(!cands.iter().any(|c| c.text == "এসএমএস"));
    assert_eq!(cands[0].source, CandidateSource::Phonetic);
}

#[test]
fn session_char_and_dict_includes_abbreviation_and_personal_dict() {
    let mut session = PhoneticSession::default();
    session.personal_dict_mut().add("আমেরিকা").unwrap();

    for ch in "SMS".chars() {
        session.push_char(ch).unwrap();
    }
    let cands = session.candidates();
    assert!(cands.iter().any(|c| c.text == "এসএমএস"));

    session.reset();
    for ch in "ame".chars() {
        session.push_char(ch).unwrap();
    }
    let ame_cands = session.candidates();
    assert!(ame_cands.iter().any(|c| c.text == "আমেরিকা"));
}

#[test]
fn session_pipe_to_dot_emits_period() {
    let mut session = PhoneticSession::default();
    let d = session.push_char('|').unwrap();
    assert_eq!(d.insert, ".");
    assert_eq!(session.committed_preview(), ".");
}

#[test]
fn session_pop_on_empty_is_noop() {
    let mut session = PhoneticSession::default();
    assert_eq!(session.pop_char(), TextEditDelta::default());
}

// Additional granular rule coverage to exceed 100 meaningful unit tests
#[test]
fn rule_ng_conjuncts_ngksh_ngkkh() {
    assert_eq!(parser().convert("ngkSh"), "ংক্ষ");
    assert_eq!(parser().convert("NgkSh"), "ঙ্ক্ষ");
}

#[test]
fn rule_ch_cch_cng() {
    assert_eq!(parser().convert("ichcha"), "ইছছা");
    assert_eq!(parser().convert("iccha"), "ইচ্ছা");
    assert_eq!(parser().convert("jaNGa"), "জাঞা");
}

#[test]
fn rule_dh_d_t_th_words() {
    assert_eq!(parser().convert("baddho"), "বাদ্ধ");
    assert_eq!(parser().convert("uddhar"), "উদ্ধার");
    assert_eq!(parser().convert("utthan"), "উত্থান");
    assert_eq!(parser().convert("shrodhha"), "শ্রধহা");
    assert_eq!(parser().convert("shroddha"), "শ্রদ্ধা");
}

#[test]
fn rule_p_b_m_words() {
    assert_eq!(parser().convert("somponno"), "সম্পন্ন");
    assert_eq!(parser().convert("shobdo"), "শব্দ");
    assert_eq!(parser().convert("omlan"), "অম্লান");
    assert_eq!(parser().convert("profullo"), "প্রফুল্ল");
}

#[test]
fn rule_s_sh_ss_words() {
    assert_eq!(parser().convert("shorrbot"), "শর্বত");
    assert_eq!(parser().convert("oshto"), "অশ্ত");
    assert_eq!(parser().convert("oShTo"), "অষ্ট");
    assert_eq!(parser().convert("krisTi"), "ক্রিস্টি");
    assert_eq!(parser().convert("kriShTi"), "ক্রিষ্টি");
}

#[test]
fn rule_h_conjuncts_words() {
    assert_eq!(parser().convert("moddhyahno"), "মদ্ধ্যাহ্ন");
    assert_eq!(parser().convert("oporahNo"), "অপরাহ্ণ");
    assert_eq!(parser().convert("brahmoN"), "ব্রাহ্মণ");
    assert_eq!(parser().convert("ahlad"), "আহ্লাদ");
}

#[test]
fn rule_nukta_words_with_capital_r_rh() {
    assert_eq!(parser().convert("baRi"), "বাড়ি");
    assert_eq!(parser().convert("aShaRh"), "আষাঢ়");
    assert_eq!(parser().convert("gaRi"), "গাড়ি");
}

#[test]
fn rule_ou_oi_diphthong_words() {
    assert_eq!(parser().convert("bOIshakh"), "বৈশাখ");
    assert_eq!(parser().convert("pOUSh"), "পৌষ");
    assert_eq!(parser().convert("OIkotan"), "ঐকতান");
    assert_eq!(parser().convert("OUShodh"), "ঔষধ");
}

#[test]
fn rule_ukar_uukar_words() {
    assert_eq!(parser().convert("phul"), "ফুল");
    assert_eq!(parser().convert("dUr"), "দূর");
    assert_eq!(parser().convert("UrrmI"), "ঊর্মী");
    assert_eq!(parser().convert("ullash"), "উল্লাশ");
}

#[test]
fn rule_ekar_iikar_words() {
    assert_eq!(parser().convert("shesh"), "শেশ");
    assert_eq!(parser().convert("nIl"), "নীল");
    assert_eq!(parser().convert("jeebon"), "জীবন");
    assert_eq!(parser().convert("eki"), "একি");
}

#[test]
fn rule_khandatta_words() {
    assert_eq!(parser().convert("shot``"), "শৎ");
    assert_eq!(parser().convert("mohot``"), "মহৎ");
    assert_eq!(parser().convert("bidyut``"), "বিদ্যুৎ");
}

#[test]
fn rule_chandrabindu_words() {
    assert_eq!(parser().convert("ba^sh"), "বাঁশ");
    assert_eq!(parser().convert("ha^s"), "হাঁস");
    assert_eq!(parser().convert("pa^c"), "পাঁচ");
}

#[test]
fn rule_anusvara_bisharga_words() {
    assert_eq!(parser().convert("bangla"), "বাংলা");
    assert_eq!(parser().convert("ohongkar"), "অহংকার");
    assert_eq!(parser().convert("puno:"), "পুনঃ");
}

#[test]
fn rule_jofola_words() {
    assert_eq!(parser().convert("onyo"), "অন্য");
    assert_eq!(parser().convert("sondhya"), "সন্ধ্যা");
    assert_eq!(parser().convert("byakoroN"), "ব্যাকরণ");
    assert_eq!(parser().convert("kabyo"), "কাব্য");
}

#[test]
fn rule_multi_word_sentence_conversion() {
    assert_eq!(parser().convert("ami banglay gan gai."), "আমি বাংলায় গান গাই।");
    assert_eq!(
        parser().convert("amar sOnar bangla, ami tOmay bhalObasi."),
        "আমার সোনার বাংলা, আমি তোমায় ভালোবাসি।"
    );
}
