//! レイヴンビーク（ダークサムスの2番目のカラー = 内部値1）用プラグイン（raven_beak）
//!
//! 基本性能:
//!   - 大きさ1.2倍 / 空中ジャンプが何回でもできる（CPUはステージより下にいるときだけ）
//!   - ダメージが100%を超えると、全身が青い炎に包まれる（倒されるまで続く）
//!   - 連続で攻撃を受け続けた時間が1.4秒になると、無敵の残像を残して緊急離脱
//!   - 空中回避の無敵が終わる少し前から0.2秒、透明になって無敵 / 地上の前後回避が2倍速（回避の間ずっと無敵）
//!   - 横強・上強・空N・空後・下スマの蹴りが当たると、斬撃の追加ダメージ
//!
//! 技:
//!   下B : ボムの代わりに、6方向の弾が回りながら広がる弾幕（3回）
//!   下強: 青い爆発が、前へまっすぐ連鎖していく
//!   上強: 足を下ろした瞬間に、下強と同じ連鎖する爆発
//!   空前: 小爆発に合わせて、チャージショットの見た目の弾を前へ何発も撃つ
//!   横スマ: 遅めで強い爆発が4回連鎖（遠くほど大きい）
//!   空下: 真下へ大きなチャージショット（メテオ）
//!   下スマ: すぐ近くに敵がいると、その横へ移動してから振る（上の敵には効かない）
//!
//! CPUが使うときだけ:
//!   - 空中で何もしていないとき、攻撃に85%で空中回避 / 地上では85%でジャストシールド
//!   - 空中で落ちているとき、離れた敵がいると、空前でけん制する / 真下のほうに敵がいると、40%で空下
//!   - ときどき「ブリンク強襲」: 今いる場所と敵の背後に交互に現れて（分身に見える）、敵の背後へ瞬間移動して殴る。
//!     敵が空中にいれば空中に出る。元いた場所には青い炎の残像。青い炎のときは分身が1体増え、合図も短くなる

#![allow(non_snake_case)]

use smash::app::{self, lua_bind::*, sv_battle_object};
use smash::hash40;
use smash::lib::lua_const::*;
use smash::lua2cpp::{L2CFighterCommon, L2CWeaponCommon};
use smash::phx::{Hash40, Vector2f, Vector3f};
use smash_script::*;
use smashline::*;

// ===== 調整用の数字 =====
const RAVEN_COLOR: i32 = 1;
const SCALE: f32 = 1.2;
const SETUP_FRAMES: i32 = 120;

/// 青い炎: このダメージを超えると燃え始める（倒されるまで続く）
const BURN_FROM: f32 = 100.0;
const AURA_EFFECT: &str = "samusd_win3_aura";
/// 炎をくっつける体の骨と大きさ（アピールの演出と同じ骨）
const AURA_BONES: [(&str, f32); 9] = [
    ("hip", 2.5), ("clavicler", 2.0), ("claviclel", 2.0), ("kneer", 1.7), ("kneel", 1.7),
    ("footr", 2.1), ("footl", 2.1), ("armr", 1.9), ("arml", 1.9),
];

/// 下強・上強: 連鎖する爆発
const CHAIN_COUNT: i32 = 6;
const CHAIN_FIRST: f32 = 18.0; // 最初の爆発の位置（前方）
const CHAIN_STEP: f32 = 15.0; // 爆発どうしの間隔
const CHAIN_GAP: i32 = 5; // 次の爆発までのフレーム
const CHAIN_DAMAGE: f32 = 5.0;
const CHAIN_SIZE: f32 = 9.0;
const CHAIN_EFFECT: &str = "samusd_atk_bomb";

/// ビーム弾の見た目の候補（見比べモード）。弾を撃つたびに次の候補へ。頭の上の光の数 = 番号
/// (エフェクトの名前, 大きさ)
///   チャージショットの弾そのものの見た目は、演出データに名前が出てこないので、名前を推測した候補も入れている
///   （名前がちがうと何も出ない）
const SHOT_CANDIDATES: [(&str, f32); 5] = [
    ("samusd_cshot_bullet", 0.4),
    ("samusd_cshot_bullet_sub", 0.4),
    ("samusd_cshot_shot", 0.8),
    ("samusd_gbeam_flash_01", 0.8),
    ("samusd_cshot_hold", 0.25),
];
const SHOT_COMPARE_MODE: bool = false;
const SHOT_PICK: usize = 0; // 空前の弾（1番: チャージショットの弾）
const DOWNB_PICK: usize = 3; // 下Bの弾（4番: グラップリングビームの光）
const DOWNB_SCALE_MUL: f32 = 1.3;
/// 空下: 真下へ大きなチャージショット（メテオ）
const DAIR_SHOT_SCALE: f32 = 1.0;
const DAIR_SHOT_SPEED: f32 = 4.0;
const DAIR_SHOT_LIFE: i32 = 60;
const DAIR_SHOT_DAMAGE: f32 = 12.0;
/// 横スマ: 連鎖する爆発（遅めで強く、遠くほど大きい）
const FSMASH_CHAIN: [(f32, f32, f32); 4] = [(10.0, 9.0, 1.3), (11.0, 11.0, 1.6), (12.0, 13.0, 1.9), (14.0, 16.0, 2.3)]; // (ダメージ, 大きさ, 見た目の大きさ)
const FSMASH_GAP: i32 = 9;
const FSMASH_STEP: f32 = 20.0;
const FSMASH_KBG: i32 = 90;
const FSMASH_BKB: i32 = 50;
/// CPU: 空中で真下のほうに敵がいるとき、この確率で空下
const CPU_DAIR_CHANCE: f32 = 0.4;
const CPU_DAIR_WIDTH: f32 = 30.0;
const CPU_DAIR_DEPTH: f32 = 20.0;
const SHOT_SPEED: f32 = 3.5;
const SHOT_LIFE: i32 = 45;
const SHOT_DAMAGE: f32 = 3.0;
/// 下B: 6方向の弾が、出た場所を中心に回りながら広がる（Trevenant の空Nと同じ動き）。何回か出す
const DOWNB_WAVES: i32 = 3;
const DOWNB_WAVE_GAP: i32 = 40;
const DOWNB_GROW: f32 = 1.4; // 1フレームに広がる量
const DOWNB_SPIN: f32 = 1.5; // 1フレームに回る角度（度）
const DOWNB_DAMAGE: f32 = 4.0;
const DOWNB_LIFE: i32 = 120;
/// 空中回避: このフレームから透明で無敵になる（回避の無敵が終わる少し前）
const AIR_DODGE_HIDE_FROM: f32 = 24.0;

/// 蹴りの追加ダメージ（斬撃）
const KICK_SLASH_DAMAGE: f32 = 4.0;
/// 下スマ: この距離の中に敵がいたら、その横へ移動する
const DSMASH_REACH_X: f32 = 40.0;
const DSMASH_REACH_Y: f32 = 15.0;
const DSMASH_SIDE: f32 = 12.0;
/// 緊急離脱: 連続で攻撃を受け続けた時間がこれを超えたら（84 = 1.4秒）。攻撃の間があいても、この時間以内なら続いているとみなす
const ESCAPE_AFTER: i32 = 84;
const ESCAPE_GAP: i32 = 30;
const ESCAPE_DIST: f32 = 60.0;
const ESCAPE_INVINCIBLE: i32 = 40;
/// 空中回避: 透明で無敵になる時間（12 = 0.2秒）
const AIR_DODGE_HIDE: i32 = 12;
/// 地上の前後回避の速さ
const ROLL_RATE: f32 = 2.0;
/// CPU: 空中で落ちているとき、これより離れた敵に空前でけん制する（1フレームごとの確率）
const CPU_FAIR_RANGE: f32 = 60.0;
const CPU_FAIR_CHANCE: f32 = 0.04;
const CPU_FAIR_COOLDOWN: i32 = 60;

