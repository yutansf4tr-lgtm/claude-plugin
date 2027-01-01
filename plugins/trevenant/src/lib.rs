//! Trevenant（ミュウツーの2番目のカラー = 内部値1）用プラグイン（trevenant）
//!
//! 基本性能:
//!   - いつも大きさが2倍 / ふっとばされやすさ0.5倍 / 歩く・走るが遅い
//!   - いつも空を飛んでいる: スティックの方向へゆっくり移動。着地しない（地上に降りたらすぐ飛び上がる）
//!     ふっとばされている間は飛行が止まる
//!   - ダークエネルギー: ダーク技を使ってから5秒たつとチャージ（頭の上が紫に光る）。
//!     チャージ中に下の技を出すと、ふつうの技の代わりにダーク技が出る（チャージを使い切る）
//!
//! ダーク技:
//!   空N: 大きめの弱いダークボール6個が、出た場所を中心に回りながら広がる（壁を通りぬける）。1秒おきに3回。
//!        回る向きは使うたびに入れかわる
//!   空上: 最大サイズのダークボール3個が頭上に現れ、勢いをつけてから1個ずつ敵のいた場所へ飛びこむ。壁や敵で爆発
//!   空前: 小さいダークボールを前方5方向へ
//!   空後: 後ろにダークボール。壁や床で何度も跳ね返る
//!   空下: 巨大な「ねんりき」のエフェクトが真下に出て、触れた敵は小さくなる（時間で戻る）
//!   下B : 溜め（元の下Bを0.5倍速）のあと、目から前へまっすぐ貫通レーザー
//! そのほか:
//!   空下はいつもとても遅い / 上Bはテレポートするまでが0.3倍速

#![allow(non_snake_case)]

use smash::app::{self, lua_bind::*, sv_battle_object};
use smash::hash40;
use smash::lib::lua_const::*;
use smash::lua2cpp::L2CFighterCommon;
use smash::phx::{Hash40, Vector2f, Vector3f};
use smash_script::*;
use smashline::*;

// ===== 調整用の数字 =====
const TREVENANT_COLOR: i32 = 1;
const SCALE: f32 = 2.0;
const SETUP_FRAMES: i32 = 120;
const KNOCKBACK_TAKEN_MUL: f32 = 0.5;
const MOVE_SPEED_MUL: f32 = 0.7;

/// 飛行: 1フレームに動く距離（スティックを倒しきったとき）
const FLY_SPEED: f32 = 0.8;
/// 地面からこの高さより下には降りない（着地しないように）
const HOVER_HEIGHT: f32 = 6.0;

/// ダークエネルギーがたまるまで（300 = 5秒）
const DARK_CHARGE: i32 = 300;

/// ダークボールの見た目
const BALL_EFFECT: &str = "mewtwo_shadowball";
const BOMB_EFFECT: &str = "mewtwo_shadowball_bomb";

/// 空N
const NAIR_WAVES: i32 = 3;
const NAIR_WAVE_GAP: i32 = 60;
const NAIR_SCALE: f32 = 1.6;
const NAIR_GROW: f32 = 1.3; // 1フレームに広がる量
const NAIR_SPIN: f32 = 3.0; // 1フレームに回る角度（度）
const NAIR_LIFE: i32 = 100;
const NAIR_DAMAGE: f32 = 3.0;

/// 空上
const UAIR_SCALE: f32 = 3.0;
const UAIR_HOVER: i32 = 40; // 頭上で止まっている時間
const UAIR_GAP: i32 = 20; // 1個ずつ飛びこむ間隔
const UAIR_SPEED: f32 = 4.0;
const UAIR_DAMAGE: f32 = 16.0;
const UAIR_BLAST: f32 = 22.0; // 爆発の大きさ

/// 空前
const FAIR_SCALE: f32 = 0.7;
const FAIR_SPEED: f32 = 3.5;
const FAIR_LIFE: i32 = 50;
const FAIR_DAMAGE: f32 = 4.0;

/// 空後
const BAIR_SCALE: f32 = 1.2;
const BAIR_SPEED: f32 = 3.0;
const BAIR_GRAVITY: f32 = 0.12;
const BAIR_BOUNCES: i32 = 6;
const BAIR_LIFE: i32 = 240;
const BAIR_DAMAGE: f32 = 7.0;

/// 空下
const DAIR_RATE: f32 = 0.4;
const DAIR_EFFECT: &str = "mewtwo_nenriki";
const DAIR_EFFECT_SCALE: f32 = 2.5;
const DAIR_EFFECT_ROT: f32 = -90.0; // 真下に向ける（ずれていたらここを変える）
const DAIR_AREA_W: f32 = 30.0; // 真下の範囲（左右）
const DAIR_AREA_H: f32 = 80.0; // 真下の範囲（深さ）
const DAIR_DAMAGE: f32 = 6.0;
const SHRINK_MUL: f32 = 0.5;
const SHRINK_TIME: i32 = 600; // 10秒

