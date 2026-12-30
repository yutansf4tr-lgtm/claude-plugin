#![feature(proc_macro_hygiene)]
#![allow(non_snake_case, static_mut_refs)]

// 忍術ゲッコウガ（その1: 基本の仕組み ＋ 作りやすい技）
//   ゲッコウガの4番目のカラー（内部の値 3）にだけ効果がつく。
//
//   いつも: 敵から受けるダメージが 2倍。
//
//   忍術: 下アピールを 30フレーム、妨害されずに続けるとチャージ（電撃と光のエフェクト）。
//     チャージ中に、もう一度下アピールを 30フレーム続けると、残り時間が 30秒に戻る。
//     忍術の技を1回使うか、30秒たつと解除。解除中は、全部の技が普通。
//
//   忍術の技（その1で作ったもの）:
//     横強    : 当てた敵が電撃に包まれ、40フレームに1回、電気のダメージと少しのしびれ（しばらく続く）
//     DA      : 2倍の速さで突っ込み、通った跡が次々に爆発する
//     前空中  : 当てた敵に呪いをかけ、10秒後に、敵の位置で強烈な斬撃（シールドは必ず割れる。回避でかわせる）
//     横スマ  : 近くに敵がいると、出始めに敵の目の前へ瞬間移動（シールドや回避ではかわせる）
//     下スマ  : 自分を中心に、白い氷の爆発（凍らせる）
//     上B     : 14秒間、姿が見えなくなる
//     下投げ  : 当てた敵に呪いをかけ、20フレームごとに、向きを反対にして混乱させる

use smash::app::{self, lua_bind::*, sv_battle_object, utility};
use smash::hash40;
use smash::lib::lua_const::*;
use smash::lua2cpp::L2CFighterCommon;
use smash::phx::{Hash40, Vector3f};
use smash_script::*;
use smashline::*;

// ===== 調整用の数字 =====
/// 効果をつけるカラーの番号（0から数える。4番目のカラー = 3）
const NINJA_COLOR: i32 = 3;
/// 敵から受けるダメージの倍率
const DAMAGE_TAKEN_MUL: f32 = 2.0;
/// 忍術のチャージに必要な、下アピールのフレーム数
const CHARGE_FRAMES: f32 = 30.0;
/// 忍術が続く時間（フレーム。1800 = 30秒）
const NINJUTSU_FRAMES: i32 = 1800;
/// チャージ中に、電撃のエフェクトを出す間隔（フレーム）
const CHARGED_SPARK_EVERY: i32 = 30;

/// 横強: 電撃のダメージの間隔・回数・ダメージ
const SHOCK_INTERVAL: i32 = 40;
const SHOCK_COUNT: i32 = 8;
const SHOCK_DAMAGE: f32 = 2.0;

/// DA: 速さの倍率、爆発を残す間隔、爆発までの時間、爆発のダメージ・大きさ
const DASH_SPEED_MUL: f32 = 2.0;
const DASH_BOMB_EVERY: i32 = 4;
const DASH_BOMB_DELAY: i32 = 10;
const DASH_BOMB_DAMAGE: f32 = 4.0;
const DASH_BOMB_SIZE: f32 = 9.0;

/// 前空中: 斬撃までの時間・ダメージ・大きさ・シールドへのダメージ（大きいほど割れやすい）
const CURSE_SLASH_DELAY: i32 = 600;
const CURSE_SLASH_DAMAGE: f32 = 22.0;
const CURSE_SLASH_SIZE: f32 = 14.0;
const CURSE_SLASH_SHIELD: i32 = 200;

/// 横スマ: 瞬間移動する敵を探す距離、敵の手前のどこに出るか
const FSMASH_FIND_RANGE: f32 = 80.0;
const FSMASH_OFFSET: f32 = 14.0;

/// 下スマ: 氷の爆発の大きさ・ダメージ
const ICE_BLAST_SIZE: f32 = 26.0;
const ICE_BLAST_DAMAGE: f32 = 15.0;

/// 上B: 姿が見えなくなる時間（フレーム。840 = 14秒）
const INVISIBLE_FRAMES: i32 = 840;

/// 下投げ: 混乱させる間隔・回数
const CONFUSE_INTERVAL: i32 = 20;
const CONFUSE_COUNT: i32 = 15;

