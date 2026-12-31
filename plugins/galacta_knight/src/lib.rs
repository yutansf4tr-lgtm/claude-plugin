//! ギャラクティックナイト（メタナイトの7番目のカラー = 内部値6）用プラグイン（galacta_knight）
//!
//! 試作その1:
//!   横スマッシュ: 光の剣を3本、縦に並べて出す（一番下は向いている方向、上の2本は少しずつ上向き）。
//!                 しばらく空中に止まったあと、それぞれの向きへ飛んでいく。
//!
//! 光の剣の見た目は、メタナイトの下強の「突く光」を使いたいが、その名前が分からないので、
//! 名前の候補をいくつか同時に出している（ゲームにない名前は、出ないだけ）。

#![feature(proc_macro_hygiene)]
#![allow(non_snake_case)]

use smash::app::{self, lua_bind::*};
use smash::lib::lua_const::*;
use smash::lua2cpp::L2CFighterCommon;
use smash::phx::{Hash40, Vector3f};
use smash_script::*;
use smashline::*;

// ===== 調整用の数字 =====
/// 効果をつけるカラーの番号（0から数える。7番目のカラー = 6）
const GALACTA_COLOR: i32 = 6;

/// 光の剣の見た目に使うエフェクトの名前の候補
const SWORD_EFFECTS: [&str; 3] = ["metaknight_sword_line", "metaknight_attack_line", "sys_attack_line"];
/// 光の剣の大きさ・色
const SWORD_SCALE: f32 = 1.6;
const SWORD_RGB: (f32, f32, f32) = (1.0, 0.55, 0.95);
/// エフェクトの向きがずれていたら、ここで回して合わせる（度）
const SWORD_ROT_OFFSET: f32 = 0.0;

/// 横スマ: 3本の剣の位置（前へ、上へ）と、上向きの角度（度）
const FSMASH_SWORDS: [(f32, f32, f32); 3] = [(16.0, 6.0, 0.0), (16.0, 18.0, 15.0), (16.0, 30.0, 30.0)];
/// 横スマ: 止まっている時間・飛ぶ速さ・飛ぶ時間・ダメージ・当たる間隔
const SWORD_HOLD: i32 = 18;
const SWORD_SPEED: f32 = 5.0;
const SWORD_FLY: i32 = 50;
const SWORD_DAMAGE: f32 = 5.0;
const SWORD_HIT_EVERY: i32 = 3;
const SWORD_HIT_SIZE: f32 = 8.0;

/// 離れた場所に出す攻撃判定の番号（メタナイト本来の攻撃は若い番号を使うので、後ろの番号を使う）
const REMOTE_ATTACK_IDS: [u64; 4] = [4, 5, 6, 7];

// ===== 光の剣 =====
const MAX_SWORDS: usize = 12;
static mut SW_ON: [[bool; MAX_SWORDS]; 8] = [[false; MAX_SWORDS]; 8];
static mut SW_X: [[f32; MAX_SWORDS]; 8] = [[0.0; MAX_SWORDS]; 8];
static mut SW_Y: [[f32; MAX_SWORDS]; 8] = [[0.0; MAX_SWORDS]; 8];
static mut SW_ANG: [[f32; MAX_SWORDS]; 8] = [[0.0; MAX_SWORDS]; 8]; // 世界での向き（度。0 = 右）
static mut SW_T: [[i32; MAX_SWORDS]; 8] = [[0; MAX_SWORDS]; 8];
static mut SW_EFF: [[[u32; 3]; MAX_SWORDS]; 8] = [[[0; 3]; MAX_SWORDS]; 8];

static mut PREV_ST: [i32; 8] = [-1; 8];
static mut REMOTE_NEXT: [usize; 8] = [0; 8];
static mut REMOTE_CLEAR: [[i32; 4]; 8] = [[0; 4]; 8];

unsafe fn effect_at(boma: *mut app::BattleObjectModuleAccessor, name: &str, x: f32, y: f32, rot_z: f32, scale: f32, rgb: Option<(f32, f32, f32)>) -> u32 {
    let pos = Vector3f { x, y, z: 0.0 };
    let rot = Vector3f { x: 0.0, y: 0.0, z: rot_z };
    let h = EffectModule::req(boma, Hash40::new(name), &pos, &rot, scale, 0, -1, false, 0) as u32;
    if let Some(c) = rgb {
        if h != 0 {
            EffectModule::set_rgb(boma, h, c.0, c.1, c.2);
        }
    }
    h
}