/// 上B
const UPB_START_RATE: f32 = 0.3;

/// 下B（レーザー）
const DOWNB_RATE: f32 = 0.5;
const LASER_EFFECT: &str = "mewtwo_final_shot";
const LASER_LEN: f32 = 220.0;
const LASER_EYE_Y: f32 = 16.0; // 足元から目までの高さ（大きさ1のとき）
const LASER_SHOW: i32 = 30;
const LASER_DAMAGE: f32 = 16.0;
const LASER_SIZE: f32 = 7.0;
/// レーザーの見た目の候補（見比べモード）。下Bのレーザーを撃つたびに次の候補へ。頭の上の光の数 = 番号
/// (向き x, 向き y, 向き z, 伸ばす向き: 0 = x / 1 = y / 2 = z, 伸ばす倍率)
const LASER_CANDIDATES: [(f32, f32, f32, i32, f32); 3] = [
    (0.0, 0.0, 0.0, 0, 10.0),
    (0.0, 90.0, 0.0, 2, 10.0),
    (0.0, 0.0, -90.0, 1, 10.0),
];
const LASER_COMPARE_MODE: bool = true;
const LASER_PICK: usize = 0;

const REMOTE_ATTACK_IDS: [u64; 4] = [4, 5, 6, 7];
// ========================

extern "C" {
    #[link_name = "\u{1}_ZN3lib9SingletonIN3app14FighterManagerEE9instance_E"]
    static FIGHTER_MANAGER: *mut app::FighterManager;
}

// ---- ダークボール ----
const K_SPIRAL: u8 = 1;
const K_STRAIGHT: u8 = 2;
const K_BOUNCE: u8 = 3;
const K_DIVE: u8 = 4;

#[derive(Clone, Copy)]
struct Ball {
    on: bool,
    kind: u8,
    wait: i32,
    t: i32,
    life: i32,
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    scale: f32,
    dmg: f32,
    range: f32,
    eff: u32,
    cx: f32,
    cy: f32,
    r: f32,
    ang: f32,
    dang: f32,
    bounces: i32,
    hit_cd: i32,
    dive_at: i32,
    ox: f32,
    oy: f32,
}
const EMPTY_BALL: Ball = Ball {
    on: false, kind: 0, wait: 0, t: 0, life: 0, x: 0.0, y: 0.0, vx: 0.0, vy: 0.0, scale: 1.0, dmg: 0.0,
    range: 0.0, eff: 0, cx: 0.0, cy: 0.0, r: 0.0, ang: 0.0, dang: 0.0, bounces: 0, hit_cd: 0, dive_at: 0,
    ox: 0.0, oy: 0.0,
};
const MAX_BALLS: usize = 48;
static mut BALLS: [[Ball; MAX_BALLS]; 8] = [[EMPTY_BALL; MAX_BALLS]; 8];

static mut SETUP_T: [i32; 8] = [0; 8];
static mut MOVE_ON: [bool; 8] = [false; 8];
static mut MOVE_PREV_X: [f32; 8] = [0.0; 8];
static mut MOVE_ADDED: [f32; 8] = [0.0; 8];
static mut PREV_ST: [i32; 8] = [-1; 8];
static mut PREV_MOTION: [u64; 8] = [0; 8];
static mut PREV_FRAME: [f32; 8] = [0.0; 8];
static mut ST_T: [i32; 8] = [0; 8];
static mut DARK_T: [i32; 8] = [0; 8];
static mut NAIR_DIR: [f32; 8] = [1.0; 8];
static mut DAIR_ARMED: [bool; 8] = [false; 8];
static mut LASER_ARMED: [bool; 8] = [false; 8];
static mut LASER_EFF: [u32; 8] = [0; 8];
static mut LASER_T: [i32; 8] = [0; 8];
static mut LASER_CAND: [usize; 8] = [0; 8];
static mut LASER_STARTED: [bool; 8] = [false; 8];
static mut SHRINK_T: [i32; 8] = [0; 8];
static mut SHRINK_BASE: [f32; 8] = [1.0; 8];
static mut REMOTE_NEXT: [usize; 8] = [0; 8];
static mut REMOTE_CLEAR: [[i32; 4]; 8] = [[0; 4]; 8];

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