/// 離れた場所に攻撃判定を出すときの番号（0〜7 しか使えない。ゲッコウガ本人の技と重なりにくい大きめの番号）
const REMOTE_ATTACK_IDS: [u64; 2] = [6, 7];
// ========================

extern "C" {
    #[link_name = "\u{1}_ZN3lib9SingletonIN3app14FighterManagerEE9instance_E"]
    static FIGHTER_MANAGER: *mut app::FighterManager;
}

// ゲッコウガ（プレイヤー番号ごと）
static mut NINJUTSU_T: [i32; 8] = [0; 8]; // 忍術の残りフレーム（0 = 解除）
static mut CHARGE_DONE: [bool; 8] = [false; 8]; // この下アピールで、もうチャージしたか
static mut MOVE_STATUS: [i32; 8] = [-1; 8]; // 忍術を使っている技の状態（-1 = なし）
static mut MOVE_KIND: [i32; 8] = [0; 8]; // 忍術を使っている技の種類
static mut MOVE_HIT: [bool; 8] = [false; 8]; // その技が、もう当たったか
static mut MOVE_T: [i32; 8] = [0; 8]; // その技を始めてからのフレーム数
static mut INVIS_T: [i32; 8] = [0; 8]; // 姿が見えない残りフレーム
static mut DASH_PREV_X: [f32; 8] = [0.0; 8];
static mut DASH_ADDED: [f32; 8] = [0.0; 8];
static mut REMOTE_NEXT: [usize; 8] = [0; 8]; // 次に使う、離れた場所の攻撃判定の番号
static mut REMOTE_CLEAR: [[i32; 2]; 8] = [[0; 2]; 8]; // 離れた場所の攻撃判定を消すまでのフレーム

// 忍術の技の種類
const M_FTILT: i32 = 1;
const M_DASH: i32 = 2;
const M_FAIR: i32 = 3;
const M_FSMASH: i32 = 4;
const M_DSMASH: i32 = 5;
const M_DTHROW: i32 = 6;

// すべてのキャラクター（プレイヤー番号ごと）
static mut PREV_DAMAGE: [f32; 8] = [0.0; 8]; // 前のフレームの %
// [ゲッコウガ][キャラクター] ゲッコウガが前のフレームに見た、そのキャラクターの %（当たった敵を見つけるのに使う）
static mut SEEN_DAMAGE: [[f32; 8]; 8] = [[0.0; 8]; 8];

// 敵にかけた効果（[敵のプレイヤー番号]）。かけたゲッコウガのプレイヤー番号も覚える
static mut SHOCK_LEFT: [i32; 8] = [0; 8]; // 横強の電撃: 残り回数
static mut SHOCK_T: [i32; 8] = [0; 8];
static mut SHOCK_BY: [usize; 8] = [0; 8];
static mut CURSE_T: [i32; 8] = [0; 8]; // 前空中の呪い: 斬撃までの残りフレーム（0 = なし）
static mut CURSE_BY: [usize; 8] = [0; 8];
static mut CONFUSE_LEFT: [i32; 8] = [0; 8]; // 下投げの呪い: 残り回数
static mut CONFUSE_T: [i32; 8] = [0; 8];
static mut CONFUSE_BY: [usize; 8] = [0; 8];

// DA の爆発（ゲッコウガごとに、いくつか同時に）
const MAX_BOMBS: usize = 16;
static mut BOMB_POS: [[(f32, f32); MAX_BOMBS]; 8] = [[(0.0, 0.0); MAX_BOMBS]; 8];
static mut BOMB_T: [[i32; MAX_BOMBS]; 8] = [[0; MAX_BOMBS]; 8]; // 爆発までの残りフレーム（0 = なし）

// ---------------------------------------------------------------
// 便利な関数
// ---------------------------------------------------------------