/// 離れた場所に、メタナイトの攻撃判定を出す（2フレーム後に消える）
unsafe fn remote_attack(fighter: &mut L2CFighterCommon, e: usize, x: f32, y: f32, damage: f32, angle: u64, kbg: i32, bkb: i32, size: f32) {
    let boma = fighter.module_accessor;
    let slot = REMOTE_NEXT[e] % REMOTE_ATTACK_IDS.len();
    REMOTE_NEXT[e] += 1;
    let id = REMOTE_ATTACK_IDS[slot];
    REMOTE_CLEAR[e][slot] = 2;
    let lr = PostureModule::lr(boma);
    let px = PostureModule::pos_x(boma);
    let py = PostureModule::pos_y(boma);
    macros::ATTACK(
        fighter,
        id,
        0,
        Hash40::new("top"),
        damage,
        angle,
        kbg,
        0,
        bkb,
        size,
        0.0,
        y - py,
        (x - px) * lr,
        None,
        None,
        None,
        0.6,
        1.0,
        *ATTACK_SETOFF_KIND_OFF,
        *ATTACK_LR_CHECK_POS,
        false,
        0,
        0.0,
        0,
        false,
        false,
        false,
        false,
        true,
        3,
        *COLLISION_CATEGORY_MASK_ALL,
        *COLLISION_PART_MASK_ALL,
        false,
        Hash40::new("collision_attr_cutup"),
        *ATTACK_SOUND_LEVEL_M,
        *COLLISION_SOUND_ATTR_CUTUP,
        *ATTACK_REGION_SWORD,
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

/// 光の剣を1本出す（ang = 世界での向き、度）
unsafe fn spawn_sword(boma: *mut app::BattleObjectModuleAccessor, e: usize, x: f32, y: f32, ang: f32) {
    let k = match SW_ON[e].iter().position(|&on| !on) {
        Some(k) => k,
        None => return,
    };
    SW_ON[e][k] = true;
    SW_X[e][k] = x;
    SW_Y[e][k] = y;
    SW_ANG[e][k] = ang;
    SW_T[e][k] = 0;
    for n in 0..SWORD_EFFECTS.len() {
        SW_EFF[e][k][n] = effect_at(boma, SWORD_EFFECTS[n], x, y, ang + SWORD_ROT_OFFSET, SWORD_SCALE, Some(SWORD_RGB));
    }
    effect_at(boma, "sys_smash_flash", x, y, 0.0, 0.5, Some(SWORD_RGB));
}

unsafe fn kill_sword(boma: *mut app::BattleObjectModuleAccessor, e: usize, k: usize) {
    SW_ON[e][k] = false;
    for n in 0..SWORD_EFFECTS.len() {
        let h = SW_EFF[e][k][n];
        if h != 0 {
            EffectModule::kill(boma, h, false, false);
            SW_EFF[e][k][n] = 0;
        }
    }
}

/// 光の剣を動かす: 少しの間その場で止まって（エフェクトも止める）、そのあと向いている方へ飛ぶ
unsafe fn update_swords(fighter: &mut L2CFighterCommon, e: usize) {
    let boma = fighter.module_accessor;
    for k in 0..MAX_SWORDS {
        if !SW_ON[e][k] {
            continue;
        }
        SW_T[e][k] += 1;
        let t = SW_T[e][k];
        if t > SWORD_HOLD {
            let a = SW_ANG[e][k].to_radians();
            SW_X[e][k] += a.cos() * SWORD_SPEED;
            SW_Y[e][k] += a.sin() * SWORD_SPEED;
            if (t - SWORD_HOLD) % SWORD_HIT_EVERY == 0 {
                remote_attack(fighter, e, SW_X[e][k], SW_Y[e][k], SWORD_DAMAGE, 361, 40, 30, SWORD_HIT_SIZE);
            }
        }
        let pos = Vector3f { x: SW_X[e][k], y: SW_Y[e][k], z: 0.0 };
        let rot = Vector3f { x: 0.0, y: 0.0, z: SW_ANG[e][k] + SWORD_ROT_OFFSET };
        for n in 0..SWORD_EFFECTS.len() {
            let mut h = SW_EFF[e][k][n];
            if h != 0 && !EffectModule::is_exist_effect(boma, h) {
                // 消えてしまったら出し直す
                h = effect_at(boma, SWORD_EFFECTS[n], SW_X[e][k], SW_Y[e][k], SW_ANG[e][k] + SWORD_ROT_OFFSET, SWORD_SCALE, Some(SWORD_RGB));
                SW_EFF[e][k][n] = h;
            }
            if h != 0 {
                EffectModule::set_pos(boma, h, &pos);
                EffectModule::set_rot(boma, h, &rot);
                // 出てすぐ（光が伸びきったところ）で、エフェクトの動きを止めて形を固定する
                if t >= 3 {
                    EffectModule::set_rate(boma, h, 0.0);
                }
            }
        }
        if t > SWORD_HOLD + SWORD_FLY {
            kill_sword(boma, e, k);
        }
    }
}

unsafe extern "C" fn metaknight_frame(fighter: &mut L2CFighterCommon) {
    let boma = fighter.module_accessor;
    let e = WorkModule::get_int(boma, *FIGHTER_INSTANCE_WORK_ID_INT_ENTRY_ID);
    if e < 0 || e >= 8 {
        return;
    }
    let e = e as usize;
    if WorkModule::get_int(boma, *FIGHTER_INSTANCE_WORK_ID_INT_COLOR) != GALACTA_COLOR {
        return;
    }
    clear_remote_attacks(boma, e);
    let st = StatusModule::status_kind(boma);
    let prev = PREV_ST[e];
    PREV_ST[e] = st;

    if st == *FIGHTER_STATUS_KIND_DEAD || st == *FIGHTER_STATUS_KIND_ENTRY {
        for k in 0..MAX_SWORDS {
            if SW_ON[e][k] {
                kill_sword(boma, e, k);
            }
        }
        return;
    }

    // 横スマ: 溜めを離した瞬間に、光の剣を3本並べて出す
    if st == *FIGHTER_STATUS_KIND_ATTACK_S4 && prev != *FIGHTER_STATUS_KIND_ATTACK_S4 {
        let lr = PostureModule::lr(boma);
        let x = PostureModule::pos_x(boma);
        let y = PostureModule::pos_y(boma);
        for (fx, fy, up) in FSMASH_SWORDS.iter() {
            // 右向きなら上向きの角度そのまま、左向きなら左右反転した角度
            let ang = if lr > 0.0 { *up } else { 180.0 - *up };
            spawn_sword(boma, e, x + lr * fx, y + fy, ang);
        }
    }

    update_swords(fighter, e);
}

#[skyline::main(name = "galacta_knight")]
pub fn main() {
    Agent::new("metaknight")
        .on_line(Main, metaknight_frame)
        .install();
}