/// CPUの動き
const CPU_AIR_DODGE_CHANCE: f32 = 0.85;
const CPU_PARRY_CHANCE: f32 = 0.85;
const CPU_THREAT_RANGE: f32 = 50.0;
const CPU_DODGE_COOLDOWN: i32 = 30;
/// ブリンク強襲: だいたいこのフレームに1回、合図を出す（480 = 8秒）。合図の瞬間に動ける状態でなければ捨てる
const BLINK_EVERY: f32 = 480.0;
const BLINK_TELL: i32 = 15; // 分身に見える時間（合図）
const BLINK_TELL_BURNING: i32 = 9; // 青い炎のとき
const BLINK_BEHIND: f32 = 18.0; // 敵の背後のどれだけ後ろに出るか
const BLINK_DAMAGE: f32 = 12.0;
const BLINK_KBG: i32 = 80;
const BLINK_BKB: i32 = 45;
const DECOY_TIME: i32 = 40; // 元いた場所に残る残像の時間

const REMOTE_ATTACK_IDS: [u64; 4] = [4, 5, 6, 7];
// ========================

extern "C" {
    #[link_name = "\u{1}_ZN3lib9SingletonIN3app14FighterManagerEE9instance_E"]
    static FIGHTER_MANAGER: *mut app::FighterManager;
}

static mut SETUP_T: [i32; 8] = [0; 8];
static mut PREV_ST: [i32; 8] = [-1; 8];
static mut PREV_MOTION: [u64; 8] = [0; 8];
static mut RAND_STATE: u32 = 0x1357_9bdf;
static mut REMOTE_NEXT: [usize; 8] = [0; 8];
static mut REMOTE_CLEAR: [[i32; 4]; 8] = [[0; 4]; 8];

static mut BURNING: [bool; 8] = [false; 8];
static mut AURA_EFF: [[u32; 9]; 8] = [[0; 9]; 8];

static mut CHAIN_DONE: [bool; 8] = [false; 8]; // この下強・上強で、もう連鎖を出したか
const MAX_CHAIN: usize = 24;
static mut CH_ON: [[bool; MAX_CHAIN]; 8] = [[false; MAX_CHAIN]; 8];
static mut CH_WAIT: [[i32; MAX_CHAIN]; 8] = [[0; MAX_CHAIN]; 8];
static mut CH_X: [[f32; MAX_CHAIN]; 8] = [[0.0; MAX_CHAIN]; 8];
static mut CH_Y: [[f32; MAX_CHAIN]; 8] = [[0.0; MAX_CHAIN]; 8];

static mut FAIR_PREV_HIT: [bool; 8] = [false; 8];
const MAX_SHOTS: usize = 48;
static mut SH_ON: [[bool; MAX_SHOTS]; 8] = [[false; MAX_SHOTS]; 8];
static mut SH_X: [[f32; MAX_SHOTS]; 8] = [[0.0; MAX_SHOTS]; 8];
static mut SH_Y: [[f32; MAX_SHOTS]; 8] = [[0.0; MAX_SHOTS]; 8];
static mut SH_VX: [[f32; MAX_SHOTS]; 8] = [[0.0; MAX_SHOTS]; 8];
static mut SH_VY: [[f32; MAX_SHOTS]; 8] = [[0.0; MAX_SHOTS]; 8];
static mut SH_DMG: [[f32; MAX_SHOTS]; 8] = [[0.0; MAX_SHOTS]; 8];
static mut SH_LIFE: [[i32; MAX_SHOTS]; 8] = [[0; MAX_SHOTS]; 8];
static mut SH_CAND: [[usize; MAX_SHOTS]; 8] = [[0; MAX_SHOTS]; 8];
static mut SH_WAIT: [[i32; MAX_SHOTS]; 8] = [[0; MAX_SHOTS]; 8];
static mut SH_SPIRAL: [[bool; MAX_SHOTS]; 8] = [[false; MAX_SHOTS]; 8];
static mut SH_CX: [[f32; MAX_SHOTS]; 8] = [[0.0; MAX_SHOTS]; 8];
static mut SH_CY: [[f32; MAX_SHOTS]; 8] = [[0.0; MAX_SHOTS]; 8];
static mut SH_R: [[f32; MAX_SHOTS]; 8] = [[0.0; MAX_SHOTS]; 8];
static mut SH_ANG: [[f32; MAX_SHOTS]; 8] = [[0.0; MAX_SHOTS]; 8];
static mut SH_DANG: [[f32; MAX_SHOTS]; 8] = [[0.0; MAX_SHOTS]; 8];
static mut SPIN_DIR: [f32; 8] = [1.0; 8];
static mut HIDE_DONE: [bool; 8] = [false; 8];
static mut FAIR_STARTED: [bool; 8] = [false; 8];
static mut LAST_SHOT: [usize; 8] = [0; 8];
static mut SH_ANGLE: [[u64; MAX_SHOTS]; 8] = [[361; MAX_SHOTS]; 8];
static mut SH_KBG: [[i32; MAX_SHOTS]; 8] = [[40; MAX_SHOTS]; 8];
static mut SH_BKB: [[i32; MAX_SHOTS]; 8] = [[25; MAX_SHOTS]; 8];
static mut SH_SCALE_MUL: [[f32; MAX_SHOTS]; 8] = [[1.0; MAX_SHOTS]; 8];
static mut SH_RANGE: [[f32; MAX_SHOTS]; 8] = [[9.0; MAX_SHOTS]; 8];
static mut CH_DMG: [[f32; MAX_CHAIN]; 8] = [[0.0; MAX_CHAIN]; 8];
static mut CH_SIZE: [[f32; MAX_CHAIN]; 8] = [[0.0; MAX_CHAIN]; 8];
static mut CH_SCALE: [[f32; MAX_CHAIN]; 8] = [[1.3; MAX_CHAIN]; 8];
static mut CH_KBG: [[i32; MAX_CHAIN]; 8] = [[60; MAX_CHAIN]; 8];
static mut CH_BKB: [[i32; MAX_CHAIN]; 8] = [[40; MAX_CHAIN]; 8];
static mut DAIR_DONE: [bool; 8] = [false; 8];
static mut CPU_PENDING_MOTION: [u64; 8] = [0; 8];
static mut CPU_PENDING_T: [i32; 8] = [0; 8];
static mut CPU_BELOW_PREV: [bool; 8] = [false; 8];
static mut CAND_NOW: [usize; 8] = [0; 8];
static mut KICK_DONE: [bool; 8] = [false; 8];
static mut HIT_STREAK: [i32; 8] = [0; 8];
static mut HIT_GAP: [i32; 8] = [0; 8];
static mut ESC_T: [i32; 8] = [0; 8];
static mut HIDE_T: [i32; 8] = [0; 8];
static mut PREV_ROLL: [bool; 8] = [false; 8];
static mut CPU_FAIR_COOL: [i32; 8] = [0; 8];
static mut SH_T: [[i32; MAX_SHOTS]; 8] = [[0; MAX_SHOTS]; 8];
static mut SH_EFF: [[u32; MAX_SHOTS]; 8] = [[0; MAX_SHOTS]; 8];

static mut CPU_THREAT_PREV: [bool; 8] = [false; 8];
static mut CPU_HITBOX_PREV: [bool; 8] = [false; 8];
static mut CPU_DODGE_COOL: [i32; 8] = [0; 8];