/// 敵の体の中心あたり
unsafe fn body_pos(t: *mut app::BattleObjectModuleAccessor) -> (f32, f32) {
    (PostureModule::pos_x(t), PostureModule::pos_y(t) + 8.0 * PostureModule::scale(t))
}

unsafe fn nearest_enemy_pos(e: usize, x: f32, y: f32) -> Option<(f32, f32)> {
    let mut best = None;
    let mut best_d = f32::MAX;
    for i in 0..fighter_count() {
        if let Some(tb) = fighter_at(i) {
            if !is_enemy(e, i, tb) {
                continue;
            }
            let (tx, ty) = body_pos(tb);
            let d = (tx - x).powi(2) + (ty - y).powi(2);
            if d < best_d {
                best_d = d;
                best = Some((tx, ty));
            }
        }
    }
    best
}

unsafe fn flash(boma: *mut app::BattleObjectModuleAccessor, x: f32, y: f32, scale: f32, purple: bool) {
    let h = EffectModule::req(boma, Hash40::new("sys_smash_flash"), &Vector3f { x, y, z: 0.0 }, &Vector3f { x: 0.0, y: 0.0, z: 0.0 }, scale, 0, -1, false, 0) as u32;
    if purple && h != 0 {
        EffectModule::set_rgb(boma, h, 0.7, 0.2, 1.0);
    }
}

unsafe fn wall_hit(boma: *mut app::BattleObjectModuleAccessor, x: f32, y: f32, dx: f32, dy: f32) -> bool {
    (GroundModule::ray_check(boma, &Vector2f { x, y }, &Vector2f { x: dx, y: dy }, true) as u64) != 0
}

/// 離れた場所に攻撃判定を出す（2フレーム後に消える）。
/// 攻撃判定の位置と大きさはファイターの大きさ（2倍）で拡大されるので、その分を割って渡す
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
        Hash40::new("collision_attr_purple"), *ATTACK_SOUND_LEVEL_M, *COLLISION_SOUND_ATTR_MAGIC, *ATTACK_REGION_MAGIC,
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

unsafe fn new_ball(e: usize) -> Option<&'static mut Ball> {
    for b in BALLS[e].iter_mut() {
        if !b.on {
            *b = EMPTY_BALL;
            b.on = true;
            return Some(b);
        }
    }
    None
}

unsafe fn kill_ball(boma: *mut app::BattleObjectModuleAccessor, b: &mut Ball) {
    b.on = false;
    if b.eff != 0 {
        EffectModule::kill(boma, b.eff, false, false);
        b.eff = 0;
    }
}

unsafe fn ball_effect(boma: *mut app::BattleObjectModuleAccessor, b: &Ball) -> u32 {
    EffectModule::req(boma, Hash40::new(BALL_EFFECT), &Vector3f { x: b.x, y: b.y, z: 0.0 }, &Vector3f { x: 0.0, y: 0.0, z: 0.0 }, b.scale, 0, -1, false, 0) as u32
}

unsafe fn explode(fighter: &mut L2CFighterCommon, e: usize, x: f32, y: f32) {
    let boma = fighter.module_accessor;
    EffectModule::req(boma, Hash40::new(BOMB_EFFECT), &Vector3f { x, y, z: 0.0 }, &Vector3f { x: 0.0, y: 0.0, z: 0.0 }, 2.0, 0, -1, false, 0);
    remote_attack(fighter, e, x, y, UAIR_DAMAGE, 361, 80, 50, UAIR_BLAST);
}