/// プレイヤー番号 i のキャラクター（場に出ていなければ None）
unsafe fn fighter_at(i: i32) -> Option<*mut app::BattleObjectModuleAccessor> {
    if i < 0 || i >= 8 {
        return None;
    }
    let tid = app::Fighter::get_id_from_entry_id(i);
    if !sv_battle_object::is_active(tid) {
        return None;
    }
    let t = sv_battle_object::module_accessor(tid);
    if t.is_null() {
        return None;
    }
    let st = StatusModule::status_kind(t);
    if st == *FIGHTER_STATUS_KIND_DEAD || st == *FIGHTER_STATUS_KIND_REBIRTH || st == *FIGHTER_STATUS_KIND_STANDBY || st == *FIGHTER_STATUS_KIND_ENTRY {
        return None;
    }
    let tx = PostureModule::pos_x(t);
    let ty = PostureModule::pos_y(t);
    if tx.abs() < 0.01 && ty.abs() < 0.01 {
        return None;
    }
    Some(t)
}

unsafe fn fighter_count() -> i32 {
    if FIGHTER_MANAGER.is_null() {
        return 0;
    }
    (FighterManager::entry_count(FIGHTER_MANAGER) as i32).min(8)
}

unsafe fn is_enemy(boma: *mut app::BattleObjectModuleAccessor, e: usize, i: i32, t: *mut app::BattleObjectModuleAccessor) -> bool {
    i != e as i32 && TeamModule::team_no(t) != TeamModule::team_no(boma)
}

/// エフェクトを、世界の座標に出す
unsafe fn effect_at(boma: *mut app::BattleObjectModuleAccessor, name: &str, x: f32, y: f32, scale: f32, rgb: Option<(f32, f32, f32)>) {
    let pos = Vector3f { x, y, z: 0.0 };
    let rot = Vector3f { x: 0.0, y: 0.0, z: 0.0 };
    let h = EffectModule::req(boma, Hash40::new(name), &pos, &rot, scale, 0, -1, false, 0) as u32;
    if let Some(c) = rgb {
        EffectModule::set_rgb(boma, h, c.0, c.1, c.2);
    }
}

/// エフェクトを、キャラクターの体（腰）に出す
unsafe fn effect_on_body(boma: *mut app::BattleObjectModuleAccessor, name: &str, scale: f32) {
    let zero = Vector3f { x: 0.0, y: 0.0, z: 0.0 };
    EffectModule::req_on_joint(boma, Hash40::new(name), Hash40::new("hip"), &zero, &zero, scale, &zero, &zero, false, 0, 0, 0);
}

/// 離れた場所（世界の座標）に、ゲッコウガの攻撃判定を2フレームだけ出す
unsafe fn remote_attack(
    fighter: &mut L2CFighterCommon,
    e: usize,
    x: f32,
    y: f32,
    damage: f32,
    angle: u64,
    kbg: i32,
    bkb: i32,
    size: f32,
    shield_damage: i32,
    attr: &str,
    sound: i32,
) {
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
        0.5,
        1.0,
        *ATTACK_SETOFF_KIND_OFF,
        *ATTACK_LR_CHECK_POS,
        false,
        shield_damage,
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
        Hash40::new(attr),
        *ATTACK_SOUND_LEVEL_M,
        sound,
        *ATTACK_REGION_ENERGY,
    );
}

/// 離れた場所の攻撃判定を、時間がたったら消す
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

/// この技を使っている間に、近くでダメージを受けた敵（いなければ -1）
unsafe fn find_hit_enemy(boma: *mut app::BattleObjectModuleAccessor, e: usize, range: f32) -> i32 {
    let x = PostureModule::pos_x(boma);
    let y = PostureModule::pos_y(boma);
    for i in 0..fighter_count() {
        let t = match fighter_at(i) {
            Some(t) => t,
            None => continue,
        };
        if !is_enemy(boma, e, i, t) {
            continue;
        }
        if DamageModule::damage(t, 0) <= SEEN_DAMAGE[e][i as usize] + 0.01 {
            continue;
        }
        let dx = PostureModule::pos_x(t) - x;
        let dy = PostureModule::pos_y(t) - y;
        if dx * dx + dy * dy < range * range {
            return i;
        }
    }
    -1
}

// ---------------------------------------------------------------
// ゲッコウガ
// ---------------------------------------------------------------

/// 忍術の技を始める（忍術を使う）
unsafe fn use_ninjutsu(e: usize, st: i32, kind: i32) {
    NINJUTSU_T[e] = 0;
    MOVE_STATUS[e] = st;
    MOVE_KIND[e] = kind;
    MOVE_HIT[e] = false;
    MOVE_T[e] = 0;
}