static mut BLINK_T: [i32; 8] = [0; 8]; // 残りの合図フレーム（0 = していない）
static mut BLINK_POS: [[(f32, f32); 3]; 8] = [[(0.0, 0.0); 3]; 8];
static mut BLINK_N: [usize; 8] = [0; 8];
static mut BLINK_LR: [f32; 8] = [1.0; 8];
static mut DECOY_T: [i32; 8] = [0; 8];
static mut BLINK_AIR: [bool; 8] = [false; 8];
static mut DECOY_EFF: [u32; 8] = [0; 8];

unsafe fn rand01() -> f32 {
    RAND_STATE = RAND_STATE.wrapping_mul(1103515245).wrapping_add(12345);
    ((RAND_STATE >> 16) & 0x7FFF) as f32 / 32767.0
}

unsafe fn fighter_count() -> i32 {
    if FIGHTER_MANAGER.is_null() {
        return 0;
    }
    (FighterManager::entry_count(FIGHTER_MANAGER) as i32).min(8)
}

unsafe fn fighter_at(i: i32) -> Option<*mut app::BattleObjectModuleAccessor> {
    if i < 0 || i >= 8 {
        return None;
    }
    let id = app::Fighter::get_id_from_entry_id(i);
    if !sv_battle_object::is_active(id) {
        return None;
    }
    let b = sv_battle_object::module_accessor(id);
    if b.is_null() { None } else { Some(b) }
}

unsafe fn is_enemy(e: usize, i: i32, t: *mut app::BattleObjectModuleAccessor) -> bool {
    if i as usize == e {
        return false;
    }
    if let Some(me) = fighter_at(e as i32) {
        if TeamModule::team_no(t) == TeamModule::team_no(me) {
            return false;
        }
    }
    let st = StatusModule::status_kind(t);
    st != *FIGHTER_STATUS_KIND_DEAD && st != *FIGHTER_STATUS_KIND_STANDBY
}

unsafe fn is_cpu(e: usize) -> bool {
    if FIGHTER_MANAGER.is_null() {
        return false;
    }
    let info = FighterManager::get_fighter_information(FIGHTER_MANAGER, app::FighterEntryID(e as i32));
    !info.is_null() && FighterInformation::is_operation_cpu(info)
}

unsafe fn wall_hit(boma: *mut app::BattleObjectModuleAccessor, x: f32, y: f32, dx: f32, dy: f32) -> bool {
    (GroundModule::ray_check(boma, &Vector2f { x, y }, &Vector2f { x: dx, y: dy }, true) as u64) != 0
}

unsafe fn effect_at(boma: *mut app::BattleObjectModuleAccessor, name: &str, x: f32, y: f32, scale: f32) -> u32 {
    EffectModule::req(boma, Hash40::new(name), &Vector3f { x, y, z: 0.0 }, &Vector3f { x: 0.0, y: 0.0, z: 0.0 }, scale, 0, -1, false, 0) as u32
}

/// 離れた場所に攻撃判定を出す（2フレーム後に消える）。ファイターの大きさで拡大される分を割って渡す
unsafe fn remote_attack(fighter: &mut L2CFighterCommon, e: usize, x: f32, y: f32, damage: f32, angle: u64, kbg: i32, bkb: i32, size: f32) {
    let boma = fighter.module_accessor;
    let slot = REMOTE_NEXT[e] % REMOTE_ATTACK_IDS.len();
    REMOTE_NEXT[e] += 1;
    REMOTE_CLEAR[e][slot] = 2;
    let s = PostureModule::scale(boma).max(0.1);
    let lr = PostureModule::lr(boma);
    let px = PostureModule::pos_x(boma);
    let py = PostureModule::pos_y(boma);
    macros::ATTACK(
        fighter, REMOTE_ATTACK_IDS[slot], 0, Hash40::new("top"), damage, angle, kbg, 0, bkb, size / s,
        0.0, (y - py) / s, (x - px) * lr / s, None, None, None,
        1.0, 1.0, *ATTACK_SETOFF_KIND_OFF, *ATTACK_LR_CHECK_POS, false, 0, 0.0, 0,
        false, false, false, false, true,
        *COLLISION_SITUATION_MASK_GA, *COLLISION_CATEGORY_MASK_ALL, *COLLISION_PART_MASK_ALL, false,
        Hash40::new("collision_attr_fire"), *ATTACK_SOUND_LEVEL_M, *COLLISION_SOUND_ATTR_FIRE, *ATTACK_REGION_BOMB,
    );
}

unsafe fn clear_remote_attacks(boma: *mut app::BattleObjectModuleAccessor, e: usize) {
    for slot in 0..REMOTE_ATTACK_IDS.len() {
        if REMOTE_CLEAR[e][slot] > 0 {
            REMOTE_CLEAR[e][slot] -= 1;
            if REMOTE_CLEAR[e][slot] == 0 {
                AttackModule::clear(boma, REMOTE_ATTACK_IDS[slot] as i32, false);
            }
        }
    }
}

unsafe fn nearest_enemy(e: usize, x: f32, y: f32) -> Option<*mut app::BattleObjectModuleAccessor> {
    let mut best = None;
    let mut best_d = f32::MAX;
    for i in 0..fighter_count() {
        if let Some(tb) = fighter_at(i) {
            if !is_enemy(e, i, tb) {
                continue;
            }
            let d = (PostureModule::pos_x(tb) - x).powi(2) + (PostureModule::pos_y(tb) - y).powi(2);
            if d < best_d {
                best_d = d;
                best = Some(tb);
            }
        }
    }
    best
}

unsafe fn any_hitbox(boma: *mut app::BattleObjectModuleAccessor) -> bool {
    for id in 0..4 {
        if AttackModule::is_attack(boma, id, false) {
            return true;
        }
    }
    false
}

// ---- 青い炎 ----
/// 体の骨にくっつけて出す（骨について動く）。消えていたら出し直す
unsafe fn update_aura(boma: *mut app::BattleObjectModuleAccessor, e: usize) {
    let zero = Vector3f { x: 0.0, y: 0.0, z: 0.0 };
    for (k, (bone, sc)) in AURA_BONES.iter().enumerate() {
        let h = AURA_EFF[e][k];
        if h == 0 || !EffectModule::is_exist_effect(boma, h) {
            // 骨について動く出し方（req_follow）
            AURA_EFF[e][k] = EffectModule::req_follow(boma, Hash40::new(AURA_EFFECT), Hash40::new(bone), &zero, &zero, *sc, true, 0, 0, 0, 0, 0, true, true) as u32;
        }
    }
}

unsafe fn kill_aura(boma: *mut app::BattleObjectModuleAccessor, e: usize) {
    for k in 0..AURA_BONES.len() {
        if AURA_EFF[e][k] != 0 {
            EffectModule::kill(boma, AURA_EFF[e][k], false, false);
            AURA_EFF[e][k] = 0;
        }
    }
}

// ---- 連鎖する爆発 ----
unsafe fn start_chain(boma: *mut app::BattleObjectModuleAccessor, e: usize) {
    let mut list = [(0.0f32, 0.0f32, 0.0f32, 0i32, 0i32, 0.0f32, 0i32); 8];
    for n in 0..(CHAIN_COUNT as usize).min(8) {
        list[n] = (CHAIN_FIRST + n as f32 * CHAIN_STEP, CHAIN_DAMAGE, CHAIN_SIZE, 60, 40, 1.3, n as i32 * CHAIN_GAP);
    }
    queue_chain(boma, e, &list[..(CHAIN_COUNT as usize).min(8)]);
}

/// 横スマ: 遅めで強く、遠くほど大きい爆発を4回
unsafe fn start_fsmash_chain(boma: *mut app::BattleObjectModuleAccessor, e: usize) {
    let mut list = [(0.0f32, 0.0f32, 0.0f32, 0i32, 0i32, 0.0f32, 0i32); 4];
    for (n, (dmg, size, sc)) in FSMASH_CHAIN.iter().enumerate() {
        list[n] = (CHAIN_FIRST + n as f32 * FSMASH_STEP, *dmg, *size, FSMASH_KBG, FSMASH_BKB, *sc, n as i32 * FSMASH_GAP);
    }
    queue_chain(boma, e, &list);
}