unsafe fn update_balls(fighter: &mut L2CFighterCommon, e: usize) {
    let boma = fighter.module_accessor;
    let (mx, my) = (PostureModule::pos_x(boma), PostureModule::pos_y(boma));
    for k in 0..MAX_BALLS {
        let mut b = BALLS[e][k];
        if !b.on {
            continue;
        }
        if b.wait > 0 {
            b.wait -= 1;
            BALLS[e][k] = b;
            if b.wait > 0 {
                continue;
            }
        }
        b.t += 1;
        if b.hit_cd > 0 {
            b.hit_cd -= 1;
        }
        let mut dead = false;
        let mut boom = false;
        match b.kind {
            K_SPIRAL => {
                b.r += NAIR_GROW;
                b.ang += b.dang;
                b.x = b.cx + b.r * b.ang.to_radians().cos();
                b.y = b.cy + b.r * b.ang.to_radians().sin();
            }
            K_STRAIGHT => {
                if wall_hit(boma, b.x, b.y, b.vx, b.vy) {
                    dead = true;
                }
                b.x += b.vx;
                b.y += b.vy;
            }
            K_BOUNCE => {
                b.vy -= BAIR_GRAVITY;
                if b.vx.abs() > 0.01 && wall_hit(boma, b.x, b.y, b.vx, 0.0) {
                    b.vx = -b.vx;
                    b.bounces -= 1;
                }
                if b.vy.abs() > 0.01 && wall_hit(boma, b.x, b.y, 0.0, b.vy) {
                    b.vy = if b.vy < 0.0 { BAIR_SPEED * 1.2 } else { -b.vy };
                    b.bounces -= 1;
                }
                if b.bounces < 0 {
                    dead = true;
                }
                b.x += b.vx;
                b.y += b.vy;
            }
            K_DIVE => {
                if b.t < b.dive_at {
                    // 頭上でついてくる。飛びこむ直前は、勢いをつけるため少し下がる
                    let mut tx = mx + b.ox;
                    let mut ty = my + b.oy;
                    let left = b.dive_at - b.t;
                    if left < 12 {
                        if let Some((ex, ey)) = nearest_enemy_pos(e, b.x, b.y) {
                            let (dx, dy) = (b.x - ex, b.y - ey);
                            let d = (dx * dx + dy * dy).sqrt().max(1.0);
                            let back = (12 - left) as f32 * 0.8;
                            tx += dx / d * back;
                            ty += dy / d * back;
                        }
                    }
                    b.x += (tx - b.x) * 0.3;
                    b.y += (ty - b.y) * 0.3;
                } else {
                    if b.t == b.dive_at {
                        let (ex, ey) = nearest_enemy_pos(e, b.x, b.y).unwrap_or((b.x, b.y - 100.0));
                        let (dx, dy) = (ex - b.x, ey - b.y);
                        let d = (dx * dx + dy * dy).sqrt().max(1.0);
                        b.vx = dx / d * UAIR_SPEED;
                        b.vy = dy / d * UAIR_SPEED;
                        flash(boma, b.x, b.y, 0.5, true);
                    }
                    if wall_hit(boma, b.x, b.y, b.vx, b.vy) {
                        boom = true;
                    }
                    b.x += b.vx;
                    b.y += b.vy;
                }
            }
            _ => dead = true,
        }

        // 敵に当たったか（空上は飛びこんでいる間だけ）
        let can_hit = b.kind != K_DIVE || b.t >= b.dive_at;
        if can_hit && !dead && !boom && b.hit_cd <= 0 {
            for i in 0..fighter_count() {
                let tb = match fighter_at(i) {
                    Some(tb) => tb,
                    None => continue,
                };
                if !is_enemy(e, i, tb) {
                    continue;
                }
                let (tx, ty) = body_pos(tb);
                if (tx - b.x).powi(2) + (ty - b.y).powi(2) > b.range * b.range {
                    continue;
                }
                match b.kind {
                    K_DIVE => boom = true,
                    K_SPIRAL => {
                        // 通りぬける弱い玉: 少し間をあけて何度か当たる
                        remote_attack(fighter, e, tx, ty, b.dmg, 361, 40, 30, 8.0);
                        b.hit_cd = 15;
                    }
                    _ => {
                        remote_attack(fighter, e, tx, ty, b.dmg, 361, 60, 35, 8.0);
                        dead = true;
                    }
                }
                break;
            }
        }
        if b.t > b.life {
            if b.kind == K_DIVE {
                boom = true;
            } else {
                dead = true;
            }
        }
        if boom {
            explode(fighter, e, b.x, b.y);
            dead = true;
        }
        if dead {
            kill_ball(boma, &mut b);
            BALLS[e][k] = b;
            continue;
        }
        if b.eff == 0 || !EffectModule::is_exist_effect(boma, b.eff) {
            b.eff = ball_effect(boma, &b);
        }
        if b.eff != 0 {
            EffectModule::set_pos(boma, b.eff, &Vector3f { x: b.x, y: b.y, z: 0.0 });
        }
        BALLS[e][k] = b;
    }
}

// ---- 各ダーク技 ----
unsafe fn dark_nair(e: usize, x: f32, y: f32) {
    let dir = NAIR_DIR[e];
    NAIR_DIR[e] = -dir;
    for w in 0..NAIR_WAVES {
        for n in 0..6 {
            if let Some(b) = new_ball(e) {
                b.kind = K_SPIRAL;
                b.wait = w * NAIR_WAVE_GAP + 1;
                b.cx = x;
                b.cy = y;
                b.x = x;
                b.y = y;
                b.r = 4.0;
                b.ang = n as f32 * 60.0;
                b.dang = NAIR_SPIN * dir;
                b.life = NAIR_LIFE;
                b.scale = NAIR_SCALE;
                b.dmg = NAIR_DAMAGE;
                b.range = 10.0;
            }
        }
    }
}