/// 今の状態が、忍術で変わる技か（変わるなら、その種類）
unsafe fn ninjutsu_move(boma: *mut app::BattleObjectModuleAccessor, st: i32) -> i32 {
    let m = MotionModule::motion_kind(boma);
    if st == *FIGHTER_STATUS_KIND_ATTACK_S3 {
        M_FTILT
    } else if st == *FIGHTER_STATUS_KIND_ATTACK_DASH {
        M_DASH
    } else if st == *FIGHTER_STATUS_KIND_ATTACK_AIR && m == hash40("attack_air_f") {
        M_FAIR
    } else if st == *FIGHTER_STATUS_KIND_ATTACK_S4_START || st == *FIGHTER_STATUS_KIND_ATTACK_S4_HOLD {
        M_FSMASH
    } else if st == *FIGHTER_STATUS_KIND_ATTACK_LW4_START || st == *FIGHTER_STATUS_KIND_ATTACK_LW4_HOLD {
        M_DSMASH
    } else if st == *FIGHTER_STATUS_KIND_THROW && (m == hash40("throw_lw")) {
        M_DTHROW
    } else {
        0
    }
}

unsafe fn gekkouga_frame(fighter: &mut L2CFighterCommon, e: usize) {
    let boma = fighter.module_accessor;
    let st = StatusModule::status_kind(boma);
    clear_remote_attacks(boma, e);

    // 敵から受けるダメージが 2倍（増えた分と同じだけ、さらに足す）
    let dmg = DamageModule::damage(boma, 0);
    let diff = dmg - PREV_DAMAGE[e];
    if diff > 0.01 && diff < 100.0 && st != *FIGHTER_STATUS_KIND_DEAD {
        DamageModule::add_damage(boma, diff * (DAMAGE_TAKEN_MUL - 1.0), 0);
    }

    // 撃墜されたら、忍術も透明も解除
    if st == *FIGHTER_STATUS_KIND_DEAD || st == *FIGHTER_STATUS_KIND_ENTRY {
        NINJUTSU_T[e] = 0;
        MOVE_STATUS[e] = -1;
        if INVIS_T[e] > 0 {
            INVIS_T[e] = 0;
            VisibilityModule::set_whole(boma, true);
        }
        return;
    }

    // 下アピールを 30フレーム続けると、忍術をチャージ（チャージ中なら、残り時間を戻す）
    if st == *FIGHTER_STATUS_KIND_APPEAL {
        let m = MotionModule::motion_kind(boma);
        let down = m == hash40("appeal_lw_l") || m == hash40("appeal_lw_r");
        let frame = MotionModule::frame(boma);
        if frame < 1.0 {
            CHARGE_DONE[e] = false;
        }
        if down && !CHARGE_DONE[e] && frame >= CHARGE_FRAMES {
            CHARGE_DONE[e] = true;
            NINJUTSU_T[e] = NINJUTSU_FRAMES;
            effect_on_body(boma, "sys_hit_elec", 1.5);
            effect_on_body(boma, "sys_smash_flash", 1.5);
        }
    } else {
        CHARGE_DONE[e] = false;
    }

    // 忍術の時間が減っていく。チャージ中は、ときどき電撃が走る
    if NINJUTSU_T[e] > 0 {
        NINJUTSU_T[e] -= 1;
        if NINJUTSU_T[e] % CHARGED_SPARK_EVERY == 0 {
            effect_on_body(boma, "sys_hit_elec", 0.7);
        }
        // 忍術で変わる技を出したら、忍術を使う
        let kind = ninjutsu_move(boma, st);
        if kind != 0 {
            use_ninjutsu(e, st, kind);
            start_move(fighter, e, kind);
        }
    }

    // 忍術の技を使っている途中
    let boma = fighter.module_accessor;
    let st = StatusModule::status_kind(boma);
    if MOVE_STATUS[e] >= 0 {
        // 横スマ・下スマは、出始め → 溜め → 攻撃 と状態が変わるので、攻撃の状態までは続ける
        let same = st == MOVE_STATUS[e]
            || (MOVE_KIND[e] == M_FSMASH
                && (st == *FIGHTER_STATUS_KIND_ATTACK_S4_START || st == *FIGHTER_STATUS_KIND_ATTACK_S4_HOLD || st == *FIGHTER_STATUS_KIND_ATTACK_S4))
            || (MOVE_KIND[e] == M_DSMASH
                && (st == *FIGHTER_STATUS_KIND_ATTACK_LW4_START || st == *FIGHTER_STATUS_KIND_ATTACK_LW4_HOLD || st == *FIGHTER_STATUS_KIND_ATTACK_LW4));
        if !same {
            MOVE_STATUS[e] = -1;
        } else {
            MOVE_T[e] += 1;
            during_move(fighter, e, st);
        }
    }

    // 全員の % を見ておく（次のフレームに、当たった敵を見つけるため）
    for i in 0..8 {
        if let Some(t) = fighter_at(i) {
            SEEN_DAMAGE[e][i as usize] = DamageModule::damage(t, 0);
        }
    }

    // DA の爆発（技が終わっても、残った爆発は続く）
    update_bombs(fighter, e);

    // 上B の透明
    if INVIS_T[e] > 0 {
        INVIS_T[e] -= 1;
        VisibilityModule::set_whole(boma, INVIS_T[e] == 0);
    }
}