/// (前方の距離, ダメージ, 大きさ, KBG, BKB, 見た目の大きさ, 待ちフレーム)
unsafe fn queue_chain(boma: *mut app::BattleObjectModuleAccessor, e: usize, list: &[(f32, f32, f32, i32, i32, f32, i32)]) {
    let s = PostureModule::scale(boma);
    let lr = PostureModule::lr(boma);
    let x = PostureModule::pos_x(boma);
    let y = PostureModule::pos_y(boma) + 3.0 * s;
    let mut n = 0;
    for k in 0..MAX_CHAIN {
        if n >= list.len() {
            break;
        }
        if CH_ON[e][k] {
            continue;
        }
        let (dist, dmg, size, kbg, bkb, sc, wait) = list[n];
        CH_ON[e][k] = true;
        CH_WAIT[e][k] = wait + 1;
        CH_X[e][k] = x + lr * dist * s;
        CH_Y[e][k] = y;
        CH_DMG[e][k] = dmg;
        CH_SIZE[e][k] = size;
        CH_KBG[e][k] = kbg;
        CH_BKB[e][k] = bkb;
        CH_SCALE[e][k] = sc;
        n += 1;
    }
}

unsafe fn update_chain(fighter: &mut L2CFighterCommon, e: usize) {
    let boma = fighter.module_accessor;
    for k in 0..MAX_CHAIN {
        if !CH_ON[e][k] {
            continue;
        }
        CH_WAIT[e][k] -= 1;
        if CH_WAIT[e][k] > 0 {
            continue;
        }
        CH_ON[e][k] = false;
        let (x, y) = (CH_X[e][k], CH_Y[e][k]);
        effect_at(boma, CHAIN_EFFECT, x, y, CH_SCALE[e][k]);
        remote_attack(fighter, e, x, y, CH_DMG[e][k], 80, CH_KBG[e][k], CH_BKB[e][k], CH_SIZE[e][k]);
    }
}

// ---- ビーム弾 ----
unsafe fn shot_effect(boma: *mut app::BattleObjectModuleAccessor, cand: usize, x: f32, y: f32, mul: f32) -> u32 {
    let (name, sc) = SHOT_CANDIDATES[cand];
    effect_at(boma, name, x, y, sc * mul)
}

/// ビーム弾を1発（ang = 世界での向き、度）
unsafe fn spawn_shot(boma: *mut app::BattleObjectModuleAccessor, e: usize, x: f32, y: f32, ang: f32, speed: f32, dmg: f32, life: i32) {
    for k in 0..MAX_SHOTS {
        if SH_ON[e][k] {
            continue;
        }
        SH_ON[e][k] = true;
        SH_X[e][k] = x;
        SH_Y[e][k] = y;
        SH_VX[e][k] = ang.to_radians().cos() * speed;
        SH_VY[e][k] = ang.to_radians().sin() * speed;
        SH_DMG[e][k] = dmg;
        SH_LIFE[e][k] = life;
        SH_T[e][k] = 0;
        SH_WAIT[e][k] = 0;
        SH_SPIRAL[e][k] = false;
        SH_CAND[e][k] = if SHOT_COMPARE_MODE { CAND_NOW[e] } else { SHOT_PICK };
        SH_ANGLE[e][k] = 361;
        SH_KBG[e][k] = 40;
        SH_BKB[e][k] = 25;
        SH_SCALE_MUL[e][k] = 1.0;
        SH_RANGE[e][k] = 9.0;
        SH_EFF[e][k] = shot_effect(boma, SH_CAND[e][k], x, y, 1.0);
        LAST_SHOT[e] = k;
        return;
    }
}

/// 回りながら広がる弾を1発（wait フレーム後に現れる）
unsafe fn spawn_spiral(e: usize, cx: f32, cy: f32, ang: f32, dang: f32, wait: i32) {
    for k in 0..MAX_SHOTS {
        if SH_ON[e][k] {
            continue;
        }
        SH_ON[e][k] = true;
        SH_SPIRAL[e][k] = true;
        SH_WAIT[e][k] = wait;
        SH_CX[e][k] = cx;
        SH_CY[e][k] = cy;
        SH_R[e][k] = 4.0;
        SH_ANG[e][k] = ang;
        SH_DANG[e][k] = dang;
        SH_X[e][k] = cx;
        SH_Y[e][k] = cy;
        SH_VX[e][k] = 0.0;
        SH_VY[e][k] = 0.0;
        SH_DMG[e][k] = DOWNB_DAMAGE;
        SH_LIFE[e][k] = DOWNB_LIFE;
        SH_T[e][k] = 0;
        SH_CAND[e][k] = if SHOT_COMPARE_MODE { CAND_NOW[e] } else { DOWNB_PICK };
        SH_ANGLE[e][k] = 361;
        SH_KBG[e][k] = 40;
        SH_BKB[e][k] = 25;
        SH_SCALE_MUL[e][k] = DOWNB_SCALE_MUL;
        SH_RANGE[e][k] = 9.0;
        SH_EFF[e][k] = 0;
        return;
    }
}

/// 見比べモード: 撃つたびに次の候補へ。頭の上に番号の数だけ光る
unsafe fn next_candidate(boma: *mut app::BattleObjectModuleAccessor, e: usize) {
    if !SHOT_COMPARE_MODE {
        return;
    }
    CAND_NOW[e] = (CAND_NOW[e] + 1) % SHOT_CANDIDATES.len();
    let s = PostureModule::scale(boma);
    for n in 0..=CAND_NOW[e] {
        effect_at(boma, "sys_smash_flash", PostureModule::pos_x(boma), PostureModule::pos_y(boma) + (26.0 + n as f32 * 5.0) * s, 0.3);
    }
}

/// 空前: 前へ1発
unsafe fn fire_shot(boma: *mut app::BattleObjectModuleAccessor, e: usize) {
    let s = PostureModule::scale(boma);
    let lr = PostureModule::lr(boma);
    let x = PostureModule::pos_x(boma) + lr * 14.0 * s;
    let y = PostureModule::pos_y(boma) + (8.0 + (rand01() * 2.0 - 1.0) * 3.0) * s;
    spawn_shot(boma, e, x, y, if lr > 0.0 { 0.0 } else { 180.0 }, SHOT_SPEED, SHOT_DAMAGE, SHOT_LIFE);
}

/// 下B: 6方向の弾が、出た場所を中心に回りながら広がる（何回か。回る向きは使うたびに入れかわる）
unsafe fn fire_fan(boma: *mut app::BattleObjectModuleAccessor, e: usize) {
    next_candidate(boma, e);
    let s = PostureModule::scale(boma);
    let cx = PostureModule::pos_x(boma);
    let cy = PostureModule::pos_y(boma) + 10.0 * s;
    let dir = SPIN_DIR[e];
    SPIN_DIR[e] = -dir;
    for w in 0..DOWNB_WAVES {
        for n in 0..6 {
            spawn_spiral(e, cx, cy, n as f32 * 60.0 + w as f32 * 30.0, DOWNB_SPIN * dir, 1 + w * DOWNB_WAVE_GAP);
        }
    }
}