unsafe fn dark_uair(e: usize, x: f32, y: f32) {
    for n in 0..3 {
        if let Some(b) = new_ball(e) {
            b.kind = K_DIVE;
            b.wait = 1;
            b.ox = (n as f32 - 1.0) * 22.0 * SCALE;
            b.oy = 30.0 * SCALE;
            b.x = x + b.ox;
            b.y = y + b.oy;
            b.dive_at = UAIR_HOVER + n * UAIR_GAP;
            b.life = b.dive_at + 90;
            b.scale = UAIR_SCALE;
            b.range = 14.0;
        }
    }
}

unsafe fn dark_fair(e: usize, x: f32, y: f32, lr: f32) {
    for n in 0..5 {
        let a = (n as f32 - 2.0) * 15.0;
        let wa = if lr > 0.0 { a } else { 180.0 - a };
        if let Some(b) = new_ball(e) {
            b.kind = K_STRAIGHT;
            b.wait = 1;
            b.x = x + lr * 10.0 * SCALE;
            b.y = y;
            b.vx = wa.to_radians().cos() * FAIR_SPEED;
            b.vy = wa.to_radians().sin() * FAIR_SPEED;
            b.life = FAIR_LIFE;
            b.scale = FAIR_SCALE;
            b.dmg = FAIR_DAMAGE;
            b.range = 8.0;
        }
    }
}

unsafe fn dark_bair(e: usize, x: f32, y: f32, lr: f32) {
    if let Some(b) = new_ball(e) {
        b.kind = K_BOUNCE;
        b.wait = 1;
        b.x = x - lr * 10.0 * SCALE;
        b.y = y;
        b.vx = -lr * BAIR_SPEED;
        b.vy = 1.0;
        b.bounces = BAIR_BOUNCES;
        b.life = BAIR_LIFE;
        b.scale = BAIR_SCALE;
        b.dmg = BAIR_DAMAGE;
        b.range = 10.0;
    }
}

/// 空下: 真下に巨大な「ねんりき」。範囲の敵を小さくする
unsafe fn dark_dair_fire(fighter: &mut L2CFighterCommon, e: usize) {
    let boma = fighter.module_accessor;
    let x = PostureModule::pos_x(boma);
    let y = PostureModule::pos_y(boma);
    let ey = y - DAIR_AREA_H * 0.4;
    EffectModule::req(boma, Hash40::new(DAIR_EFFECT), &Vector3f { x, y: ey, z: 0.0 }, &Vector3f { x: 0.0, y: 0.0, z: DAIR_EFFECT_ROT }, DAIR_EFFECT_SCALE, 0, -1, false, 0);
    for i in 0..fighter_count() {
        let tb = match fighter_at(i) {
            Some(tb) => tb,
            None => continue,
        };
        if !is_enemy(e, i, tb) {
            continue;
        }
        let (tx, ty) = body_pos(tb);
        if (tx - x).abs() <= DAIR_AREA_W && ty <= y + 10.0 && ty >= y - DAIR_AREA_H {
            remote_attack(fighter, e, tx, ty, DAIR_DAMAGE, 270, 40, 30, 8.0);
            let i = i as usize;
            if SHRINK_T[i] <= 0 {
                SHRINK_BASE[i] = PostureModule::scale(tb);
            }
            SHRINK_T[i] = SHRINK_TIME;
        }
    }
}

/// 小さくなった敵の大きさを保つ・時間がたったら戻す
unsafe fn update_shrink() {
    for i in 0..8 {
        if SHRINK_T[i] <= 0 {
            continue;
        }
        let tb = match fighter_at(i as i32) {
            Some(tb) => tb,
            None => {
                SHRINK_T[i] = 0;
                continue;
            }
        };
        SHRINK_T[i] -= 1;
        let want = if SHRINK_T[i] > 0 { SHRINK_BASE[i] * SHRINK_MUL } else { SHRINK_BASE[i] };
        if StatusModule::status_kind(tb) == *FIGHTER_STATUS_KIND_DEAD {
            SHRINK_T[i] = 0;
            PostureModule::set_scale(tb, SHRINK_BASE[i], false);
            continue;
        }
        if (PostureModule::scale(tb) - want).abs() > 0.001 {
            PostureModule::set_scale(tb, want, false);
        }
    }
}