/// 忍術の技を出した瞬間
unsafe fn start_move(fighter: &mut L2CFighterCommon, e: usize, kind: i32) {
    let boma = fighter.module_accessor;
    if kind == M_FSMASH {
        // 近くの敵の目の前へ、瞬間移動
        let x = PostureModule::pos_x(boma);
        let y = PostureModule::pos_y(boma);
        let mut best: Option<*mut app::BattleObjectModuleAccessor> = None;
        let mut best_d = FSMASH_FIND_RANGE * FSMASH_FIND_RANGE;
        for i in 0..fighter_count() {
            let t = match fighter_at(i) {
                Some(t) => t,
                None => continue,
            };
            if !is_enemy(boma, e, i, t) {
                continue;
            }
            let dx = PostureModule::pos_x(t) - x;
            let dy = PostureModule::pos_y(t) - y;
            let d2 = dx * dx + dy * dy;
            if d2 < best_d {
                best = Some(t);
                best_d = d2;
            }
        }
        if let Some(t) = best {
            let tx = PostureModule::pos_x(t);
            let ty = PostureModule::pos_y(t);
            // 今いる側から、敵の手前に出て、敵の方を向く
            let side = if x <= tx { -1.0 } else { 1.0 };
            effect_at(boma, "sys_smash_flash", x, y + 8.0, 1.0, Some((0.4, 0.6, 1.0)));
            PostureModule::set_pos(boma, &Vector3f { x: tx + side * FSMASH_OFFSET, y: ty, z: 0.0 });
            PostureModule::set_lr(boma, -side);
            PostureModule::update_rot_y_lr(boma);
            effect_at(boma, "sys_smash_flash", tx + side * FSMASH_OFFSET, ty + 8.0, 1.0, Some((0.4, 0.6, 1.0)));
        }
    } else if kind == M_DASH {
        DASH_PREV_X[e] = PostureModule::pos_x(boma);
        DASH_ADDED[e] = 0.0;
    }
}