/// 空下: 真下へ大きなチャージショット（メテオ）
unsafe fn fire_dair_shot(boma: *mut app::BattleObjectModuleAccessor, e: usize) {
    let s = PostureModule::scale(boma);
    let x = PostureModule::pos_x(boma);
    let y = PostureModule::pos_y(boma) - 2.0 * s;
    spawn_shot(boma, e, x, y, -90.0, DAIR_SHOT_SPEED, DAIR_SHOT_DAMAGE, DAIR_SHOT_LIFE);
    let k = LAST_SHOT[e];
    SH_ANGLE[e][k] = 270;
    SH_KBG[e][k] = 70;
    SH_BKB[e][k] = 30;
    SH_SCALE_MUL[e][k] = DAIR_SHOT_SCALE / SHOT_CANDIDATES[SHOT_PICK].1;
    SH_RANGE[e][k] = 14.0;
    if SH_EFF[e][k] != 0 {
        EffectModule::kill(boma, SH_EFF[e][k], false, false);
    }
    SH_EFF[e][k] = shot_effect(boma, SH_CAND[e][k], x, y, SH_SCALE_MUL[e][k]);
}

unsafe fn kill_shot(boma: *mut app::BattleObjectModuleAccessor, e: usize, k: usize) {
    SH_ON[e][k] = false;
    if SH_EFF[e][k] != 0 {
        EffectModule::kill(boma, SH_EFF[e][k], false, false);
        SH_EFF[e][k] = 0;
    }
}

unsafe fn update_shots(fighter: &mut L2CFighterCommon, e: usize) {
    let boma = fighter.module_accessor;
    for k in 0..MAX_SHOTS {
        if !SH_ON[e][k] {
            continue;
        }
        if SH_WAIT[e][k] > 0 {
            SH_WAIT[e][k] -= 1;
            if SH_WAIT[e][k] > 0 {
                continue;
            }
        }
        SH_T[e][k] += 1;
        let (x, y, vx, vy) = (SH_X[e][k], SH_Y[e][k], SH_VX[e][k], SH_VY[e][k]);
        if SH_SPIRAL[e][k] {
            // 回りながら広がる（壁は通りぬける）
            if SH_T[e][k] > SH_LIFE[e][k] {
                kill_shot(boma, e, k);
                continue;
            }
            SH_R[e][k] += DOWNB_GROW;
            SH_ANG[e][k] += SH_DANG[e][k];
            SH_X[e][k] = SH_CX[e][k] + SH_R[e][k] * SH_ANG[e][k].to_radians().cos();
            SH_Y[e][k] = SH_CY[e][k] + SH_R[e][k] * SH_ANG[e][k].to_radians().sin();
        } else {
            if SH_T[e][k] > SH_LIFE[e][k] || wall_hit(boma, x, y, vx, vy) {
                kill_shot(boma, e, k);
                continue;
            }
            SH_X[e][k] += vx;
            SH_Y[e][k] += vy;
        }
        let (nx, ny) = (SH_X[e][k], SH_Y[e][k]);
        let mut hit = false;
        for i in 0..fighter_count() {
            if let Some(tb) = fighter_at(i) {
                if !is_enemy(e, i, tb) {
                    continue;
                }
                let tx = PostureModule::pos_x(tb);
                let ty = PostureModule::pos_y(tb) + 8.0 * PostureModule::scale(tb);
                if (tx - nx).powi(2) + (ty - ny).powi(2) <= SH_RANGE[e][k] * SH_RANGE[e][k] {
                    remote_attack(fighter, e, tx, ty, SH_DMG[e][k], SH_ANGLE[e][k], SH_KBG[e][k], SH_BKB[e][k], 7.0);
                    hit = true;
                    break;
                }
            }
        }
        if hit {
            kill_shot(boma, e, k);
            continue;
        }
        let h = SH_EFF[e][k];
        if h == 0 || !EffectModule::is_exist_effect(boma, h) {
            SH_EFF[e][k] = shot_effect(boma, SH_CAND[e][k], nx, ny, SH_SCALE_MUL[e][k]);
        } else {
            EffectModule::set_pos(boma, h, &Vector3f { x: nx, y: ny, z: 0.0 });
        }
    }
}

// ---- 蹴りの追加ダメージ・緊急離脱など ----
unsafe fn is_being_hit(st: i32) -> bool {
    [
        *FIGHTER_STATUS_KIND_DAMAGE,
        *FIGHTER_STATUS_KIND_DAMAGE_AIR,
        *FIGHTER_STATUS_KIND_DAMAGE_FLY,
        *FIGHTER_STATUS_KIND_DAMAGE_FLY_ROLL,
        *FIGHTER_STATUS_KIND_DAMAGE_FLY_METEOR,
        *FIGHTER_STATUS_KIND_DAMAGE_FLY_REFLECT_LR,
        *FIGHTER_STATUS_KIND_DAMAGE_FLY_REFLECT_U,
        *FIGHTER_STATUS_KIND_DAMAGE_FLY_REFLECT_D,
    ]
    .contains(&st)
}

/// 無敵の残像を残して、ステージの真ん中寄りの上へ緊急離脱
unsafe fn emergency_escape(boma: *mut app::BattleObjectModuleAccessor, e: usize) {
    let s = PostureModule::scale(boma);
    let x = PostureModule::pos_x(boma);
    let y = PostureModule::pos_y(boma);
    if DECOY_EFF[e] != 0 {
        EffectModule::kill(boma, DECOY_EFF[e], false, false);
    }
    DECOY_EFF[e] = effect_at(boma, AURA_EFFECT, x, y + 10.0 * s, 3.0 * s);
    DECOY_T[e] = DECOY_TIME;
    let dir = if x > 0.0 { -1.0 } else { 1.0 };
    let nx = x + dir * ESCAPE_DIST;
    let ny = y + ESCAPE_DIST * 0.6;
    StatusModule::set_situation_kind(boma, app::SituationKind(*SITUATION_KIND_AIR), true);
    PostureModule::set_pos(boma, &Vector3f { x: nx, y: ny, z: 0.0 });
    StatusModule::change_status_request_from_script(boma, *FIGHTER_STATUS_KIND_FALL, true);
    ESC_T[e] = ESCAPE_INVINCIBLE;
}

// ---- CPUの動き ----
unsafe fn in_attack_motion(t: *mut app::BattleObjectModuleAccessor) -> bool {
    let st = StatusModule::status_kind(t);
    [
        *FIGHTER_STATUS_KIND_ATTACK,
        *FIGHTER_STATUS_KIND_ATTACK_100,
        *FIGHTER_STATUS_KIND_ATTACK_DASH,
        *FIGHTER_STATUS_KIND_ATTACK_S3,
        *FIGHTER_STATUS_KIND_ATTACK_HI3,
        *FIGHTER_STATUS_KIND_ATTACK_LW3,
        *FIGHTER_STATUS_KIND_ATTACK_S4_START,
        *FIGHTER_STATUS_KIND_ATTACK_S4,
        *FIGHTER_STATUS_KIND_ATTACK_HI4_START,
        *FIGHTER_STATUS_KIND_ATTACK_HI4,
        *FIGHTER_STATUS_KIND_ATTACK_LW4_START,
        *FIGHTER_STATUS_KIND_ATTACK_LW4,
        *FIGHTER_STATUS_KIND_ATTACK_AIR,
        *FIGHTER_STATUS_KIND_SPECIAL_N,
        *FIGHTER_STATUS_KIND_SPECIAL_S,
        *FIGHTER_STATUS_KIND_SPECIAL_HI,
        *FIGHTER_STATUS_KIND_SPECIAL_LW,
    ]
    .contains(&st)
}

unsafe fn threat_near(e: usize, x: f32, y: f32) -> (bool, bool) {
    let mut motion = false;
    let mut hitbox = false;
    for i in 0..fighter_count() {
        if let Some(tb) = fighter_at(i) {
            if !is_enemy(e, i, tb) {
                continue;
            }
            let dx = PostureModule::pos_x(tb) - x;
            let dy = PostureModule::pos_y(tb) - y;
            if dx * dx + dy * dy > CPU_THREAT_RANGE * CPU_THREAT_RANGE {
                continue;
            }
            if in_attack_motion(tb) {
                motion = true;
            }
            for id in 0..8 {
                if AttackModule::is_attack(tb, id, false) {
                    hitbox = true;
                }
            }
        }
    }
    (motion, hitbox)
}