/// 下B: 目からまっすぐ貫通レーザー
unsafe fn fire_laser(fighter: &mut L2CFighterCommon, e: usize) {
    let boma = fighter.module_accessor;
    let s = PostureModule::scale(boma).max(0.1);
    let lr = PostureModule::lr(boma);
    let x = PostureModule::pos_x(boma);
    let y = PostureModule::pos_y(boma);
    let ey = y + LASER_EYE_Y * s;
    let ex = x + lr * 4.0 * s;
    // 見比べモード
    if LASER_COMPARE_MODE {
        if LASER_STARTED[e] {
            LASER_CAND[e] = (LASER_CAND[e] + 1) % LASER_CANDIDATES.len();
        }
        LASER_STARTED[e] = true;
        for n in 0..=LASER_CAND[e] {
            flash(boma, x, y + 30.0 * s + n as f32 * 6.0, 0.3, false);
        }
    } else {
        LASER_CAND[e] = LASER_PICK;
    }
    let (rx, ry, rz, axis, len) = LASER_CANDIDATES[LASER_CAND[e]];
    let ry = if lr > 0.0 { ry } else { ry + 180.0 };
    let center = Vector3f { x: ex + lr * LASER_LEN * 0.5, y: ey, z: 0.0 };
    if LASER_EFF[e] != 0 {
        EffectModule::kill(boma, LASER_EFF[e], false, false);
    }
    let h = EffectModule::req(boma, Hash40::new(LASER_EFFECT), &center, &Vector3f { x: rx, y: ry, z: rz }, 1.0, 0, -1, false, 0) as u32;
    if h != 0 {
        let sc = match axis {
            0 => Vector3f { x: len, y: 1.0, z: 1.0 },
            1 => Vector3f { x: 1.0, y: len, z: 1.0 },
            _ => Vector3f { x: 1.0, y: 1.0, z: len },
        };
        EffectModule::set_scale(boma, h, &sc);
    }
    LASER_EFF[e] = h;
    LASER_T[e] = LASER_SHOW;
    EffectModule::req(boma, Hash40::new("mewtwo_kanasibari_eye"), &Vector3f { x: ex, y: ey, z: 0.0 }, &Vector3f { x: 0.0, y: 0.0, z: 0.0 }, 1.5, 0, -1, false, 0);
    // 攻撃判定: 目から前へ LASER_LEN の細長いカプセル（1発・貫通）
    let slot = REMOTE_NEXT[e] % REMOTE_ATTACK_IDS.len();
    REMOTE_NEXT[e] += 1;
    REMOTE_CLEAR[e][slot] = 2;
    let z1 = (ex - x) * lr / s;
    let z2 = (ex + lr * LASER_LEN - x) * lr / s;
    let yy = (ey - y) / s;
    macros::ATTACK(
        fighter, REMOTE_ATTACK_IDS[slot], 1, Hash40::new("top"), LASER_DAMAGE, 40, 80, 0, 50, LASER_SIZE / s,
        0.0, yy, z1, Some(0.0), Some(yy), Some(z2),
        1.0, 1.0, *ATTACK_SETOFF_KIND_OFF, *ATTACK_LR_CHECK_POS, false, 0, 0.0, 0,
        false, false, false, false, true,
        *COLLISION_SITUATION_MASK_GA, *COLLISION_CATEGORY_MASK_ALL, *COLLISION_PART_MASK_ALL, false,
        Hash40::new("collision_attr_purple"), *ATTACK_SOUND_LEVEL_L, *COLLISION_SOUND_ATTR_FIRE, *ATTACK_REGION_MAGIC,
    );
}

// ---- 飛行 ----
unsafe fn is_ground_idle(st: i32) -> bool {
    st == *FIGHTER_STATUS_KIND_WAIT
        || st == *FIGHTER_STATUS_KIND_WALK
        || st == *FIGHTER_STATUS_KIND_DASH
        || st == *FIGHTER_STATUS_KIND_RUN
        || st == *FIGHTER_STATUS_KIND_TURN
        || st == *FIGHTER_STATUS_KIND_TURN_DASH
        || st == *FIGHTER_STATUS_KIND_TURN_RUN
        || st == *FIGHTER_STATUS_KIND_RUN_BRAKE
        || st == *FIGHTER_STATUS_KIND_SQUAT
        || st == *FIGHTER_STATUS_KIND_SQUAT_WAIT
        || st == *FIGHTER_STATUS_KIND_SQUAT_RV
        || st == *FIGHTER_STATUS_KIND_LANDING
        || st == *FIGHTER_STATUS_KIND_LANDING_LIGHT
}