/// 忍術の技を使っている途中（毎フレーム）
unsafe fn during_move(fighter: &mut L2CFighterCommon, e: usize, st: i32) {
    let boma = fighter.module_accessor;
    match MOVE_KIND[e] {
        M_FTILT | M_FAIR | M_DTHROW => {
            // 当たった敵に、効果をかける
            if MOVE_HIT[e] {
                return;
            }
            let range = if MOVE_KIND[e] == M_DTHROW { 40.0 } else { 30.0 };
            let i = find_hit_enemy(boma, e, range);
            if i < 0 {
                return;
            }
            MOVE_HIT[e] = true;
            let v = i as usize;
            let t = fighter_at(i).unwrap();
            match MOVE_KIND[e] {
                M_FTILT => {
                    SHOCK_LEFT[v] = SHOCK_COUNT;
                    SHOCK_T[v] = SHOCK_INTERVAL;
                    SHOCK_BY[v] = e;
                    effect_on_body(t, "sys_hit_elec", 1.5);
                }
                M_FAIR => {
                    CURSE_T[v] = CURSE_SLASH_DELAY;
                    CURSE_BY[v] = e;
                    effect_on_body(t, "sys_hit_magic", 1.0);
                }
                _ => {
                    CONFUSE_LEFT[v] = CONFUSE_COUNT;
                    CONFUSE_T[v] = CONFUSE_INTERVAL;
                    CONFUSE_BY[v] = e;
                    effect_on_body(t, "sys_hit_magic", 1.0);
                }
            }
        }
        M_DASH => {
            // 2倍の速さ: ゲームが動かした移動量と同じだけ、さらに動かす
            let x = PostureModule::pos_x(boma);
            let natural = (x - DASH_PREV_X[e]) - DASH_ADDED[e];
            let add = natural * (DASH_SPEED_MUL - 1.0);
            if add.abs() > 0.001 && add.abs() < 10.0 {
                PostureModule::add_pos(boma, &Vector3f { x: add, y: 0.0, z: 0.0 });
                DASH_ADDED[e] = add;
            } else {
                DASH_ADDED[e] = 0.0;
            }
            DASH_PREV_X[e] = PostureModule::pos_x(boma);
            // 通った跡に、爆発を残す
            if MOVE_T[e] % DASH_BOMB_EVERY == 0 {
                if let Some(s) = BOMB_T[e].iter().position(|&t| t == 0) {
                    BOMB_POS[e][s] = (PostureModule::pos_x(boma), PostureModule::pos_y(boma) + 6.0);
                    BOMB_T[e][s] = DASH_BOMB_DELAY;
                    effect_at(boma, "sys_smash_flash", BOMB_POS[e][s].0, BOMB_POS[e][s].1, 0.4, Some((1.0, 0.5, 0.2)));
                }
            }
        }
        M_DSMASH => {
            // 攻撃の状態になった最初のフレームに、氷の爆発
            if st == *FIGHTER_STATUS_KIND_ATTACK_LW4 && !MOVE_HIT[e] {
                MOVE_HIT[e] = true;
                let x = PostureModule::pos_x(boma);
                let y = PostureModule::pos_y(boma) + 8.0;
                effect_at(boma, "sys_hit_ice", x, y, 3.0, Some((1.0, 1.0, 1.0)));
                effect_at(boma, "sys_smash_flash", x, y, 2.5, Some((0.9, 0.95, 1.0)));
                remote_attack(
                    fighter,
                    e,
                    x,
                    y,
                    ICE_BLAST_DAMAGE,
                    361,
                    60,
                    50,
                    ICE_BLAST_SIZE,
                    0,
                    "collision_attr_ice",
                    *COLLISION_SOUND_ATTR_FREEZE,
                );
            }
        }
        _ => {}
    }
}

/// DA の爆発
unsafe fn update_bombs(fighter: &mut L2CFighterCommon, e: usize) {
    for s in 0..MAX_BOMBS {
        if BOMB_T[e][s] <= 0 {
            continue;
        }
        BOMB_T[e][s] -= 1;
        if BOMB_T[e][s] == 0 {
            let (x, y) = BOMB_POS[e][s];
            let boma = fighter.module_accessor;
            effect_at(boma, "sys_bomb_a", x, y, 0.8, None);
            remote_attack(
                fighter,
                e,
                x,
                y,
                DASH_BOMB_DAMAGE,
                361,
                50,
                40,
                DASH_BOMB_SIZE,
                0,
                "collision_attr_fire",
                *COLLISION_SOUND_ATTR_BOMB,
            );
        }
    }
}

/// 上B は、忍術の技の種類とは別に、出した瞬間に透明にする
unsafe fn check_special_hi(e: usize, st: i32) {
    if NINJUTSU_T[e] > 0 && st == *FIGHTER_STATUS_KIND_SPECIAL_HI {
        NINJUTSU_T[e] = 0;
        INVIS_T[e] = INVISIBLE_FRAMES;
    }
}

