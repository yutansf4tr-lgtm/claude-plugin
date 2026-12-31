//! Trevenant（ミュウツーの2番目のカラー = 内部値1）用プラグイン（trevenant）
//!
//! 基本性能:
//!   - いつも大きさが2倍
//!   - ふっとばされやすさが0.5倍
//!   - 歩く・走る速さが遅い（0.7倍）
//!   - ジャンプで上がる高さが低い（0.75倍）

#![allow(non_snake_case)]

use smash::app::lua_bind::*;
use smash::lib::lua_const::*;
use smash::lua2cpp::L2CFighterCommon;
use smash::phx::Vector3f;
use smashline::*;

// ===== 調整用の数字 =====
/// 効果をつけるカラーの番号（0から数える。2番目のカラー = 1）
const TREVENANT_COLOR: i32 = 1;
/// 大きさ
const SCALE: f32 = 2.0;
/// 大きさを設定し続けるフレーム数（試合の最初に、ゲームに上書きされないよう、しばらくかけ続ける）
const SETUP_FRAMES: i32 = 120;
/// ふっとばされやすさ
const KNOCKBACK_TAKEN_MUL: f32 = 0.5;
/// 歩く・走る速さ
const MOVE_SPEED_MUL: f32 = 0.7;
/// ジャンプで上がる高さ（上に動いている間だけ、上がる量をこの倍率にする）
const JUMP_HEIGHT_MUL: f32 = 0.75;
// ========================

static mut SETUP_T: [i32; 8] = [0; 8];
static mut MOVE_ON: [bool; 8] = [false; 8];
static mut MOVE_PREV_X: [f32; 8] = [0.0; 8];
static mut MOVE_ADDED: [f32; 8] = [0.0; 8];
static mut JUMP_ON: [bool; 8] = [false; 8];
static mut JUMP_PREV_Y: [f32; 8] = [0.0; 8];
static mut JUMP_ADDED: [f32; 8] = [0.0; 8];

/// 歩く・走るを遅くする（ゲーム本来の移動量の一部を毎フレーム戻す）
unsafe fn slow_move(boma: *mut smash::app::BattleObjectModuleAccessor, e: usize) {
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

/// ジャンプを低くする（上に動いている分の一部を毎フレーム戻す）
unsafe fn low_jump(boma: *mut smash::app::BattleObjectModuleAccessor, e: usize) {
    let st = StatusModule::status_kind(boma);
    let jumping = st == *FIGHTER_STATUS_KIND_JUMP || st == *FIGHTER_STATUS_KIND_JUMP_AERIAL;
    let y = PostureModule::pos_y(boma);
    if jumping {
        if JUMP_ON[e] {
            let natural = (y - JUMP_PREV_Y[e]) - JUMP_ADDED[e];
            let back = if natural > 0.0 { natural * (JUMP_HEIGHT_MUL - 1.0) } else { 0.0 };
            if back.abs() > 0.001 {
                PostureModule::add_pos(boma, &Vector3f { x: 0.0, y: back, z: 0.0 });
            }
            JUMP_ADDED[e] = back;
        } else {
            JUMP_ON[e] = true;
            JUMP_ADDED[e] = 0.0;
        }
        JUMP_PREV_Y[e] = y;
    } else {
        JUMP_ON[e] = false;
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

    // ふっとばされやすさ（毎フレームかけ直す）
    DamageModule::set_reaction_mul(boma, KNOCKBACK_TAKEN_MUL);
    slow_move(boma, e);
    low_jump(boma, e);

    // 大きさ: 試合開始（登場）のたびに、しばらく設定し続ける
    // （トレーニングなど登場シーンがない場合のため、基準の大きさが2倍でなくなっていたら、新しい試合とみなす）
    if StatusModule::status_kind(boma) == *FIGHTER_STATUS_KIND_ENTRY
        || (WorkModule::get_float(boma, *FIGHTER_INSTANCE_WORK_ID_FLOAT_INIT_SCALE) - SCALE).abs() > 0.001
    {
        SETUP_T[e] = 0;
    }
    if SETUP_T[e] >= SETUP_FRAMES {
        return;
    }
    SETUP_T[e] += 1;
    WorkModule::set_float(boma, SCALE, *FIGHTER_INSTANCE_WORK_ID_FLOAT_INIT_SCALE);
    if (PostureModule::scale(boma) - SCALE).abs() > 0.001 {
        PostureModule::set_scale(boma, SCALE, false);
    }
}

#[skyline::main(name = "trevenant")]
pub fn main() {
    Agent::new("mewtwo")
        .on_line(Main, mewtwo_frame)
        .install();
}