unsafe fn fly(boma: *mut app::BattleObjectModuleAccessor, e: usize, st: i32) {
    let in_air = StatusModule::situation_kind(boma) == *SITUATION_KIND_AIR;
    // 地上で動ける状態になったら、すぐ飛び上がる
    if !in_air {
        if is_ground_idle(st) {
            StatusModule::change_status_request_from_script(boma, *FIGHTER_STATUS_KIND_JUMP_SQUAT, true);
        }
        return;
    }
    let flying = st == *FIGHTER_STATUS_KIND_FALL
        || st == *FIGHTER_STATUS_KIND_FALL_AERIAL
        || st == *FIGHTER_STATUS_KIND_JUMP_AERIAL
        || st == *FIGHTER_STATUS_KIND_ATTACK_AIR
        || st == *FIGHTER_STATUS_KIND_DAMAGE_FALL
        || (st == *FIGHTER_STATUS_KIND_JUMP && ST_T[e] > 12); // 飛び上がりの勢いが少し出てから
    if !flying {
        return;
    }
    KineticModule::clear_speed_energy_id(boma, *FIGHTER_KINETIC_ENERGY_ID_GRAVITY);
    KineticModule::clear_speed_energy_id(boma, *FIGHTER_KINETIC_ENERGY_ID_CONTROL);
    let mut sx = ControlModule::get_stick_x(boma);
    let mut sy = ControlModule::get_stick_y(boma);
    if sx.abs() < 0.2 {
        sx = 0.0;
    }
    if sy.abs() < 0.2 {
        sy = 0.0;
    }
    let x = PostureModule::pos_x(boma);
    let y = PostureModule::pos_y(boma);
    let mut dx = sx * FLY_SPEED;
    let mut dy = sy * FLY_SPEED;
    // 壁には入らない
    if dx.abs() > 0.001 && wall_hit(boma, x, y + 6.0, dx * 4.0, 0.0) {
        dx = 0.0;
    }
    // 地面に近いときは下がらず、少し浮き上がる（着地しない）
    if wall_hit(boma, x, y + 1.0, 0.0, -HOVER_HEIGHT) {
        if dy < 0.0 {
            dy = 0.0;
        }
        dy += 0.6;
    }
    if dy > 0.0 && wall_hit(boma, x, y + 20.0 * SCALE, 0.0, dy * 3.0) {
        dy = 0.0;
    }
    if dx.abs() > 0.0001 || dy.abs() > 0.0001 {
        PostureModule::add_pos(boma, &Vector3f { x: dx, y: dy, z: 0.0 });
    }
}

unsafe fn slow_move(boma: *mut app::BattleObjectModuleAccessor, e: usize) {
    let st = StatusModule::status_kind(boma);
    let moving = st == *FIGHTER_STATUS_KIND_WALK
        || st == *FIGHTER_STATUS_KIND_DASH
        || st == *FIGHTER_STATUS_KIND_TURN_DASH
        || st == *FIGHTER_STATUS_KIND_RUN;
    let x = PostureModule::pos_x(boma);
    if moving {
        if MOVE_ON[e] {
            let natural = (x - MOVE_PREV_X[e]) - MOVE_ADDED[e];
            let back = natural * (MOVE_SPEED_MUL - 1.0);
            if back.abs() > 0.001 {
                PostureModule::add_pos(boma, &Vector3f { x: back, y: 0.0, z: 0.0 });
            }
            MOVE_ADDED[e] = back;
        } else {
            MOVE_ON[e] = true;
            MOVE_ADDED[e] = 0.0;
        }
        MOVE_PREV_X[e] = x;
    } else {
        MOVE_ON[e] = false;
    }
}

