//! レイヴンビーク（ダークサムスの2番目のカラー = 内部値1）用プラグイン（raven_beak）
//!
//! 基本性能:
//!   - 大きさ1.2倍 / 空中ジャンプが何回でもできる
//!   - ダメージが100%を超えると、全身が青い炎に包まれる（倒されるまで続く）
//!
//! 技:
//!   下B : ボムの代わりに、アイテムの「十文字爆弾」を置く
//!   下強: 青い爆発が、前へまっすぐ連鎖していく
//!   上強: 足を下ろした瞬間に、下強と同じ連鎖する爆発
//!   空前: 小爆発に合わせて、最小溜めのビーム弾を前へ何発も撃つ
//!
//! CPUが使うときだけ:
//!   - 空中で何もしていないとき、攻撃に85%で空中回避 / 地上では85%でジャストシールド
//!   - ときどき「ブリンク強襲」: 今いる場所と敵の背後に交互に現れて（分身に見える）、敵の背後へ瞬間移動して殴る。
//!     元いた場所には青い炎の残像が少し残る。青い炎に包まれていると、分身が1体増え、合図も短くなる

#![allow(non_snake_case)]

use smash::app::{self, lua_bind::*, sv_battle_object, ItemKind};
use smash::hash40;
use smash::lib::lua_const::*;
use smash::lua2cpp::L2CFighterCommon;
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
/// 炎を出す体の位置（足元からの高さ、大きさ1のとき）と大きさ
const AURA_SPOTS: [(f32, f32, f32); 5] = [(0.0, 4.0, 2.0), (0.0, 10.0, 2.5), (0.0, 16.0, 2.2), (-3.0, 12.0, 1.8), (3.0, 12.0, 1.8)];

/// 下強・上強: 連鎖する爆発
const CHAIN_COUNT: i32 = 6;
const CHAIN_FIRST: f32 = 18.0; // 最初の爆発の位置（前方）
const CHAIN_STEP: f32 = 15.0; // 爆発どうしの間隔
const CHAIN_GAP: i32 = 5; // 次の爆発までのフレーム
const CHAIN_DAMAGE: f32 = 5.0;
const CHAIN_SIZE: f32 = 9.0;
const CHAIN_EFFECT: &str = "samusd_atk_bomb";

/// 空前: 小爆発に合わせて撃つビーム弾
const SHOT_EFFECT: &str = "samusd_cshot_hold";
const SHOT_SCALE: f32 = 0.5;
const SHOT_SPEED: f32 = 3.5;
const SHOT_LIFE: i32 = 45;
const SHOT_DAMAGE: f32 = 3.0;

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
static mut RAND_STATE: u32 = 0x1357_9bdf;
static mut REMOTE_NEXT: [usize; 8] = [0; 8];
static mut REMOTE_CLEAR: [[i32; 4]; 8] = [[0; 4]; 8];

static mut BURNING: [bool; 8] = [false; 8];
static mut AURA_EFF: [[u32; 5]; 8] = [[0; 5]; 8];

static mut CHAIN_DONE: [bool; 8] = [false; 8]; // この下強・上強で、もう連鎖を出したか
const MAX_CHAIN: usize = 24;
static mut CH_ON: [[bool; MAX_CHAIN]; 8] = [[false; MAX_CHAIN]; 8];
static mut CH_WAIT: [[i32; MAX_CHAIN]; 8] = [[0; MAX_CHAIN]; 8];
static mut CH_X: [[f32; MAX_CHAIN]; 8] = [[0.0; MAX_CHAIN]; 8];
static mut CH_Y: [[f32; MAX_CHAIN]; 8] = [[0.0; MAX_CHAIN]; 8];

static mut FAIR_PREV_HIT: [bool; 8] = [false; 8];
const MAX_SHOTS: usize = 24;
static mut SH_ON: [[bool; MAX_SHOTS]; 8] = [[false; MAX_SHOTS]; 8];
static mut SH_X: [[f32; MAX_SHOTS]; 8] = [[0.0; MAX_SHOTS]; 8];
static mut SH_Y: [[f32; MAX_SHOTS]; 8] = [[0.0; MAX_SHOTS]; 8];
static mut SH_VX: [[f32; MAX_SHOTS]; 8] = [[0.0; MAX_SHOTS]; 8];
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
unsafe fn update_aura(boma: *mut app::BattleObjectModuleAccessor, e: usize) {
    let s = PostureModule::scale(boma);
    let x = PostureModule::pos_x(boma);
    let y = PostureModule::pos_y(boma);
    let lr = PostureModule::lr(boma);
    for (k, (ox, oy, sc)) in AURA_SPOTS.iter().enumerate() {
        let px = x + ox * lr * s;
        let py = y + oy * s;
        let mut h = AURA_EFF[e][k];
        if h == 0 || !EffectModule::is_exist_effect(boma, h) {
            h = effect_at(boma, AURA_EFFECT, px, py, sc * s * 0.5);
            AURA_EFF[e][k] = h;
        }
        if h != 0 {
            EffectModule::set_pos(boma, h, &Vector3f { x: px, y: py, z: 0.0 });
        }
    }
}

unsafe fn kill_aura(boma: *mut app::BattleObjectModuleAccessor, e: usize) {
    for k in 0..5 {
        if AURA_EFF[e][k] != 0 {
            EffectModule::kill(boma, AURA_EFF[e][k], false, false);
            AURA_EFF[e][k] = 0;
        }
    }
}