unsafe fn ground_idle(boma: *mut app::BattleObjectModuleAccessor, st: i32) -> bool {
    StatusModule::situation_kind(boma) == *SITUATION_KIND_GROUND
        && (st == *FIGHTER_STATUS_KIND_WAIT
            || st == *FIGHTER_STATUS_KIND_WALK
            || st == *FIGHTER_STATUS_KIND_DASH
            || st == *FIGHTER_STATUS_KIND_RUN
            || st == *FIGHTER_STATUS_KIND_TURN
            || st == *FIGHTER_STATUS_KIND_TURN_DASH
            || st == *FIGHTER_STATUS_KIND_TURN_RUN
            || st == *FIGHTER_STATUS_KIND_SQUAT_WAIT
            || st == *FIGHTER_STATUS_KIND_LANDING)
}

unsafe fn air_idle(boma: *mut app::BattleObjectModuleAccessor, st: i32) -> bool {
    StatusModule::situation_kind(boma) == *SITUATION_KIND_AIR
        && (st == *FIGHTER_STATUS_KIND_FALL
            || st == *FIGHTER_STATUS_KIND_FALL_AERIAL
            || st == *FIGHTER_STATUS_KIND_JUMP
            || st == *FIGHTER_STATUS_KIND_JUMP_AERIAL)
}

/// CPUに、決めた空中攻撃を出させる
unsafe fn cpu_aerial(boma: *mut app::BattleObjectModuleAccessor, e: usize, motion: u64) {
    StatusModule::change_status_request_from_script(boma, *FIGHTER_STATUS_KIND_ATTACK_AIR, true);
    CPU_PENDING_MOTION[e] = motion;
    CPU_PENDING_T[e] = 5;
}

unsafe fn cpu_brain(boma: *mut app::BattleObjectModuleAccessor, e: usize, st: i32, x: f32, y: f32) {
    if CPU_DODGE_COOL[e] > 0 {
        CPU_DODGE_COOL[e] -= 1;
    }
    let (motion, hitbox) = threat_near(e, x, y);
    let threat = motion || hitbox;
    if BLINK_T[e] <= 0 {
        if threat && !CPU_THREAT_PREV[e] && air_idle(boma, st) && CPU_DODGE_COOL[e] <= 0 && rand01() < CPU_AIR_DODGE_CHANCE {
            StatusModule::change_status_request_from_script(boma, *FIGHTER_STATUS_KIND_ESCAPE_AIR, true);
            CPU_DODGE_COOL[e] = CPU_DODGE_COOLDOWN;
        }
        if hitbox && !CPU_HITBOX_PREV[e] && ground_idle(boma, st) && CPU_DODGE_COOL[e] <= 0 && rand01() < CPU_PARRY_CHANCE {
            StatusModule::change_status_request_from_script(boma, *FIGHTER_STATUS_KIND_GUARD_ON, true);
            CPU_DODGE_COOL[e] = CPU_DODGE_COOLDOWN;
        }
    }
    CPU_THREAT_PREV[e] = threat;
    CPU_HITBOX_PREV[e] = hitbox;

    // 空中で落ちているとき、離れた敵がいたら、空前でけん制
    if CPU_FAIR_COOL[e] > 0 {
        CPU_FAIR_COOL[e] -= 1;
    }
    if BLINK_T[e] <= 0 && CPU_FAIR_COOL[e] <= 0 && air_idle(boma, st)
        && KineticModule::get_sum_speed_y(boma, *KINETIC_ENERGY_RESERVE_ATTRIBUTE_MAIN) < 0.0
    {
        if let Some(tb) = nearest_enemy(e, x, y) {
            let dx = PostureModule::pos_x(tb) - x;
            if dx.abs() > CPU_FAIR_RANGE && rand01() < CPU_FAIR_CHANCE {
                PostureModule::set_lr(boma, if dx > 0.0 { 1.0 } else { -1.0 });
                PostureModule::update_rot_y_lr(boma);
                cpu_aerial(boma, e, hash40("attack_air_f"));
                CPU_FAIR_COOL[e] = CPU_FAIR_COOLDOWN;
            }
        }
    }
    // 空中で真下のほうに敵がいるとき、40%で空下（敵が真下に来た瞬間に1回だけ決める）
    let mut below = false;
    if air_idle(boma, st) {
        if let Some(tb) = nearest_enemy(e, x, y) {
            let dx = PostureModule::pos_x(tb) - x;
            let dy = PostureModule::pos_y(tb) - y;
            below = dx.abs() < CPU_DAIR_WIDTH && dy < -CPU_DAIR_DEPTH;
        }
    }
    if below && !CPU_BELOW_PREV[e] && BLINK_T[e] <= 0 && rand01() < CPU_DAIR_CHANCE {
        cpu_aerial(boma, e, hash40("attack_air_lw"));
    }
    CPU_BELOW_PREV[e] = below;
    // 空中攻撃に入ったら、決めた空中攻撃の動きにする
    if CPU_PENDING_T[e] > 0 {
        CPU_PENDING_T[e] -= 1;
        if st == *FIGHTER_STATUS_KIND_ATTACK_AIR {
            let want = CPU_PENDING_MOTION[e];
            CPU_PENDING_T[e] = 0;
            if MotionModule::motion_kind(boma) != want {
                MotionModule::change_motion(boma, Hash40 { hash: want }, 0.0, 1.0, false, 0.0, false, false);
            }
        }
    }

    // ブリンク強襲の合図。合図の瞬間に動ける状態でなければ捨てる
    if BLINK_T[e] <= 0 && rand01() < 1.0 / BLINK_EVERY && (ground_idle(boma, st) || air_idle(boma, st)) {
        start_blink(boma, e);
    }
}

// ---- ブリンク強襲 ----
unsafe fn start_blink(boma: *mut app::BattleObjectModuleAccessor, e: usize) {
    let x = PostureModule::pos_x(boma);
    let y = PostureModule::pos_y(boma);
    let tb = match nearest_enemy(e, x, y) {
        Some(tb) => tb,
        None => return,
    };
    let s = PostureModule::scale(boma);
    let tx = PostureModule::pos_x(tb);
    let ty = PostureModule::pos_y(tb);
    let tlr = PostureModule::lr(tb);
    // 敵の背後
    let bx = tx - tlr * BLINK_BEHIND * s;
    BLINK_POS[e][0] = (x, y);
    BLINK_POS[e][1] = (bx, ty);
    // 青い炎のときは、敵の正面側にも分身
    BLINK_POS[e][2] = (tx + tlr * BLINK_BEHIND * s, ty);
    BLINK_N[e] = if BURNING[e] { 3 } else { 2 };
    BLINK_LR[e] = if tx >= bx { 1.0 } else { -1.0 };
    BLINK_T[e] = if BURNING[e] { BLINK_TELL_BURNING } else { BLINK_TELL };
    // 敵が空中にいるときは、こちらも空中扱いにする（地面に吸いつかないように）
    if StatusModule::situation_kind(tb) == *SITUATION_KIND_AIR {
        BLINK_AIR[e] = true;
        StatusModule::set_situation_kind(boma, app::SituationKind(*SITUATION_KIND_AIR), true);
        StatusModule::change_status_request_from_script(boma, *FIGHTER_STATUS_KIND_FALL, true);
    } else {
        BLINK_AIR[e] = false;
    }
    // 元いた場所に、青い炎の残像
    if DECOY_EFF[e] != 0 {
        EffectModule::kill(boma, DECOY_EFF[e], false, false);
    }
    DECOY_EFF[e] = effect_at(boma, AURA_EFFECT, x, y + 10.0 * s, 3.0 * s);
    DECOY_T[e] = DECOY_TIME + BLINK_T[e];
}

