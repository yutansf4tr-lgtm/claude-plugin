//! servbot（オリマーの4番目のカラー = 内部値3）用プラグイン（servbot）
//!
//!   - 横B（ピクミン投げ）の動きが6倍速
//!   - 横Bのボタンを押し続けていると、横Bが終わったときにもう一度横Bを出す（押しっぱなしで連続して投げる）
//!   - 【実験】横Bでピクミンを投げるたびに、新しくピクミンを2匹生み出して一緒に飛ばす（場のピクミンが30匹未満のとき）
//!     足した2匹は、張りつき終わったり着地したりしたら消える

#![allow(non_snake_case)]

use smash::app::{self, lua_bind::*, sv_battle_object};
use smash::lib::lua_const::*;
use smash::lua2cpp::{L2CFighterCommon, L2CWeaponCommon};
use smash::phx::Vector3f;
use smashline::*;

// ===== 調整用の数字 =====
const SERVBOT_COLOR: i32 = 3;
/// 横Bの動きの速さ
const SIDEB_RATE: f32 = 6.0;
/// 場に同時に出せるピクミンの上限
const PIKMIN_MAX: i32 = 30;
/// 投げるたびに足すピクミンの数
const EXTRA_PER_THROW: i32 = 2;
/// 足したピクミンを、本来のピクミンから上下にずらす量
const EXTRA_OFFSET_Y: f32 = 6.0;
/// 足すピクミンの実験を使うか（ゲームが落ちるなどしたら false にする）
const EXTRA_ENABLED: bool = true;
// ========================

static mut WAS_SIDEB: [bool; 8] = [false; 8];
static mut EXTRA_PENDING: [i32; 8] = [0; 8];
static mut EXTRA_MADE: [i32; 8] = [0; 8];
static mut EXTRA_TRIES: [i32; 8] = [0; 8]; // この投げで、すでにいくつ割り当てたか（ずらし方に使う）

// ピクミンごとの記録（ゲーム全体で64匹分）
const MAX_TRACK: usize = 64;
static mut TR_ID: [u32; MAX_TRACK] = [0; MAX_TRACK];
static mut TR_EXTRA: [bool; MAX_TRACK] = [false; MAX_TRACK]; // 足したピクミンか
static mut TR_THROWN: [bool; MAX_TRACK] = [false; MAX_TRACK]; // 投げられている最中として数えたか
static mut TR_LAST: [u32; MAX_TRACK] = [0; MAX_TRACK];
static mut FRAME: u32 = 0;

unsafe fn is_servbot(boma: *mut app::BattleObjectModuleAccessor) -> bool {
    WorkModule::get_int(boma, *FIGHTER_INSTANCE_WORK_ID_INT_COLOR) == SERVBOT_COLOR
}

unsafe extern "C" fn pikmin_fighter_frame(fighter: &mut L2CFighterCommon) {
    let boma = fighter.module_accessor;
    if !is_servbot(boma) {
        return;
    }
    let entry = WorkModule::get_int(boma, *FIGHTER_INSTANCE_WORK_ID_INT_ENTRY_ID);
    if entry < 0 || entry >= 8 {
        return;
    }
    let e = entry as usize;
    FRAME = FRAME.wrapping_add(1);
    let st = StatusModule::status_kind(boma);
    let sideb = st == *FIGHTER_STATUS_KIND_SPECIAL_S;

    // 横B: 6倍速
    if sideb {
        MotionModule::set_rate(boma, SIDEB_RATE);
    }
    // 横Bが終わった瞬間に、まだ必殺技ボタンが押されていれば、もう一度横B
    if WAS_SIDEB[e] && !sideb && st != *FIGHTER_STATUS_KIND_DEAD
        && ControlModule::check_button_on(boma, *CONTROL_PAD_BUTTON_SPECIAL)
    {
        StatusModule::change_status_request_from_script(boma, *FIGHTER_STATUS_KIND_SPECIAL_S, true);
    }
    WAS_SIDEB[e] = sideb;

    // 【実験】投げたピクミンの数に応じて、ピクミンを生み出す（場の数が上限未満のときだけ）
    if EXTRA_ENABLED && EXTRA_PENDING[e] > 0 {
        let art = *FIGHTER_PIKMIN_GENERATE_ARTICLE_PIKMIN;
        EXTRA_TRIES[e] += 1;
        // 出せないまま何度も試し続けないよう、一定回数で諦める
        if EXTRA_TRIES[e] > 10 || ArticleModule::get_active_num(boma, art) >= PIKMIN_MAX as u64 {
            EXTRA_PENDING[e] = 0;
        } else {
            ArticleModule::generate_article(boma, art, false, -1);
        }
    } else {
        EXTRA_TRIES[e] = 0;
    }
}