unsafe extern "C" fn mewtwo_frame(fighter: &mut L2CFighterCommon) {
    let boma = fighter.module_accessor;
    if WorkModule::get_int(boma, *FIGHTER_INSTANCE_WORK_ID_INT_COLOR) != TREVENANT_COLOR {
        return;
    }
    let entry = WorkModule::get_int(boma, *FIGHTER_INSTANCE_WORK_ID_INT_ENTRY_ID);
    if entry < 0 || entry >= 8 {
        return;
    }
    let e = entry as usize;

    // 大きさ: 試合開始（登場）のたびに、しばらく設定し続ける
    let st = StatusModule::status_kind(boma);
    if st == *FIGHTER_STATUS_KIND_ENTRY
        || (WorkModule::get_float(boma, *FIGHTER_INSTANCE_WORK_ID_FLOAT_INIT_SCALE) - SCALE).abs() > 0.001
    {
        SETUP_T[e] = 0;
    }
    if SETUP_T[e] < SETUP_FRAMES {
        SETUP_T[e] += 1;
        WorkModule::set_float(boma, SCALE, *FIGHTER_INSTANCE_WORK_ID_FLOAT_INIT_SCALE);
        if (PostureModule::scale(boma) - SCALE).abs() > 0.001 {
            PostureModule::set_scale(boma, SCALE, false);
        }
    }

    DamageModule::set_reaction_mul(boma, KNOCKBACK_TAKEN_MUL);
    clear_remote_attacks(boma, e);
    update_shrink();

    let m = MotionModule::motion_kind(boma);
    let mf = MotionModule::frame(boma);
    let started = st != PREV_ST[e];
    let new_motion = m != PREV_MOTION[e] || mf + 1.0 < PREV_FRAME[e];
    PREV_ST[e] = st;
    PREV_MOTION[e] = m;
    PREV_FRAME[e] = mf;
    ST_T[e] = if started { 0 } else { ST_T[e] + 1 };

    if st == *FIGHTER_STATUS_KIND_DEAD || st == *FIGHTER_STATUS_KIND_ENTRY {
        for k in 0..MAX_BALLS {
            if BALLS[e][k].on {
                let mut b = BALLS[e][k];
                kill_ball(boma, &mut b);
                BALLS[e][k] = b;
            }
        }
        DARK_T[e] = 0;
        LASER_ARMED[e] = false;
        DAIR_ARMED[e] = false;
        return;
    }

    slow_move(boma, e);
    fly(boma, e, st);

    let lr = PostureModule::lr(boma);
    let x = PostureModule::pos_x(boma);
    let y = PostureModule::pos_y(boma);
    let cy = y + 10.0 * SCALE;

    // ダークエネルギー
    if DARK_T[e] < DARK_CHARGE {
        DARK_T[e] += 1;
        if DARK_T[e] == DARK_CHARGE {
            flash(boma, x, y + 25.0 * SCALE, 1.0, true);
        }
    } else if DARK_T[e] % 45 == 0 || ST_T[e] % 45 == 0 {
        flash(boma, x, y + 25.0 * SCALE, 0.35, true);
    }
    let charged = DARK_T[e] >= DARK_CHARGE;

    // 空中攻撃: チャージ中ならダーク技
    if st == *FIGHTER_STATUS_KIND_ATTACK_AIR && (started || new_motion) {
        DAIR_ARMED[e] = false;
        if charged {
            let mut used = true;
            if m == hash40("attack_air_n") {
                dark_nair(e, x, cy);
            } else if m == hash40("attack_air_hi") {
                dark_uair(e, x, y);
            } else if m == hash40("attack_air_f") {
                dark_fair(e, x, cy, lr);
            } else if m == hash40("attack_air_b") {
                dark_bair(e, x, cy, lr);
            } else if m == hash40("attack_air_lw") {
                DAIR_ARMED[e] = true;
            } else {
                used = false;
            }
            if used {
                DARK_T[e] = 0;
            }
        }
    }
    // 空下: いつもとても遅い。ダーク技なら、攻撃判定が出た瞬間に真下へねんりき
    if st == *FIGHTER_STATUS_KIND_ATTACK_AIR && m == hash40("attack_air_lw") {
        MotionModule::set_rate(boma, DAIR_RATE);
        if DAIR_ARMED[e] {
            let mut hit = false;
            for id in 0..4 {
                if AttackModule::is_attack(boma, id, false) {
                    hit = true;
                }
            }
            if hit {
                DAIR_ARMED[e] = false;
                dark_dair_fire(fighter, e);
            }
        }
    } else {
        DAIR_ARMED[e] = false;
    }

    // 上B: テレポートするまでを遅く
    if m == hash40("special_hi_start") || m == hash40("special_air_hi_start") {
        MotionModule::set_rate(boma, UPB_START_RATE);
    }

    // 下B: チャージ中ならレーザー（溜めは0.5倍速、元の下Bの判定が出る瞬間に撃つ）
    if st == *FIGHTER_STATUS_KIND_SPECIAL_LW {
        if started && charged {
            LASER_ARMED[e] = true;
            DARK_T[e] = 0;
        }
        if LASER_ARMED[e] {
            MotionModule::set_rate(boma, DOWNB_RATE);
            let mut hit = false;
            for id in 0..4 {
                if AttackModule::is_attack(boma, id, false) {
                    hit = true;
                }
            }
            if hit {
                LASER_ARMED[e] = false;
                fire_laser(fighter, e);
            }
        }
    } else {
        LASER_ARMED[e] = false;
    }
    if LASER_T[e] > 0 {
        LASER_T[e] -= 1;
        if LASER_T[e] == 0 && LASER_EFF[e] != 0 {
            EffectModule::kill(boma, LASER_EFF[e], false, false);
            LASER_EFF[e] = 0;
        }
    }

    update_balls(fighter, e);
}

#[skyline::main(name = "trevenant")]
pub fn main() {
    Agent::new("mewtwo")
        .on_line(Main, mewtwo_frame)
        .install();
}