unsafe fn update_blink(fighter: &mut L2CFighterCommon, e: usize) {
    let boma = fighter.module_accessor;
    if DECOY_T[e] > 0 {
        DECOY_T[e] -= 1;
        if DECOY_T[e] == 0 && DECOY_EFF[e] != 0 {
            EffectModule::kill(boma, DECOY_EFF[e], false, false);
            DECOY_EFF[e] = 0;
        }
    }
    if BLINK_T[e] <= 0 {
        return;
    }
    BLINK_T[e] -= 1;
    // 分身している間は無敵
    HitModule::set_whole(boma, app::HitStatus(*HIT_STATUS_XLU), 0);
    if BLINK_T[e] > 0 {
        // 1フレームごとに、順番に別の場所へ（分身に見える）
        let (px, py) = BLINK_POS[e][(BLINK_T[e] as usize) % BLINK_N[e]];
        PostureModule::set_pos(boma, &Vector3f { x: px, y: py, z: 0.0 });
        return;
    }
    // 合図おわり: 敵の背後に確定して、殴る
    let (bx, by) = BLINK_POS[e][1];
    if BLINK_AIR[e] {
        StatusModule::set_situation_kind(boma, app::SituationKind(*SITUATION_KIND_AIR), true);
    }
    PostureModule::set_pos(boma, &Vector3f { x: bx, y: by, z: 0.0 });
    HitModule::set_whole(boma, app::HitStatus(*HIT_STATUS_NORMAL), 0);
    PostureModule::set_lr(boma, BLINK_LR[e]);
    PostureModule::update_rot_y_lr(boma);
    let s = PostureModule::scale(boma);
    let hx = bx + BLINK_LR[e] * 12.0 * s;
    let hy = by + 9.0 * s;
    effect_at(boma, CHAIN_EFFECT, hx, hy, 1.6);
    remote_attack(fighter, e, hx, hy, BLINK_DAMAGE, 361, BLINK_KBG, BLINK_BKB, 11.0);
    let grounded = !BLINK_AIR[e] && StatusModule::situation_kind(boma) == *SITUATION_KIND_GROUND;
    let next = if grounded { *FIGHTER_STATUS_KIND_ATTACK_S3 } else { *FIGHTER_STATUS_KIND_ATTACK_AIR };
    StatusModule::change_status_request_from_script(boma, next, true);
}