/// ピクミンの記録の場所を探す（なければ新しく作る）
unsafe fn track_slot(id: u32) -> (usize, bool) {
    for k in 0..MAX_TRACK {
        if TR_ID[k] == id && TR_LAST[k].wrapping_add(120) > FRAME {
            TR_LAST[k] = FRAME;
            return (k, false);
        }
    }
    // 空いている（しばらく見ていない）場所を使う
    let mut best = 0;
    let mut oldest = u32::MAX;
    for k in 0..MAX_TRACK {
        if TR_LAST[k] < oldest {
            oldest = TR_LAST[k];
            best = k;
        }
    }
    TR_ID[best] = id;
    TR_EXTRA[best] = false;
    TR_THROWN[best] = false;
    TR_LAST[best] = FRAME;
    (best, true)
}

unsafe fn is_thrown_status(s: i32) -> bool {
    s == *WEAPON_PIKMIN_PIKMIN_STATUS_KIND_SPECIAL_S_START || s == *WEAPON_PIKMIN_PIKMIN_STATUS_KIND_SPECIAL_S
}

unsafe extern "C" fn pikmin_weapon_frame(weapon: &mut L2CWeaponCommon) {
    if !EXTRA_ENABLED || weapon.battle_object.is_null() {
        return;
    }
    let wb = weapon.module_accessor;
    let owner_id = WorkModule::get_int(wb, *WEAPON_INSTANCE_WORK_ID_INT_LINK_OWNER) as u32;
    if !sv_battle_object::is_active(owner_id) {
        return;
    }
    let owner = sv_battle_object::module_accessor(owner_id);
    if owner.is_null() || !is_servbot(owner) {
        return;
    }
    let oe = WorkModule::get_int(owner, *FIGHTER_INSTANCE_WORK_ID_INT_ENTRY_ID);
    if oe < 0 || oe >= 8 {
        return;
    }
    let oe = oe as usize;
    let id = (*weapon.battle_object).battle_object_id;
    let (k, fresh) = track_slot(id);
    let s = StatusModule::status_kind(wb);

    // 生まれたばかりで、足す予定が残っていれば、この子は「足したピクミン」: すぐ投げられた状態にする
    if fresh && EXTRA_PENDING[oe] > 0 && !is_thrown_status(s) {
        EXTRA_PENDING[oe] -= 1;
        TR_EXTRA[k] = true;
        TR_THROWN[k] = true;
        let n = EXTRA_MADE[oe];
        EXTRA_MADE[oe] += 1;
        // オリマーの手元に置いて、向きをそろえ、上下に少しずらす
        let lr = PostureModule::lr(owner);
        let oy = if n % 2 == 0 { EXTRA_OFFSET_Y } else { -EXTRA_OFFSET_Y };
        PostureModule::set_pos(wb, &Vector3f { x: PostureModule::pos_x(owner) + lr * 6.0, y: PostureModule::pos_y(owner) + 8.0 + oy, z: 0.0 });
        PostureModule::set_lr(wb, lr);
        StatusModule::change_status_request(wb, *WEAPON_PIKMIN_PIKMIN_STATUS_KIND_SPECIAL_S_START, false);
        return;
    }

    if TR_EXTRA[k] {
        // 足したピクミン: 投げられた状態・張りついている状態が終わったら消す
        let keep = is_thrown_status(s)
            || s == *WEAPON_PIKMIN_PIKMIN_STATUS_KIND_SPECIAL_S_CLING
            || s == *WEAPON_PIKMIN_PIKMIN_STATUS_KIND_PULL_OUT_START
            || s == *WEAPON_PIKMIN_PIKMIN_STATUS_KIND_PULL_OUT;
        if !keep && s != *WEAPON_PIKMIN_PIKMIN_STATUS_KIND_DEATH && s != *WEAPON_PIKMIN_PIKMIN_STATUS_KIND_DEATH_WAIT {
            StatusModule::change_status_request(wb, *WEAPON_PIKMIN_PIKMIN_STATUS_KIND_DEATH, false);
        }
        return;
    }

    // 本来のピクミン: 投げられた瞬間を数えて、足すピクミンを予約
    if is_thrown_status(s) {
        if !TR_THROWN[k] {
            TR_THROWN[k] = true;
            EXTRA_PENDING[oe] += EXTRA_PER_THROW;
            EXTRA_MADE[oe] = 0;
        }
    } else {
        TR_THROWN[k] = false;
    }
}

#[skyline::main(name = "servbot")]
pub fn main() {
    // ピクミンを同時に出せる数を増やす
    update_weapon_count(*FIGHTER_KIND_PIKMIN, *FIGHTER_PIKMIN_GENERATE_ARTICLE_PIKMIN, PIKMIN_MAX);
    Agent::new("pikmin")
        .on_line(Main, pikmin_fighter_frame)
        .install();
    Agent::new("pikmin_pikmin")
        .on_line(Main, pikmin_weapon_frame)
        .install();
}
