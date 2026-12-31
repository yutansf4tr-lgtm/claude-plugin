//! デデデのワドルディ実験用プラグイン（dedede_waddle_test）
//!
//! 目的: ゲームの中に残っている「デデデのワドルディ」（FIGHTER_DEDEDE_GENERATE_ARTICLE_WADDLEDEE）を
//!       出せるか、見えるか、動かせるかを確かめる。
//!
//! 使い方: デデデ（どのカラーでも）で下アピールをする。
//!   - デデデが赤く光る   → ワドルディを出せなかった（何も出なかった）
//!   - デデデが紫に光る   → 数だけは増えたが、ワドルディを見つけられなかった
//!   - デデデの前が青く光る → ワドルディを出せた（3秒間、デデデの前をゆっくり歩かせる）
//!   - 途中で黄色く光る   → ワドルディが勝手に消えた
//!   - 3秒たったら、白く光って片付ける

#![feature(proc_macro_hygiene)]
#![allow(non_snake_case)]

use smash::app::{self, lua_bind::*, sv_battle_object};
use smash::lib::lua_const::*;
use smash::lua2cpp::L2CFighterCommon;
use smash::phx::{Hash40, Vector3f};
use smashline::*;

/// ワドルディを動かす時間（フレーム）
const TEST_FRAMES: i32 = 180;
/// ワドルディが歩く速さ
const WALK_SPEED: f32 = 0.5;
/// ワドルディを同時に出せる数
const WADDLE_COUNT: i32 = 4;

static mut WD_ID: [u32; 8] = [0; 8];
static mut WD_T: [i32; 8] = [0; 8];
static mut WD_X: [f32; 8] = [0.0; 8];
static mut WD_DIR: [f32; 8] = [1.0; 8];
static mut PREV_ST: [i32; 8] = [-1; 8];

unsafe fn flash(boma: *mut app::BattleObjectModuleAccessor, x: f32, y: f32, scale: f32, r: f32, g: f32, b: f32) {
    let pos = Vector3f { x, y, z: 0.0 };
    let rot = Vector3f { x: 0.0, y: 0.0, z: 0.0 };
    let h = EffectModule::req(boma, Hash40::new("sys_smash_flash"), &pos, &rot, scale, 0, -1, false, 0) as u32;
    EffectModule::set_rgb(boma, h, r, g, b);
}

unsafe extern "C" fn dedede_frame(fighter: &mut L2CFighterCommon) {
    let boma = fighter.module_accessor;
    let e = WorkModule::get_int(boma, *FIGHTER_INSTANCE_WORK_ID_INT_ENTRY_ID);
    if e < 0 || e >= 8 {
        return;
    }
    let e = e as usize;
    let st = StatusModule::status_kind(boma);
    let prev = PREV_ST[e];
    PREV_ST[e] = st;
    let x = PostureModule::pos_x(boma);
    let y = PostureModule::pos_y(boma);
    let lr = PostureModule::lr(boma);

    // 下アピールを始めた瞬間に、ワドルディを出してみる
    if st == *FIGHTER_STATUS_KIND_APPEAL && prev != *FIGHTER_STATUS_KIND_APPEAL && WD_ID[e] == 0 {
        let m = MotionModule::motion_kind(boma);
        if m == smash::hash40("appeal_lw_l") || m == smash::hash40("appeal_lw_r") {
            let art = *FIGHTER_DEDEDE_GENERATE_ARTICLE_WADDLEDEE;
            let before = ArticleModule::get_active_num(boma, art);
            let ret = ArticleModule::generate_article(boma, art, false, -1);
            let mut id = if ret != 0 { Article::get_battle_object_id(ret as *mut app::Article) as u32 } else { 0 };
            // 戻り値で分からなければ、「今のワドルディ」を聞いてみる
            if (id == 0 || !sv_battle_object::is_active(id)) && ArticleModule::get_active_num(boma, art) > before {
                let a = ArticleModule::get_article(boma, art);
                if !a.is_null() {
                    id = Article::get_battle_object_id(a) as u32;
                }
            }
            if id == 0 || !sv_battle_object::is_active(id) {
                // 出せなかった（紫 = 数だけは増えた / 赤 = 何も出なかった）
                if ArticleModule::get_active_num(boma, art) > before {
                    flash(boma, x, y + 12.0, 1.5, 0.7, 0.1, 1.0);
                } else {
                    flash(boma, x, y + 12.0, 1.5, 1.0, 0.1, 0.1);
                }
            } else {
                WD_ID[e] = id;
                WD_T[e] = 0;
                WD_X[e] = x + lr * 20.0;
                WD_DIR[e] = lr;
                flash(boma, WD_X[e], y + 6.0, 1.0, 0.2, 0.5, 1.0);
            }
        }
    }

    // 出せたワドルディを、デデデの前でゆっくり歩かせる
    let id = WD_ID[e];
    if id != 0 {
        if !sv_battle_object::is_active(id) {
            // 勝手に消えた
            flash(boma, WD_X[e], y + 6.0, 1.0, 1.0, 0.9, 0.1);
            WD_ID[e] = 0;
            return;
        }
        let wb = sv_battle_object::module_accessor(id);
        if wb.is_null() {
            WD_ID[e] = 0;
            return;
        }
        WD_T[e] += 1;
        WD_X[e] += WD_DIR[e] * WALK_SPEED;
        PostureModule::set_pos(wb, &Vector3f { x: WD_X[e], y, z: 0.0 });
        KineticModule::clear_speed_all(wb);
        if PostureModule::lr(wb) != WD_DIR[e] {
            PostureModule::set_lr(wb, WD_DIR[e]);
            PostureModule::update_rot_y_lr(wb);
        }
        if WD_T[e] >= TEST_FRAMES {
            flash(boma, WD_X[e], y + 6.0, 1.0, 1.0, 1.0, 1.0);
            ArticleModule::remove_exist_object_id(boma, id);
            WD_ID[e] = 0;
        }
    }
}

#[skyline::main(name = "dedede_waddle_test")]
pub fn main() {
    // ワドルディを同時に出せる数を、0 から 4 にしてみる（もともと出せない設定になっている可能性があるため）
    update_weapon_count(*FIGHTER_KIND_DEDEDE, *FIGHTER_DEDEDE_GENERATE_ARTICLE_WADDLEDEE, WADDLE_COUNT);
    Agent::new("dedede")
        .on_line(Main, dedede_frame)
        .install();
}