unsafe extern "C" fn samusd_frame(fighter: &mut L2CFighterCommon) {
    let boma = fighter.module_accessor;
    if WorkModule::get_int(boma, *FIGHTER_INSTANCE_WORK_ID_INT_COLOR) != RAVEN_COLOR {
        return;
    }
    let entry = WorkModule::get_int(boma, *FIGHTER_INSTANCE_WORK_ID_INT_ENTRY_ID);
    if entry < 0 || entry >= 8 {
        return;
    }
    let e = entry as usize;
    let st = StatusModule::status_kind(boma);

    // 大きさ1.2倍（試合の最初に、しばらく設定し続ける）
    if st == *FIGHTER_STATUS_KIND_ENTRY || (WorkModule::get_float(boma, *FIGHTER_INSTANCE_WORK_ID_FLOAT_INIT_SCALE) - SCALE).abs() > 0.001 {
        SETUP_T[e] = 0;
        BURNING[e] = false;
    }
    if SETUP_T[e] < SETUP_FRAMES {
        SETUP_T[e] += 1;
        WorkModule::set_float(boma, SCALE, *FIGHTER_INSTANCE_WORK_ID_FLOAT_INIT_SCALE);
        if (PostureModule::scale(boma) - SCALE).abs() > 0.001 {
            PostureModule::set_scale(boma, SCALE, false);
        }
    }
    clear_remote_attacks(boma, e);
    let started = st != PREV_ST[e];
    PREV_ST[e] = st;

    if st == *FIGHTER_STATUS_KIND_DEAD || st == *FIGHTER_STATUS_KIND_ENTRY || st == *FIGHTER_STATUS_KIND_STANDBY {
        BURNING[e] = false;
        kill_aura(boma, e);
        if HIDE_T[e] > 0 {
            HIDE_T[e] = 0;
            VisibilityModule::set_whole(boma, true);
        }
        HIT_STREAK[e] = 0;
        ESC_T[e] = 0;
        if BLINK_T[e] > 0 {
            BLINK_T[e] = 0;
            HitModule::set_whole(boma, app::HitStatus(*HIT_STATUS_NORMAL), 0);
        }
        return;
    }

    // 空中ジャンプが何回でもできる（使った回数を、地上ジャンプ1回分に戻し続ける）
    // CPUは上へ飛び続けてしまうので、ステージより下（高さ0より下）にいるときだけ
    let cpu = is_cpu(e);
    let allow_jump = !cpu || PostureModule::pos_y(boma) < 0.0;
    if allow_jump && StatusModule::situation_kind(boma) == *SITUATION_KIND_AIR && WorkModule::get_int(boma, *FIGHTER_INSTANCE_WORK_ID_INT_JUMP_COUNT) > 1 {
        WorkModule::set_int(boma, 1, *FIGHTER_INSTANCE_WORK_ID_INT_JUMP_COUNT);
    }

    // 青い炎: ダメージが一定を超えたら、倒されるまで燃え続ける
    if !BURNING[e] && DamageModule::damage(boma, 0) >= BURN_FROM {
        BURNING[e] = true;
    }
    if BURNING[e] {
        update_aura(boma, e);
    }

    let m = MotionModule::motion_kind(boma);

    // 下強・上強: 攻撃判定が出た瞬間に、連鎖する爆発
    if st == *FIGHTER_STATUS_KIND_ATTACK_LW3 || st == *FIGHTER_STATUS_KIND_ATTACK_HI3 {
        if started {
            CHAIN_DONE[e] = false;
        }
        if !CHAIN_DONE[e] && any_hitbox(boma) {
            CHAIN_DONE[e] = true;
            start_chain(boma, e);
        }
    }

    // 空前: 小爆発（攻撃判定が出るたび）に合わせて、ビーム弾を撃つ
    if st == *FIGHTER_STATUS_KIND_ATTACK_AIR && m == hash40("attack_air_f") {
        let hit = any_hitbox(boma);
        if hit && !FAIR_PREV_HIT[e] {
            // チャージショットの見た目の弾を、自分で動かして撃つ（空前を出すたびに、見た目の候補を次へ）
            fire_shot(boma, e);
        }
        FAIR_PREV_HIT[e] = hit;
    } else {
        FAIR_PREV_HIT[e] = false;
        FAIR_STARTED[e] = false;
    }

    // 空下: 攻撃判定が出た瞬間に、真下へ大きなチャージショット
    if st == *FIGHTER_STATUS_KIND_ATTACK_AIR && m == hash40("attack_air_lw") {
        if started || m != PREV_MOTION[e] {
            DAIR_DONE[e] = false;
        }
        if !DAIR_DONE[e] && any_hitbox(boma) {
            DAIR_DONE[e] = true;
            fire_dair_shot(boma, e);
        }
    }

    // 横スマ: 攻撃判定が出た瞬間に、強い連鎖爆発
    if st == *FIGHTER_STATUS_KIND_ATTACK_S4 {
        if started {
            CHAIN_DONE[e] = false;
        }
        if !CHAIN_DONE[e] && any_hitbox(boma) {
            CHAIN_DONE[e] = true;
            start_fsmash_chain(boma, e);
        }
    }

    // 下B: ボムを消して、回りながら広がる弾幕
    //   （下Bはダークサムス専用の状態で動くことがあるので、状態ではなく動きの名前で見分ける）
    let is_downb = |mm: u64| mm == hash40("special_lw") || mm == hash40("special_air_lw");
    // 空中で出して着地したときに動きが切りかわっても、もう一度は出さない
    if is_downb(m) && !is_downb(PREV_MOTION[e]) {
        fire_fan(boma, e);
    }
    let bomb = *FIGHTER_SAMUSD_GENERATE_ARTICLE_BOMB;
    if ArticleModule::get_active_num(boma, bomb) > 0 {
        ArticleModule::remove_exist(boma, bomb, app::ArticleOperationTarget(*ARTICLE_OPE_TARGET_ALL));
    }
    PREV_MOTION[e] = m;

    // 蹴り（横強・上強・空後・下スマ）が当たったら、斬撃の追加ダメージ（1回の攻撃につき1回）
    let kick = st == *FIGHTER_STATUS_KIND_ATTACK_S3
        || st == *FIGHTER_STATUS_KIND_ATTACK_HI3
        || st == *FIGHTER_STATUS_KIND_ATTACK_LW4
        || (st == *FIGHTER_STATUS_KIND_ATTACK_AIR && (m == hash40("attack_air_b") || m == hash40("attack_air_n")));
    if started {
        KICK_DONE[e] = false;
    }
    if kick && !KICK_DONE[e] && AttackModule::is_infliction_status(boma, *COLLISION_KIND_MASK_HIT) {
        KICK_DONE[e] = true;
        let (x, y) = (PostureModule::pos_x(boma), PostureModule::pos_y(boma));
        if let Some(tb) = nearest_enemy(e, x, y) {
            DamageModule::add_damage(tb, KICK_SLASH_DAMAGE, 0);
            let ty = PostureModule::pos_y(tb) + 8.0 * PostureModule::scale(tb);
            effect_at(boma, "sys_attack_arc", PostureModule::pos_x(tb), ty, 1.0);
        }
    }

    // 下スマ: すぐ近くに敵がいたら、その横へ移動してから振る（上の敵には効かない）
    if st == *FIGHTER_STATUS_KIND_ATTACK_LW4 && started {
        let (x, y) = (PostureModule::pos_x(boma), PostureModule::pos_y(boma));
        if let Some(tb) = nearest_enemy(e, x, y) {
            let (tx, ty) = (PostureModule::pos_x(tb), PostureModule::pos_y(tb));
            let dx = tx - x;
            if dx.abs() <= DSMASH_REACH_X && (ty - y).abs() <= DSMASH_REACH_Y {
                let side = if dx > 0.0 { -1.0 } else { 1.0 };
                let s = PostureModule::scale(boma);
                let nx = tx + side * DSMASH_SIDE * s;
                if !wall_hit(boma, x, y + 5.0, nx - x, 0.0) {
                    PostureModule::set_pos(boma, &Vector3f { x: nx, y, z: 0.0 });
                }
            }
        }
    }

    // 緊急離脱: 連続で攻撃を受け続けた時間を数える（間があいても ESCAPE_GAP 以内なら続いている）
    if is_being_hit(st) {
        HIT_STREAK[e] += 1;
        HIT_GAP[e] = 0;
    } else if HIT_STREAK[e] > 0 {
        HIT_GAP[e] += 1;
        HIT_STREAK[e] += 1;
        if HIT_GAP[e] > ESCAPE_GAP {
            HIT_STREAK[e] = 0;
            HIT_GAP[e] = 0;
        }
    }
    if HIT_STREAK[e] >= ESCAPE_AFTER && is_being_hit(st) {
        HIT_STREAK[e] = 0;
        HIT_GAP[e] = 0;
        emergency_escape(boma, e);
    }
    if ESC_T[e] > 0 {
        ESC_T[e] -= 1;
        HitModule::set_whole(boma, app::HitStatus(*HIT_STATUS_XLU), 0);
        if ESC_T[e] == 0 {
            HitModule::set_whole(boma, app::HitStatus(*HIT_STATUS_NORMAL), 0);
        }
    }

    // 空中回避: 最初の0.2秒は透明で無敵
    if st == *FIGHTER_STATUS_KIND_ESCAPE_AIR {
        if started {
            HIDE_DONE[e] = false;
        }
        if !HIDE_DONE[e] && MotionModule::frame(boma) >= AIR_DODGE_HIDE_FROM {
            HIDE_DONE[e] = true;
            HIDE_T[e] = AIR_DODGE_HIDE;
        }
    }
    if HIDE_T[e] > 0 {
        HIDE_T[e] -= 1;
        VisibilityModule::set_whole(boma, false);
        HitModule::set_whole(boma, app::HitStatus(*HIT_STATUS_XLU), 0);
        if HIDE_T[e] == 0 {
            VisibilityModule::set_whole(boma, true);
            HitModule::set_whole(boma, app::HitStatus(*HIT_STATUS_NORMAL), 0);
        }
    }

    // 地上の前後回避: 2倍速。速くなって無敵が短くなる分、回避の間ずっと無敵
    if st == *FIGHTER_STATUS_KIND_ESCAPE_F || st == *FIGHTER_STATUS_KIND_ESCAPE_B {
        MotionModule::set_rate(boma, ROLL_RATE);
        HitModule::set_whole(boma, app::HitStatus(*HIT_STATUS_XLU), 0);
    } else if PREV_ROLL[e] {
        HitModule::set_whole(boma, app::HitStatus(*HIT_STATUS_NORMAL), 0);
    }
    PREV_ROLL[e] = st == *FIGHTER_STATUS_KIND_ESCAPE_F || st == *FIGHTER_STATUS_KIND_ESCAPE_B;

    if cpu {
        let x = PostureModule::pos_x(boma);
        let y = PostureModule::pos_y(boma);
        cpu_brain(boma, e, st, x, y);
    }
    update_blink(fighter, e);
    update_chain(fighter, e);
    update_shots(fighter, e);
}

/// レイヴンビークのものか（持ち主のカラーで見分ける）
unsafe fn owner_entry(weapon: &mut L2CWeaponCommon) -> Option<usize> {
    let wb = weapon.module_accessor;
    let owner_id = WorkModule::get_int(wb, *WEAPON_INSTANCE_WORK_ID_INT_LINK_OWNER) as u32;
    if !sv_battle_object::is_active(owner_id) {
        return None;
    }
    let owner = sv_battle_object::module_accessor(owner_id);
    if owner.is_null() || WorkModule::get_int(owner, *FIGHTER_INSTANCE_WORK_ID_INT_COLOR) != RAVEN_COLOR {
        return None;
    }
    let oe = WorkModule::get_int(owner, *FIGHTER_INSTANCE_WORK_ID_INT_ENTRY_ID);
    if oe < 0 || oe >= 8 { None } else { Some(oe as usize) }
}

/// 下Bのボム: レイヴンビークのものなら、見えなくして遠くへ送る（念のため）
unsafe extern "C" fn bomb_frame(weapon: &mut L2CWeaponCommon) {
    if owner_entry(weapon).is_none() {
        return;
    }
    let wb = weapon.module_accessor;
    VisibilityModule::set_whole(wb, false);
    AttackModule::clear_all(wb);
    PostureModule::set_pos(wb, &Vector3f { x: 0.0, y: -3000.0, z: 0.0 });
}

#[skyline::main(name = "raven_beak")]
pub fn main() {
    Agent::new("samusd")
        .on_line(Main, samusd_frame)
        .install();
    Agent::new("samusd_bomb")
        .on_line(Main, bomb_frame)
        .install();
}