// ---- 連鎖する爆発 ----
unsafe fn start_chain(boma: *mut app::BattleObjectModuleAccessor, e: usize) {
    let s = PostureModule::scale(boma);
    let lr = PostureModule::lr(boma);
    let x = PostureModule::pos_x(boma);
    let y = PostureModule::pos_y(boma) + 3.0 * s;
    let mut n = 0;
    for k in 0..MAX_CHAIN {
        if n >= CHAIN_COUNT {
            break;
        }
        if CH_ON[e][k] {
            continue;
        }
        CH_ON[e][k] = true;
        CH_WAIT[e][k] = n * CHAIN_GAP + 1;
        CH_X[e][k] = x + lr * (CHAIN_FIRST + n as f32 * CHAIN_STEP) * s;
        CH_Y[e][k] = y;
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
        effect_at(boma, CHAIN_EFFECT, x, y, 1.3);
        remote_attack(fighter, e, x, y, CHAIN_DAMAGE, 80, 60, 40, CHAIN_SIZE);
    }
}

// ---- 空前のビーム弾 ----
unsafe fn fire_shot(boma: *mut app::BattleObjectModuleAccessor, e: usize) {
    let s = PostureModule::scale(boma);
    let lr = PostureModule::lr(boma);
    for k in 0..MAX_SHOTS {
        if SH_ON[e][k] {
            continue;
        }
        SH_ON[e][k] = true;
        SH_X[e][k] = PostureModule::pos_x(boma) + lr * 14.0 * s;
        SH_Y[e][k] = PostureModule::pos_y(boma) + (8.0 + (rand01() * 2.0 - 1.0) * 3.0) * s;
        SH_VX[e][k] = lr * SHOT_SPEED;
        SH_T[e][k] = 0;
        SH_EFF[e][k] = effect_at(boma, SHOT_EFFECT, SH_X[e][k], SH_Y[e][k], SHOT_SCALE);
        return;
    }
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
        SH_T[e][k] += 1;
        let (x, y, vx) = (SH_X[e][k], SH_Y[e][k], SH_VX[e][k]);
        if SH_T[e][k] > SHOT_LIFE || wall_hit(boma, x, y, vx, 0.0) {
            kill_shot(boma, e, k);
            continue;
        }
        SH_X[e][k] += vx;
        let mut hit = false;
        for i in 0..fighter_count() {
            if let Some(tb) = fighter_at(i) {
                if !is_enemy(e, i, tb) {
                    continue;
                }
                let tx = PostureModule::pos_x(tb);
                let ty = PostureModule::pos_y(tb) + 8.0 * PostureModule::scale(tb);
                if (tx - SH_X[e][k]).powi(2) + (ty - y).powi(2) <= 9.0 * 9.0 {
                    remote_attack(fighter, e, tx, ty, SHOT_DAMAGE, 361, 40, 25, 7.0);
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
            SH_EFF[e][k] = effect_at(boma, SHOT_EFFECT, SH_X[e][k], y, SHOT_SCALE);
        } else {
            EffectModule::set_pos(boma, h, &Vector3f { x: SH_X[e][k], y, z: 0.0 });
        }
    }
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
    PostureModule::set_pos(boma, &Vector3f { x: bx, y: by, z: 0.0 });
    HitModule::set_whole(boma, app::HitStatus(*HIT_STATUS_NORMAL), 0);
    PostureModule::set_lr(boma, BLINK_LR[e]);
    PostureModule::update_rot_y_lr(boma);
    let s = PostureModule::scale(boma);
    let hx = bx + BLINK_LR[e] * 12.0 * s;
    let hy = by + 9.0 * s;
    effect_at(boma, CHAIN_EFFECT, hx, hy, 1.6);
    remote_attack(fighter, e, hx, hy, BLINK_DAMAGE, 361, BLINK_KBG, BLINK_BKB, 11.0);
    let grounded = StatusModule::situation_kind(boma) == *SITUATION_KIND_GROUND;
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
        if BLINK_T[e] > 0 {
            BLINK_T[e] = 0;
            HitModule::set_whole(boma, app::HitStatus(*HIT_STATUS_NORMAL), 0);
        }
        return;
    }

    // 空中ジャンプが何回でもできる（使った回数を、地上ジャンプ1回分に戻し続ける）
    if StatusModule::situation_kind(boma) == *SITUATION_KIND_AIR && WorkModule::get_int(boma, *FIGHTER_INSTANCE_WORK_ID_INT_JUMP_COUNT) > 1 {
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
            fire_shot(boma, e);
        }
        FAIR_PREV_HIT[e] = hit;
    } else {
        FAIR_PREV_HIT[e] = false;
    }

    // 下B: ボムを消して、十文字爆弾を置く
    if st == *FIGHTER_STATUS_KIND_SPECIAL_LW {
        let bomb = *FIGHTER_SAMUSD_GENERATE_ARTICLE_BOMB;
        if ArticleModule::get_active_num(boma, bomb) > 0 {
            ArticleModule::remove_exist(boma, bomb, app::ArticleOperationTarget(*ARTICLE_OPE_TARGET_ALL));
        }
        if started && !ItemModule::is_have_item(boma, 0) {
            ItemModule::have_item(boma, ItemKind(*ITEM_KIND_CROSSBOMB), 0, 0, false, false);
            if ItemModule::is_have_item(boma, 0) {
                ItemModule::drop_item(boma, 0.0, 0.0, 0);
            }
        }
    }

    if is_cpu(e) {
        let x = PostureModule::pos_x(boma);
        let y = PostureModule::pos_y(boma);
        cpu_brain(boma, e, st, x, y);
    }
    update_blink(fighter, e);
    update_chain(fighter, e);
    update_shots(fighter, e);
}

#[skyline::main(name = "raven_beak")]
pub fn main() {
    Agent::new("samusd")
        .on_line(Main, samusd_frame)
        .install();
}