// ---------------------------------------------------------------
// 敵にかけた効果（かけたゲッコウガの攻撃判定として出す）
// ---------------------------------------------------------------
unsafe fn update_debuffs(fighter: &mut L2CFighterCommon, e: usize) {
    // ここは「かけたゲッコウガ」の処理で呼ぶ。e = ゲッコウガ
    for v in 0..8 {
        let t = match fighter_at(v as i32) {
            Some(t) => t,
            None => {
                SHOCK_LEFT[v] = 0;
                CURSE_T[v] = 0;
                CONFUSE_LEFT[v] = 0;
                continue;
            }
        };
        let tx = PostureModule::pos_x(t);
        let ty = PostureModule::pos_y(t) + 8.0;

        // 横強の電撃: 40フレームに1回、電気のダメージと少しのしびれ
        if SHOCK_LEFT[v] > 0 && SHOCK_BY[v] == e {
            SHOCK_T[v] -= 1;
            if SHOCK_T[v] % 10 == 0 {
                effect_on_body(t, "sys_hit_elec", 0.6);
            }
            if SHOCK_T[v] <= 0 {
                SHOCK_T[v] = SHOCK_INTERVAL;
                SHOCK_LEFT[v] -= 1;
                remote_attack(fighter, e, tx, ty, SHOCK_DAMAGE, 361, 0, 10, 10.0, 0, "collision_attr_paralyze", *COLLISION_SOUND_ATTR_ELEC);
            }
        }

        // 前空中の呪い: 10秒後に、強烈な斬撃（シールドは必ず割れる）
        if CURSE_T[v] > 0 && CURSE_BY[v] == e {
            CURSE_T[v] -= 1;
            if CURSE_T[v] % 60 == 0 && CURSE_T[v] > 0 {
                effect_on_body(t, "sys_hit_magic", 0.4);
            }
            if CURSE_T[v] == 0 {
                let boma = fighter.module_accessor;
                effect_at(boma, "sys_smash_flash", tx, ty, 3.0, Some((1.0, 0.2, 0.3)));
                effect_at(boma, "sys_hit_magic", tx, ty, 2.0, Some((1.0, 0.3, 0.3)));
                remote_attack(
                    fighter,
                    e,
                    tx,
                    ty,
                    CURSE_SLASH_DAMAGE,
                    361,
                    80,
                    60,
                    CURSE_SLASH_SIZE,
                    CURSE_SLASH_SHIELD,
                    "collision_attr_cutup",
                    *COLLISION_SOUND_ATTR_CUTUP,
                );
            }
        }

        // 下投げの呪い: 20フレームごとに、向きを反対にして混乱させる
        if CONFUSE_LEFT[v] > 0 && CONFUSE_BY[v] == e {
            CONFUSE_T[v] -= 1;
            if CONFUSE_T[v] <= 0 {
                CONFUSE_T[v] = CONFUSE_INTERVAL;
                CONFUSE_LEFT[v] -= 1;
                remote_attack(fighter, e, tx, ty, 1.0, 361, 0, 5, 10.0, 0, "collision_attr_turn", *COLLISION_SOUND_ATTR_PUNCH);
            }
        }
    }
}

// ---------------------------------------------------------------
// すべてのキャラクターの毎フレームの処理
// ---------------------------------------------------------------
unsafe extern "C" fn fighter_frame(fighter: &mut L2CFighterCommon) {
    let boma = fighter.module_accessor;
    let entry = WorkModule::get_int(boma, *FIGHTER_INSTANCE_WORK_ID_INT_ENTRY_ID);
    if entry < 0 || entry >= 8 {
        return;
    }
    let e = entry as usize;
    let st = StatusModule::status_kind(boma);
    if st == *FIGHTER_STATUS_KIND_ENTRY {
        // 新しい試合: この人にかかった効果を消す
        SHOCK_LEFT[e] = 0;
        CURSE_T[e] = 0;
        CONFUSE_LEFT[e] = 0;
        BOMB_T[e] = [0; MAX_BOMBS];
    }

    let is_ninja = utility::get_kind(&mut *boma) == *FIGHTER_KIND_GEKKOUGA
        && WorkModule::get_int(boma, *FIGHTER_INSTANCE_WORK_ID_INT_COLOR) == NINJA_COLOR;
    if is_ninja {
        check_special_hi(e, st);
        gekkouga_frame(fighter, e);
        update_debuffs(fighter, e);
    }

    // 前のフレームの % を残す（ダメージ 2倍と、当たった敵を見つけるのに使う）
    PREV_DAMAGE[e] = DamageModule::damage(fighter.module_accessor, 0);
}

#[skyline::main(name = "ninja_greninja")]
pub fn main() {
    Agent::new("fighter")
        .on_line(Main, fighter_frame)
        .install();
}
