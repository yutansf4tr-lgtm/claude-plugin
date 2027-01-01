//! Trevenant（ミュウツーの2番目のカラー = 内部値1）用プラグイン（trevenant）
//!
//! 基本性能:
//!   - いつも大きさが2倍 / ふっとばされやすさ0.5倍 / 歩く・走るが遅い
//!   - いつも空を飛んでいる: スティックの方向へゆっくり移動。高さを保つ（勝手に落ちない）。急降下しない。
//!     空中ジャンプはできない。着地しない（地上に降りたらすぐ飛び上がる）。ふっとばされている間は飛行が止まる
//!   - 横アピール（十字キーの左右）で、その方向を向く
//!   - ダークエネルギー: ダーク技を使ってから5秒たつとチャージ（頭の上が紫に光る）。
//!     チャージ中に下の技を出すと、ふつうの技の代わりにダーク技が出る（チャージを使い切る）
//!
//! ダーク技:
//!   空N : 大きめの弱いダークボール6個が、出た場所を中心にゆっくり回りながら遠くまで広がる（壁を通りぬける）。
//!         1秒おきに3回。回る向きは使うたびに入れかわる
//!   空上: 右スティック = 迫撃砲のように、ダークボール3個を打ち上げ、敵のいた場所へゆっくり落とす。地面や敵で爆発
//!   空前: 右スティック = 小さいダークボールを前方5方向へ（1秒でまたチャージ） / A = 5個並んだ玉の壁がまっすぐ進む（貫通）
//!   空後: 右スティック = 跳ね返る玉3個（3秒でまたチャージ） / A = ゆっくり加速しながら敵を追いかける玉（爆発）
//!   空下: 右スティック = 真下に最大サイズの玉。敵か壁・床で爆発し、6方向へ貫通する玉（3秒でまたチャージ）
//!   下B : 溜め（元の下Bを0.5倍速）のあと、目から前へまっすぐ貫通レーザー
//!   空中でつかみ: 小さいダークボール10個が、敵の方へなだれのように降りかかる（爆発）
//!   空中で下アピール: 真上にダークボールを打ち上げたあと、ステージの地面があるところへダークボールが降り注ぐ（屋根の下は安全）
//!   空中で上アピール: 自分を中心にねんりきで溜め、1秒後に巨大な波動（30ダメージ。シールドや回避で防げる）
//!   ジャンプボタン: そのまま = 回転弾幕 / 下 = 4方向を45度ずつ回して6回（6秒でまたチャージ） / 上 = 花火 /
//!     前 = 大きい玉3個が回りながら敵の方へ / 後 = まわりに10個並べて広がる
//!   空上A: 大きい玉4個の衛星 / 空下A: 枝分かれしながら下へ伸びる根っこ
//!   横B: 20フレーム後、ランダムな敵の位置でねんりきが縮み、闇の爆発
//!   上B: テレポートで消えた瞬間に、一番近い敵へ小さいシャドーボール3発
//! そのほか:
//!   1回倒されたら終わり: 残りストックがあっても、復活するたびに場外へ送られてすぐ倒れる
//!   空中回避で左右の位置が反転（x → -x）。空中回避はすぐまた使える / NBのシャドーボールが2倍長持ち
//!   空下はいつもとても遅い / 上Bはテレポートするまでが0.3倍速。空中で何度でも使える

#![allow(non_snake_case)]

use smash::app::{self, lua_bind::*, sv_battle_object};
use smash::hash40;
use smash::lib::lua_const::*;
use smash::lua2cpp::{L2CFighterCommon, L2CWeaponCommon};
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
const NAIR_GROW: f32 = 0.9; // 1フレームに広がる量
const NAIR_SPIN: f32 = 0.8; // 1フレームに回る角度（度）
const NAIR_LIFE: i32 = 240;
const NAIR_START_STEP: f32 = 20.0;
const NAIR_RECHARGE: i32 = 120; // 2秒でまたチャージ
/// 空N（モード2）: 右回りと左回りの輪が重なって交差しながら広がる
const NAIR2_SCALE: f32 = 1.2;
const NAIR2_GROW: f32 = 1.1;
const NAIR2_SPIN: f32 = 1.0;
const NAIR2_WAVE_GAP: i32 = 50; // 1回使うたびに、次の開始角度をこれだけずらす
const NAIR_DAMAGE: f32 = 3.0;

/// 空上（迫撃砲）
const UAIR_SCALE: f32 = 2.1;
const UAIR_GAP: i32 = 20; // 1個ずつ打ち上げる間隔
const UAIR_FLIGHT: f32 = 90.0; // 打ち上げてから落ちるまでのフレーム数
const UAIR_GRAVITY: f32 = 0.08;
const UAIR_DAMAGE: f32 = 10.0;
const UAIR_BLAST: f32 = 16.0;

/// 空前
const FAIR_SCALE: f32 = 0.7;
const FAIR_SPEED: f32 = 3.5;
const FAIR_LIFE: i32 = 50;
const FAIR_DAMAGE: f32 = 4.0;
const FAIR_RECHARGE: i32 = 60; // 使ったあと、これだけのフレームでまたチャージされる
/// 空前（Aボタン）: 5個縦に並んだ玉の壁が、まっすぐ進む（相手や地形を貫通）
const FAIR_WALL_SPEED: f32 = 1.0;
const FAIR_WALL_GAP: f32 = 12.0;
const FAIR_WALL_LIFE: i32 = 270;
const FAIR_WALL_RECHARGE: i32 = 120; // 2秒でまたチャージ
const FAIR_WALL_DAMAGE: f32 = 5.0;

/// 空後
const BAIR_COUNT: i32 = 3;
const BAIR_SCALE: f32 = 1.2;
const BAIR_SPEED: f32 = 3.0;
const BAIR_RANDOM: f32 = 1.2; // 最初の勢いのばらつき
const BAIR_GRAVITY: f32 = 0.12;
const BAIR_BOUNCES: i32 = 8;
const BAIR_LIFE: i32 = 300;
const BAIR_DAMAGE: f32 = 5.0;
const BAIR_RECHARGE: i32 = 120; // 跳ね返る3個: 2秒でまたチャージ
const HOMING_RECHARGE: i32 = 180; // 追いかける玉: 3秒でまたチャージ
/// 空後（Aボタン）: ゆっくり加速しながら敵を追いかける玉
const HOMING_SCALE: f32 = 1.5;
const HOMING_ACCEL: f32 = 0.06;
const HOMING_MAX_SPEED: f32 = 4.5;
const HOMING_LIFE: i32 = 240;
const HOMING_DAMAGE: f32 = 14.0;
const HOMING_BLAST: f32 = 16.0;

/// 空下
const DAIR_RATE: f32 = 0.4;
const DAIR_SCALE: f32 = 3.0;
const DAIR_SPEED: f32 = 3.0;
const DAIR_DAMAGE: f32 = 8.0;
const DAIR_BLAST_DAMAGE: f32 = 12.0;
const DAIR_SHARD_SCALE: f32 = 1.2;
const DAIR_SHARD_SPEED: f32 = 3.0;
const DAIR_SHARD_DAMAGE: f32 = 6.0;
const DAIR_RECHARGE: i32 = 180; // 3秒でまたチャージ

/// ジャンプボタン（X）: 真上から向いている方へ25度ずつ回しながら、小さい弾をたくさん
const SPIRAL_COUNT: i32 = 90;
const SPIRAL_GAP: i32 = 2;
const SPIRAL_STEP: f32 = 18.0;
const SPIRAL_SPEED: f32 = 1.6;
const SPIRAL_SCALE: f32 = 0.9;
const SPIRAL_DAMAGE: f32 = 3.0;
/// ジャンプボタン＋スティック下（Y）: 4方向を、45度ずつ回しながら6回
const CROSS_WAVES: i32 = 10;
const CROSS_GAP: i32 = 20;
const CROSS_SPEED: f32 = 2.2;
const CROSS_SCALE: f32 = 1.3;
const CROSS_DAMAGE: f32 = 4.0;
const CROSS_RECHARGE: i32 = 360; // 6秒でまたチャージ

/// 横B: 20フレーム後、ランダムな敵の位置に「ねんりき」。30フレームで小さくなり、消える瞬間に闇の爆発
const SIDEB_DELAY: i32 = 20;
const SIDEB_SHRINK: i32 = 60;
const SIDEB_EFFECT_SCALE: f32 = 2.0;
const SIDEB_EFFECT_RATE: f32 = 0.35;
const SIDEB_DAMAGE: f32 = 18.0;
const SIDEB_BLAST: f32 = 18.0;

/// 上B: テレポートで消えたとき、一番近い敵へ小さいシャドーボール3発
const UPB_BALLS: i32 = 3;
const UPB_BALL_SPEED: f32 = 5.0;
const UPB_BALL_SCALE: f32 = 0.6;
const UPB_BALL_DAMAGE: f32 = 3.0;

/// NB: シャドーボールが消えるまでの時間の倍率
const NB_LIFE_MUL_EVERY: i32 = 2; // この数のフレームに1回、残り時間を1フレーム戻す（2 = 2倍長持ち）

/// −ボタンで、空前・空後・空上・空下のダーク技を2つのモードで切りかえる
/// モード1（最初）: 拡散する弾 / 跳ね返る3個 / 迫撃砲 / 6方向の爆弾
/// モード2      : 弾の壁 / 追いかける玉 / 衛星 / 根っこ
const MINUS_BIT: u64 = 1 << 11;
/// 1回倒されたら終わり: 2回目以降は、復活するたびに場外の遠くへ送って、すぐまた倒れるようにする
const ONE_LIFE: bool = true;
/// 試合が始まってからこのフレームの間は、倒されても「1回倒された」に数えない（1200 = 20秒）
const ONE_LIFE_GRACE: i32 = 1200;
/// ダメージが多いほど、ふっとばされたあと飛べるようになるまでの時間がのびる
/// （NOFLY_FROM% を超えた分 × NOFLY_PER_PERCENT フレーム）
const NOFLY_FROM: f32 = 50.0;
const NOFLY_PER_PERCENT: f32 = 0.6;
/// 空下（右スティック）: 元の空下の攻撃判定が出るフレーム
const DAIR_FIRE_FRAME: f32 = 19.0;
/// ダークボールを撃つ音（連続で鳴りすぎないよう、この間隔をあける）
const SHOT_SE: &str = "se_mewtwo_attackhard_l01";
const SHOT_SE_GAP: i32 = 6;
/// 爆発のエフェクトの大きさ（爆発の範囲に対する割合）
const BOMB_EFFECT_RATIO: f32 = 0.06;

/// 空上（Aボタン）: 衛星。大きい玉4個が Trevenant のまわりをゆっくり回る
const ORBIT_COUNT: i32 = 4;
const ORBIT_SCALE: f32 = 1.8;
const ORBIT_RADIUS: f32 = 45.0;
const ORBIT_SPIN: f32 = 1.6;
const ORBIT_LIFE: i32 = 300;
const ORBIT_DAMAGE: f32 = 6.0;
/// 空下（Aボタン）: 根っこ。玉がゆっくり下へ進み、ROOT_SPLIT フレームごとに2つに枝分かれ（ROOT_GENS 回まで）
const ROOT_SPEED: f32 = 1.5;
const ROOT_SPLIT: i32 = 20;
const ROOT_GENS: i32 = 3;
const ROOT_SCALE: f32 = 1.0;
const ROOT_DAMAGE: f32 = 5.0;
/// ジャンプ＋上: 花火。大きい玉を打ち上げ、破裂して全方向へ貫通する小さい弾
const FW_RISE: i32 = 80; // 上がりきるまでのフレーム（前の2倍で、時間差になる）
const FW_SPEED: f32 = 1.25; // 上がる距離は前より少し短い（80 × 1.25 = 100）
const FW_SHARDS: i32 = 16;
const FW_SHARD_SPEED: f32 = 2.5;
const FW_SHARD_DAMAGE: f32 = 4.0;
/// ジャンプ＋前: 大きい玉3個が、見えない中心のまわりを回りながら、一番近い敵の方へ進む（貫通。回っている間に入ってくぐれば避けられる）
const TRI_RADIUS: f32 = 35.0;
const TRI_SPIN: f32 = 2.0;
const TRI_SPEED: f32 = 1.6;
const TRI_LIFE: i32 = 200;
const TRI_SCALE: f32 = 2.0;
const TRI_DAMAGE: f32 = 8.0;
const ROW_COUNT: i32 = 6;
const ROW_GAP: f32 = 48.0;
const ROW_HEIGHT: f32 = 45.0;
const ROW_HOLD: i32 = 30;
const ROW_ANGLE: f32 = -35.0; // 前から何度下へ
const ROW_SPEED: f32 = 2.2;
const ROW_SCALE: f32 = 2.0;
const ROW_DAMAGE: f32 = 8.0;
/// ジャンプ＋後: 広い範囲のランダムな位置から、小さく速い玉が一番近い敵を狙う
const SNIPE_COUNT: i32 = 12;
const SNIPE_GAP: i32 = 4;
const SNIPE_AREA_X: f32 = 80.0;
const SNIPE_AREA_Y: f32 = 45.0;
const SNIPE_HOLD: i32 = 15;
const SNIPE_SPEED: f32 = 5.0;
const SNIPE_SCALE: f32 = 0.6;
const SNIPE_DAMAGE: f32 = 3.0;

/// 空中でつかみ: なだれ
const GRAB_COUNT: i32 = 10;
const GRAB_GAP: i32 = 2;
const GRAB_SCALE: f32 = 0.6;
const GRAB_GRAVITY: f32 = 0.12;
const GRAB_DAMAGE: f32 = 5.0;
const GRAB_BLAST: f32 = 10.0;

/// 空中で下アピール: 降り注ぐダークボール
const RAIN_UP_COUNT: i32 = 4; // 最初に真上へ打ち上げる（演出）
const RAIN_COUNT: i32 = 14;
const RAIN_DELAY: i32 = 50; // 打ち上げてから降り始めるまで
const RAIN_GAP: i32 = 6;
const RAIN_X_RANGE: f32 = 180.0; // ステージの真ん中からこの範囲のどこかに降る
const RAIN_TOP: f32 = 170.0; // 降り始める高さ
const RAIN_SPEED: f32 = 2.5;
const RAIN_SCALE: f32 = 1.3;
const RAIN_DAMAGE: f32 = 9.0;
const RAIN_BLAST: f32 = 14.0;

/// ジャンプ＋後: まわりに36度ずつ10個並べ、少し止まってから、それぞれの方向へまっすぐ広がる（貫通）
const RING_COUNT: i32 = 10;
const RING_RADIUS: f32 = 20.0;
const RING_HOLD: i32 = 15;
const RING_SPEED: f32 = 2.5;
const RING_SCALE: f32 = 1.0;
const RING_DAMAGE: f32 = 6.0;
const RING_RECHARGE: i32 = 60; // 1秒でまたチャージ
const RING_WAVES: i32 = 4; // 間をあけて4回
const RING_WAVE_GAP: i32 = 25;
const RING_TURN: f32 = 9.0; // 1回ごとにずらす角度
/// ジャンプボタン（そのまま）: 3秒でまたチャージ
const SPIRAL_RECHARGE: i32 = 180;
/// 空中で上アピール: ねんりきで溜めてから（自分を中心に縮んでいく）、巨大な波動。シールドや回避で防げる
const WAVE_CHARGE: i32 = 60;
const WAVE_DAMAGE: f32 = 30.0;
/// 空中で上アピール: 巨大なねんりきの波動（触れた敵を小さくする）
const WAVE_EFFECT: &str = "mewtwo_nenriki";
const WAVE_SCALE: f32 = 2.5;
const WAVE_RADIUS: f32 = 70.0;
const SHRINK_MUL: f32 = 0.5;
const SHRINK_TIME: i32 = 600; // 10秒

/// 上B
const UPB_START_RATE: f32 = 0.3;

/// 下B（レーザー）: 溜めは元の下Bの0.25倍速（元の判定が出るフレームで撃つ）
const DOWNB_RATE: f32 = 0.25;
const DOWNB_FIRE_FRAME: f32 = 16.0;
const LASER_EFFECT: &str = "mewtwo_final_shot";
const LASER_LEN: f32 = 220.0;
const LASER_EYE_Y: f32 = 16.0; // 足元から目までの高さ（大きさ1のとき）
const LASER_SHOW: i32 = 30;
const LASER_DAMAGE: f32 = 3.0; // 連続ヒット1回分
const LASER_HIT_EVERY: i32 = 4;
const LASER_FINISH_DAMAGE: f32 = 12.0; // 最後の1発（大きくふっとばす）
const LASER_FINISH_KBG: i32 = 100;
const LASER_FINISH_BKB: i32 = 75;
const LASER_SIZE: f32 = 7.0;
/// レーザーの見た目の候補（見比べモード）。下Bのレーザーを撃つたびに次の候補へ。頭の上の光の数 = 番号
/// (向き x, 向き y, 向き z, 伸ばす向き: 0 = x / 1 = y / 2 = z, 伸ばす倍率)
const LASER_CANDIDATES: [(f32, f32, f32, i32, f32); 3] = [
    (0.0, 0.0, 0.0, 0, 10.0),
    (0.0, 90.0, 0.0, 2, 10.0),
    (0.0, 0.0, -90.0, 1, 10.0),
];
const LASER_COMPARE_MODE: bool = false;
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
const K_LOB: u8 = 4; // 重力で落ちる。地面や敵で爆発
const K_DRILL: u8 = 5; // 空下の大玉: 敵を貫通、壁や床で爆発して6方向へ
const K_VISUAL: u8 = 6; // 当たらない演出用
const K_HOMING: u8 = 7; // ゆっくり加速しながら敵を追う。地面や敵で爆発
const K_ORBIT: u8 = 8; // Trevenant のまわりを回る
const K_ROOT: u8 = 9; // 枝分かれしながら下へ
const K_FIREWORK: u8 = 10; // 上へ上がって破裂
const K_TRI: u8 = 11; // 動く中心のまわりを回る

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
    grav: f32,
    blast_dmg: f32,
    blast_size: f32,
    pierce: bool,
    pierce_enemy: bool, // 敵だけ通りぬける（壁では消える）
    hold: i32, // 現れてから動き出すまで
    aim: bool, // 動き出す瞬間に、一番近い敵へ向き直す
    gen: i32,
}
const EMPTY_BALL: Ball = Ball {
    on: false, kind: 0, wait: 0, t: 0, life: 0, x: 0.0, y: 0.0, vx: 0.0, vy: 0.0, scale: 1.0, dmg: 0.0,
    range: 0.0, eff: 0, cx: 0.0, cy: 0.0, r: 0.0, ang: 0.0, dang: 0.0, bounces: 0, hit_cd: 0, grav: 0.0,
    blast_dmg: 0.0, blast_size: 0.0, pierce: false, pierce_enemy: false, hold: 0, aim: false, gen: 0,
};
const MAX_BALLS: usize = 160;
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
static mut FLY_ACTIVE: [bool; 8] = [false; 8];
static mut NAIR_START: [f32; 8] = [0.0; 8];
const MAX_SB: usize = 8;
static mut SB_WAIT: [[i32; MAX_SB]; 8] = [[0; MAX_SB]; 8];
static mut SB_T: [[i32; MAX_SB]; 8] = [[0; MAX_SB]; 8];
static mut SB_X: [[f32; MAX_SB]; 8] = [[0.0; MAX_SB]; 8];
static mut SB_Y: [[f32; MAX_SB]; 8] = [[0.0; MAX_SB]; 8];
static mut SB_EFF: [[u32; MAX_SB]; 8] = [[0; MAX_SB]; 8];
static mut NOFLY_T: [i32; 8] = [0; 8];
static mut DIED_ONCE: [bool; 8] = [false; 8];
static mut MATCH_T: [i32; 8] = [0; 8];
static mut WAVE_T: [i32; 8] = [0; 8];
static mut WAVE_EFF: [u32; 8] = [0; 8];
static mut ROOT_PENDING: [bool; 8] = [false; 8];
static mut WAS_NOFLY: [bool; 8] = [false; 8];
static mut NB_TICK: [u32; 64] = [0; 64];
static mut SE_CD: [i32; 8] = [0; 8];
static mut DARK_MODE: usize = 0;
static mut MODE_SHOWN: [usize; 8] = [0; 8];
static mut MINUS_PREV: [bool; 9] = [false; 9];
static mut UPB_X: [f32; 8] = [0.0; 8];
static mut UPB_Y: [f32; 8] = [0.0; 8];
static mut LASER_X: [f32; 8] = [0.0; 8];
static mut LASER_Y: [f32; 8] = [0.0; 8];
static mut LASER_LR: [f32; 8] = [1.0; 8];
static mut FLY_Y: [f32; 8] = [0.0; 8];
static mut RAND_STATE: u32 = 0x2468_ace1;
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

unsafe fn rand01() -> f32 {
    RAND_STATE = RAND_STATE.wrapping_mul(1103515245).wrapping_add(12345);
    ((RAND_STATE >> 16) & 0x7FFF) as f32 / 32767.0
}

unsafe fn explode(fighter: &mut L2CFighterCommon, e: usize, x: f32, y: f32, dmg: f32, size: f32) {
    let boma = fighter.module_accessor;
    EffectModule::req(boma, Hash40::new(BOMB_EFFECT), &Vector3f { x, y, z: 0.0 }, &Vector3f { x: 0.0, y: 0.0, z: 0.0 }, size * BOMB_EFFECT_RATIO, 0, -1, false, 0);
    remote_attack(fighter, e, x, y, dmg, 361, 70, 45, size);
}

/// まっすぐ飛ぶボールを1つ出す（ang は世界での向き、度）
unsafe fn spawn_straight(e: usize, x: f32, y: f32, ang: f32, speed: f32, scale: f32, dmg: f32, life: i32, wait: i32) {
    spawn_straight_p(e, x, y, ang, speed, scale, dmg, life, wait, false);
}

/// pierce = true なら、壁も敵も通りぬける（敵には少し間をあけて何度か当たる）
unsafe fn spawn_straight_p(e: usize, x: f32, y: f32, ang: f32, speed: f32, scale: f32, dmg: f32, life: i32, wait: i32, pierce: bool) {
    if let Some(b) = new_ball(e) {
        b.pierce = pierce;
        b.kind = K_STRAIGHT;
        b.wait = wait;
        b.x = x;
        b.y = y;
        b.vx = ang.to_radians().cos() * speed;
        b.vy = ang.to_radians().sin() * speed;
        b.life = life;
        b.scale = scale;
        b.dmg = dmg;
        b.range = 6.0 + 4.0 * scale;
    }
}

/// 放物線で (tx, ty) に落ちるボールを1つ出す
unsafe fn spawn_lob(e: usize, x: f32, y: f32, tx: f32, ty: f32, flight: f32, grav: f32, scale: f32, dmg: f32, blast: f32, wait: i32) {
    if let Some(b) = new_ball(e) {
        b.kind = K_LOB;
        b.wait = wait;
        b.x = x;
        b.y = y;
        b.vx = (tx - x) / flight;
        b.vy = (ty - y) / flight + 0.5 * grav * flight;
        b.grav = grav;
        b.life = (flight * 2.0) as i32 + 60;
        b.scale = scale;
        b.range = 6.0 + 4.0 * scale;
        b.blast_dmg = dmg;
        b.blast_size = blast;
    }
}

unsafe fn update_balls(fighter: &mut L2CFighterCommon, e: usize) {
    let boma = fighter.module_accessor;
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
            // 撃つ音（演出用の玉や枝分かれでは鳴らさない）
            if SE_CD[e] <= 0 && b.kind != K_VISUAL && !(b.kind == K_ROOT && b.gen > 0) {
                macros::PLAY_SE(fighter, Hash40::new(SHOT_SE));
                SE_CD[e] = SHOT_SE_GAP;
            }
        }
        b.t += 1;
        if b.hit_cd > 0 {
            b.hit_cd -= 1;
        }
        let mut dead = false;
        let mut boom = false;
        let mut shards = false;
        match b.kind {
            K_SPIRAL => {
                b.r += if b.grav != 0.0 { b.grav } else { NAIR_GROW };
                b.ang += b.dang;
                b.x = b.cx + b.r * b.ang.to_radians().cos();
                b.y = b.cy + b.r * b.ang.to_radians().sin();
            }
            K_STRAIGHT | K_VISUAL => {
                if b.t == b.hold && b.aim {
                    let sp = (b.vx * b.vx + b.vy * b.vy).sqrt();
                    if let Some((ex, ey)) = nearest_enemy_pos(e, b.x, b.y) {
                        let a = (ey - b.y).atan2(ex - b.x);
                        b.vx = a.cos() * sp;
                        b.vy = a.sin() * sp;
                    }
                }
                if b.t > b.hold {
                    if b.kind == K_STRAIGHT && !b.pierce && wall_hit(boma, b.x, b.y, b.vx, b.vy) {
                        dead = true;
                    }
                    b.x += b.vx;
                    b.y += b.vy;
                }
            }
            K_TRI => {
                b.cx += b.vx;
                b.cy += b.vy;
                b.ang += b.dang;
                b.x = b.cx + b.r * b.ang.to_radians().cos();
                b.y = b.cy + b.r * b.ang.to_radians().sin();
            }
            K_ORBIT => {
                b.ang += b.dang;
                let (ox, oy) = (PostureModule::pos_x(boma), PostureModule::pos_y(boma) + 10.0 * SCALE);
                b.x = ox + b.r * b.ang.to_radians().cos();
                b.y = oy + b.r * b.ang.to_radians().sin();
            }
            K_ROOT => {
                // 壁も敵も通りぬける
                if b.t >= ROOT_SPLIT && b.gen < ROOT_GENS {
                    // 2つに枝分かれ（世代が進むほど開き方を小さく）
                    let spread = 35.0 - 10.0 * b.gen as f32;
                    let a = b.vy.atan2(b.vx).to_degrees();
                    for side in [-1.0f32, 1.0] {
                        if let Some(c) = new_ball(e) {
                            let na = (a + side * spread).to_radians();
                            c.kind = K_ROOT;
                            c.wait = 1;
                            c.x = b.x;
                            c.y = b.y;
                            c.vx = na.cos() * ROOT_SPEED;
                            c.vy = na.sin() * ROOT_SPEED;
                            c.gen = b.gen + 1;
                            c.life = ROOT_SPLIT * 3;
                            c.scale = b.scale;
                            c.dmg = b.dmg;
                            c.range = b.range;
                        }
                    }
                    dead = true;
                }
                b.x += b.vx;
                b.y += b.vy;
            }
            K_FIREWORK => {
                b.y += FW_SPEED;
                if b.t >= FW_RISE || wall_hit(boma, b.x, b.y, 0.0, FW_SPEED * 2.0) {
                    flash(boma, b.x, b.y, 1.0, true);
                    // 輪を2回。2回目は半分ずらして、1回目のすき間を埋める
                    let step = 360.0 / FW_SHARDS as f32;
                    for ring in 0..2 {
                        for n in 0..FW_SHARDS {
                            let a = n as f32 * step + ring as f32 * step * 0.5;
                            spawn_straight_p(e, b.x, b.y, a, FW_SHARD_SPEED, 0.7, FW_SHARD_DAMAGE, 100, 1 + ring * 14, true);
                        }
                    }
                    dead = true;
                }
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
            K_LOB => {
                b.vy -= b.grav;
                if b.t > 3 && wall_hit(boma, b.x, b.y, b.vx, b.vy) {
                    boom = true;
                }
                b.x += b.vx;
                b.y += b.vy;
            }
            K_HOMING => {
                // 一番近い敵の方へ、少しずつ加速（速くなるほど曲がりにくい）
                if let Some((ex, ey)) = nearest_enemy_pos(e, b.x, b.y) {
                    let (dx, dy) = (ex - b.x, ey - b.y);
                    let d = (dx * dx + dy * dy).sqrt().max(1.0);
                    b.vx += dx / d * HOMING_ACCEL;
                    b.vy += dy / d * HOMING_ACCEL;
                }
                let sp = (b.vx * b.vx + b.vy * b.vy).sqrt();
                if sp > HOMING_MAX_SPEED {
                    b.vx *= HOMING_MAX_SPEED / sp;
                    b.vy *= HOMING_MAX_SPEED / sp;
                }
                if b.t > 10 && wall_hit(boma, b.x, b.y, b.vx, b.vy) {
                    boom = true;
                }
                b.x += b.vx;
                b.y += b.vy;
            }
            K_DRILL => {
                if wall_hit(boma, b.x, b.y, b.vx, b.vy) {
                    boom = true;
                    shards = true;
                }
                b.x += b.vx;
                b.y += b.vy;
            }
            _ => dead = true,
        }

        // 敵に当たったか
        if b.kind != K_VISUAL && !dead && !boom && b.hit_cd <= 0 {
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
                    K_LOB | K_HOMING => boom = true,
                    K_ORBIT | K_ROOT | K_TRI => {
                        remote_attack(fighter, e, tx, ty, b.dmg, 361, 50, 35, 8.0);
                        b.hit_cd = 20;
                    }
                    K_FIREWORK => {}
                    K_STRAIGHT if b.pierce || b.pierce_enemy => {
                        remote_attack(fighter, e, tx, ty, b.dmg, 361, 50, 35, 8.0);
                        b.hit_cd = 15;
                    }
                    K_SPIRAL => {
                        // 通りぬける弱い玉: 少し間をあけて何度か当たる
                        remote_attack(fighter, e, tx, ty, b.dmg, 361, 40, 30, 8.0);
                        b.hit_cd = 15;
                    }
                    K_DRILL => {
                        // 大きい玉は貫通しない: 敵に当たっても爆発して6方向へ
                        remote_attack(fighter, e, tx, ty, b.dmg, 270, 50, 40, 10.0);
                        boom = true;
                        shards = true;
                    }
                    K_BOUNCE => {
                        // 当てて、跳ね返って残る
                        remote_attack(fighter, e, tx, ty, b.dmg, 361, 50, 35, 8.0);
                        let (dx, dy) = (b.x - tx, b.y - ty);
                        let d = (dx * dx + dy * dy).sqrt().max(0.1);
                        let sp = (b.vx * b.vx + b.vy * b.vy).sqrt().max(BAIR_SPEED);
                        b.vx = dx / d * sp;
                        b.vy = dy / d * sp;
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
            if b.kind == K_LOB || b.kind == K_HOMING {
                boom = true;
            } else {
                dead = true;
            }
        }
        if shards {
            // 空下の大玉: 6方向へ中くらいのボール（真横から60度ずつ）
            for n in 0..6 {
                // 小さい玉は壁も敵も貫通する
                spawn_straight_p(e, b.x, b.y + 4.0, n as f32 * 60.0, DAIR_SHARD_SPEED, DAIR_SHARD_SCALE, DAIR_SHARD_DAMAGE, 80, 1, true);
            }
        }
        if boom {
            explode(fighter, e, b.x, b.y, b.blast_dmg, b.blast_size);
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
/// 空N（モード2）: 右回りと左回りの輪が、重なって交差しながら広がる
unsafe fn dark_nair2(e: usize, x: f32, y: f32) {
    let start = NAIR_START[e];
    NAIR_START[e] = (start + NAIR_START_STEP) % 360.0;
    for w in 0..NAIR_WAVES {
        for dir in [-1.0f32, 1.0] {
            for n in 0..6 {
                if let Some(b) = new_ball(e) {
                    b.kind = K_SPIRAL;
                    b.wait = w * NAIR2_WAVE_GAP + 1;
                    b.cx = x;
                    b.cy = y;
                    b.x = x;
                    b.y = y;
                    b.r = 4.0;
                    b.ang = start + n as f32 * 60.0 + if dir > 0.0 { 30.0 } else { 0.0 };
                    b.dang = NAIR2_SPIN * dir;
                    b.grav = NAIR2_GROW;
                    b.life = NAIR_LIFE;
                    b.scale = NAIR2_SCALE;
                    b.dmg = NAIR_DAMAGE;
                    b.range = 9.0;
                }
            }
        }
    }
}

/// ジャンプ＋後: まわりに36度ずつ並べて、少し止まってから広がる
unsafe fn dark_ring(e: usize, x: f32, y: f32) {
    for w in 0..RING_WAVES {
    for n in 0..RING_COUNT {
        let a = n as f32 * 360.0 / RING_COUNT as f32 + w as f32 * RING_TURN;
        if let Some(b) = new_ball(e) {
            b.kind = K_STRAIGHT;
            b.pierce = true;
            b.wait = 1 + w * RING_WAVE_GAP;
            b.hold = RING_HOLD;
            b.x = x + RING_RADIUS * a.to_radians().cos();
            b.y = y + RING_RADIUS * a.to_radians().sin();
            b.vx = a.to_radians().cos() * RING_SPEED;
            b.vy = a.to_radians().sin() * RING_SPEED;
            b.life = RING_HOLD + 120;
            b.scale = RING_SCALE;
            b.dmg = RING_DAMAGE;
            b.range = 6.0 + 4.0 * RING_SCALE;
        }
    }
    }
}
unsafe fn dark_nair(e: usize, x: f32, y: f32) {
    let dir = NAIR_DIR[e];
    NAIR_DIR[e] = -dir;
    let start = NAIR_START[e];
    NAIR_START[e] = (start + NAIR_START_STEP) % 360.0;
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
                b.ang = start + n as f32 * 60.0;
                b.dang = NAIR_SPIN * dir;
                b.life = NAIR_LIFE;
                b.scale = NAIR_SCALE;
                b.dmg = NAIR_DAMAGE;
                b.range = 10.0;
            }
        }
    }
}

/// 空上: 迫撃砲。3個を順に打ち上げ、敵のいた場所へゆっくり落とす
unsafe fn dark_uair(e: usize, x: f32, y: f32) {
    for n in 0..3 {
        let (tx, ty) = nearest_enemy_pos(e, x, y).unwrap_or((x + (n as f32 - 1.0) * 40.0, y - 60.0));
        spawn_lob(e, x, y + 25.0 * SCALE, tx + (n as f32 - 1.0) * 15.0, ty, UAIR_FLIGHT, UAIR_GRAVITY, UAIR_SCALE, UAIR_DAMAGE, UAIR_BLAST, 1 + n * UAIR_GAP);
    }
}

unsafe fn dark_fair(e: usize, x: f32, y: f32, lr: f32) {
    for n in 0..5 {
        let a = (n as f32 - 2.0) * 15.0;
        let wa = if lr > 0.0 { a } else { 180.0 - a };
        spawn_straight(e, x + lr * 10.0 * SCALE, y, wa, FAIR_SPEED, FAIR_SCALE, FAIR_DAMAGE, FAIR_LIFE, 1);
    }
}

/// 空後: 3個。それぞれ少し違う勢いで、跳ね返りながら残る
unsafe fn dark_bair(e: usize, x: f32, y: f32, lr: f32) {
    for _ in 0..BAIR_COUNT {
        if let Some(b) = new_ball(e) {
            b.kind = K_BOUNCE;
            b.wait = 1;
            b.x = x - lr * 10.0 * SCALE;
            b.y = y;
            b.vx = -lr * (BAIR_SPEED + (rand01() * 2.0 - 1.0) * BAIR_RANDOM);
            b.vy = 1.0 + (rand01() * 2.0 - 1.0) * BAIR_RANDOM * 1.5;
            b.bounces = BAIR_BOUNCES;
            b.life = BAIR_LIFE;
            b.scale = BAIR_SCALE;
            b.dmg = BAIR_DAMAGE;
            b.range = 10.0;
        }
    }
}

/// 空下: 真下に最大サイズのボール
unsafe fn dark_dair(e: usize, x: f32, y: f32) {
    if let Some(b) = new_ball(e) {
        b.kind = K_DRILL;
        b.wait = 1;
        b.x = x;
        b.y = y;
        b.vx = 0.0;
        b.vy = -DAIR_SPEED;
        b.life = 200;
        b.scale = DAIR_SCALE;
        b.dmg = DAIR_DAMAGE;
        b.range = 16.0;
        b.blast_dmg = DAIR_BLAST_DAMAGE;
        b.blast_size = 18.0;
    }
}

/// 空中でつかみ: 小さいボール10個が敵の方へなだれのように
unsafe fn dark_grab(e: usize, x: f32, y: f32, lr: f32) {
    let (tx, ty) = nearest_enemy_pos(e, x, y).unwrap_or((x + lr * 80.0, y - 60.0));
    for n in 0..GRAB_COUNT {
        let flight = 40.0 + rand01() * 25.0;
        let ox = (rand01() * 2.0 - 1.0) * 25.0;
        spawn_lob(e, x, y + 20.0 * SCALE, tx + ox, ty, flight, GRAB_GRAVITY, GRAB_SCALE, GRAB_DAMAGE, GRAB_BLAST, 1 + n * GRAB_GAP);
    }
}

/// 空中で下アピール: 真上へ打ち上げ（演出）→ 地面があるところへ降り注ぐ
unsafe fn dark_rain(boma: *mut app::BattleObjectModuleAccessor, e: usize, x: f32, y: f32) {
    for n in 0..RAIN_UP_COUNT {
        if let Some(b) = new_ball(e) {
            b.kind = K_VISUAL;
            b.wait = 1 + n * 5;
            b.x = x + (n as f32 - 1.5) * 6.0;
            b.y = y + 25.0 * SCALE;
            b.vy = 7.0;
            b.life = 40;
            b.scale = 1.0;
        }
    }
    let mut made = 0;
    let mut tries = 0;
    while made < RAIN_COUNT && tries < RAIN_COUNT * 6 {
        tries += 1;
        let rx = (rand01() * 2.0 - 1.0) * RAIN_X_RANGE;
        // 降り始める場所から真下に地面があるか、先に調べる
        if !wall_hit(boma, rx, RAIN_TOP, 0.0, -(RAIN_TOP + 200.0)) {
            continue;
        }
        let a = -90.0 + (rand01() * 2.0 - 1.0) * 12.0;
        if let Some(b) = new_ball(e) {
            b.kind = K_LOB;
            b.wait = RAIN_DELAY + made * RAIN_GAP;
            b.x = rx;
            b.y = RAIN_TOP;
            b.vx = a.to_radians().cos() * RAIN_SPEED;
            b.vy = a.to_radians().sin() * RAIN_SPEED;
            b.grav = 0.0;
            b.life = 400;
            b.scale = RAIN_SCALE;
            b.range = 11.0;
            b.blast_dmg = RAIN_DAMAGE;
            b.blast_size = RAIN_BLAST;
        }
        made += 1;
    }
}

/// 空前（Aボタン）: 5個縦に並んだ玉の壁が、まっすぐ進む（相手や地形を貫通）
unsafe fn dark_fair_wall(e: usize, x: f32, y: f32, lr: f32) {
    let ang = if lr > 0.0 { 0.0 } else { 180.0 };
    for n in 0..5 {
        let oy = (n as f32 - 2.0) * FAIR_WALL_GAP;
        spawn_straight_p(e, x + lr * 10.0 * SCALE, y + oy, ang, FAIR_WALL_SPEED, 1.0, FAIR_WALL_DAMAGE, FAIR_WALL_LIFE, 1, true);
    }
}

/// 空後（Aボタン）: ゆっくり加速しながら敵を追いかける玉
unsafe fn dark_bair_homing(e: usize, x: f32, y: f32, lr: f32) {
    if let Some(b) = new_ball(e) {
        b.kind = K_HOMING;
        b.wait = 1;
        b.x = x - lr * 10.0 * SCALE;
        b.y = y;
        b.vx = -lr * 0.5;
        b.vy = 0.0;
        b.life = HOMING_LIFE;
        b.scale = HOMING_SCALE;
        b.range = 12.0;
        b.blast_dmg = HOMING_DAMAGE;
        b.blast_size = HOMING_BLAST;
    }
}

/// 空上（Aボタン）: 衛星
unsafe fn dark_orbit(e: usize) {
    for n in 0..ORBIT_COUNT {
        if let Some(b) = new_ball(e) {
            b.kind = K_ORBIT;
            b.wait = 1;
            b.ang = n as f32 * 360.0 / ORBIT_COUNT as f32;
            b.dang = ORBIT_SPIN;
            b.r = ORBIT_RADIUS;
            b.life = ORBIT_LIFE;
            b.scale = ORBIT_SCALE;
            b.dmg = ORBIT_DAMAGE;
            b.range = 14.0;
        }
    }
}

/// 空下（Aボタン）: 根っこ
unsafe fn dark_root(e: usize, x: f32, y: f32) {
    if let Some(b) = new_ball(e) {
        b.kind = K_ROOT;
        b.wait = 1;
        b.x = x;
        b.y = y;
        b.vx = 0.0;
        b.vy = -ROOT_SPEED;
        b.life = ROOT_SPLIT * 3;
        b.scale = ROOT_SCALE * 1.3;
        b.dmg = ROOT_DAMAGE;
        b.range = 10.0;
    }
}

/// ジャンプ＋上: 花火
unsafe fn dark_firework(e: usize, x: f32, y: f32) {
    if let Some(b) = new_ball(e) {
        b.kind = K_FIREWORK;
        b.wait = 1;
        b.x = x;
        b.y = y + 15.0 * SCALE;
        b.life = FW_RISE + 5;
        b.scale = 2.0;
        b.range = 0.0;
    }
}

/// ジャンプ＋前: 大きい玉3個が、見えない中心のまわりを回りながら、一番近い敵の方へ進む
unsafe fn dark_tri(e: usize, x: f32, y: f32, lr: f32) {
    let (tx, ty) = nearest_enemy_pos(e, x, y).unwrap_or((x + lr * 100.0, y));
    let a = (ty - y).atan2(tx - x);
    for n in 0..3 {
        if let Some(b) = new_ball(e) {
            b.kind = K_TRI;
            b.wait = 1;
            b.cx = x;
            b.cy = y;
            b.vx = a.cos() * TRI_SPEED;
            b.vy = a.sin() * TRI_SPEED;
            b.r = TRI_RADIUS;
            b.ang = n as f32 * 120.0;
            b.dang = TRI_SPIN;
            b.x = x + b.r * b.ang.to_radians().cos();
            b.y = y + b.r * b.ang.to_radians().sin();
            b.life = TRI_LIFE;
            b.scale = TRI_SCALE;
            b.dmg = TRI_DAMAGE;
            b.range = 16.0;
        }
    }
}

/// （以前のジャンプ＋前）頭上に6個並べて、斜め前へ前進
unsafe fn dark_row(e: usize, x: f32, y: f32, lr: f32) {
    let a = if lr > 0.0 { ROW_ANGLE } else { 180.0 - ROW_ANGLE };
    for n in 0..ROW_COUNT {
        let ox = (n as f32 - (ROW_COUNT - 1) as f32 / 2.0) * ROW_GAP;
        if let Some(b) = new_ball(e) {
            b.kind = K_STRAIGHT;
            b.pierce = true;
            b.wait = 1 + n * 3;
            b.hold = ROW_HOLD + (ROW_COUNT - 1 - n) * 3; // 全部そろってから一斉に動き出す
            b.x = x + ox;
            b.y = y + ROW_HEIGHT * SCALE;
            b.vx = a.to_radians().cos() * ROW_SPEED;
            b.vy = a.to_radians().sin() * ROW_SPEED;
            b.life = b.hold + 150;
            b.scale = ROW_SCALE;
            b.dmg = ROW_DAMAGE;
            b.range = 16.0;
        }
    }
}

/// ジャンプ＋後: 広い範囲のランダムな位置から、一番近い敵を狙う速い玉
unsafe fn dark_snipe(e: usize, x: f32, y: f32) {
    for n in 0..SNIPE_COUNT {
        if let Some(b) = new_ball(e) {
            b.kind = K_STRAIGHT;
            b.wait = 1 + n * SNIPE_GAP;
            b.hold = SNIPE_HOLD;
            b.aim = true;
            b.x = x + (rand01() * 2.0 - 1.0) * SNIPE_AREA_X;
            b.y = y + 10.0 * SCALE + (rand01() * 2.0 - 1.0) * SNIPE_AREA_Y;
            b.vx = SNIPE_SPEED;
            b.vy = 0.0;
            b.life = SNIPE_HOLD + 90;
            b.scale = SNIPE_SCALE;
            b.dmg = SNIPE_DAMAGE;
            b.range = 8.0;
        }
    }
}

/// ジャンプボタン（X）: 真上から、向いている方へ25度ずつ回しながら小さい弾をたくさん
unsafe fn dark_spiral(e: usize, x: f32, y: f32, lr: f32) {
    for n in 0..SPIRAL_COUNT {
        // 真上（90度）から、右向きなら右回り（角度を減らす）、左向きなら左回り
        let a = 90.0 - lr * SPIRAL_STEP * n as f32;
        spawn_straight_p(e, x, y, a, SPIRAL_SPEED, SPIRAL_SCALE, SPIRAL_DAMAGE, 150, 1 + n * SPIRAL_GAP, true);
    }
}

/// ジャンプボタン＋スティック下（Y）: 4方向を、45度ずつ回しながら6回（毎回そのときのミュウツーの位置から）
static mut DAIR_PENDING: [bool; 8] = [false; 8];
static mut CROSS_LEFT: [i32; 8] = [0; 8];
static mut CROSS_T: [i32; 8] = [0; 8];
unsafe fn update_cross(boma: *mut app::BattleObjectModuleAccessor, e: usize) {
    if CROSS_LEFT[e] <= 0 {
        return;
    }
    CROSS_T[e] -= 1;
    if CROSS_T[e] > 0 {
        return;
    }
    let wave = CROSS_WAVES - CROSS_LEFT[e];
    CROSS_LEFT[e] -= 1;
    CROSS_T[e] = CROSS_GAP;
    let x = PostureModule::pos_x(boma);
    let y = PostureModule::pos_y(boma) + 10.0 * SCALE;
    for n in 0..4 {
        let a = wave as f32 * 45.0 + n as f32 * 90.0;
        // 敵は通りぬける（壁では消える）
        if let Some(b) = new_ball(e) {
            b.kind = K_STRAIGHT;
            b.pierce_enemy = true;
            b.wait = 1;
            b.x = x;
            b.y = y;
            b.vx = a.to_radians().cos() * CROSS_SPEED;
            b.vy = a.to_radians().sin() * CROSS_SPEED;
            b.life = 150;
            b.scale = CROSS_SCALE;
            b.dmg = CROSS_DAMAGE;
            b.range = 6.0 + 4.0 * CROSS_SCALE;
        }
    }
}

/// 横B: 少しあとに、ランダムな敵の位置に「ねんりき」→ 小さくなって消える瞬間に闇の爆発
unsafe fn update_sideb(fighter: &mut L2CFighterCommon, e: usize) {
    let boma = fighter.module_accessor;
    for k in 0..MAX_SB {
        if SB_WAIT[e][k] > 0 {
            SB_WAIT[e][k] -= 1;
            if SB_WAIT[e][k] == 0 {
                // ランダムな敵を選ぶ
                let mut list: [(f32, f32); 8] = [(0.0, 0.0); 8];
                let mut n = 0;
                for i in 0..fighter_count() {
                    if let Some(tb) = fighter_at(i) {
                        if is_enemy(e, i, tb) {
                            list[n] = body_pos(tb);
                            n += 1;
                        }
                    }
                }
                if n > 0 {
                    let pick = ((rand01() * n as f32) as usize).min(n - 1);
                    SB_X[e][k] = list[pick].0;
                    SB_Y[e][k] = list[pick].1;
                    SB_EFF[e][k] = EffectModule::req(boma, Hash40::new("mewtwo_nenriki"), &Vector3f { x: SB_X[e][k], y: SB_Y[e][k], z: 0.0 }, &Vector3f { x: 0.0, y: 0.0, z: 0.0 }, SIDEB_EFFECT_SCALE, 0, -1, false, 0) as u32;
                    SB_T[e][k] = SIDEB_SHRINK;
                }
            }
        }
        if SB_T[e][k] > 0 {
            SB_T[e][k] -= 1;
            let h = SB_EFF[e][k];
            if h != 0 {
                let sc = SIDEB_EFFECT_SCALE * SB_T[e][k] as f32 / SIDEB_SHRINK as f32;
                EffectModule::set_rate(boma, h, SIDEB_EFFECT_RATE);
                EffectModule::set_scale(boma, h, &Vector3f { x: sc, y: sc, z: sc });
            }
            if SB_T[e][k] == 0 {
                if h != 0 {
                    EffectModule::kill(boma, h, false, false);
                    SB_EFF[e][k] = 0;
                }
                explode(fighter, e, SB_X[e][k], SB_Y[e][k], SIDEB_DAMAGE, SIDEB_BLAST);
            }
        }
    }
}

/// 空中で上アピール: 巨大なねんりきの波動。範囲の敵を小さくする
unsafe fn dark_wave(fighter: &mut L2CFighterCommon, e: usize) {
    // 溜め始め: 自分を中心に、ねんりきのエフェクトが縮んでいく
    let boma = fighter.module_accessor;
    let x = PostureModule::pos_x(boma);
    let y = PostureModule::pos_y(boma) + 10.0 * SCALE;
    if WAVE_EFF[e] != 0 {
        EffectModule::kill(boma, WAVE_EFF[e], false, false);
    }
    WAVE_EFF[e] = EffectModule::req(boma, Hash40::new(WAVE_EFFECT), &Vector3f { x, y, z: 0.0 }, &Vector3f { x: 0.0, y: 0.0, z: 0.0 }, WAVE_SCALE, 0, -1, false, 0) as u32;
    WAVE_T[e] = WAVE_CHARGE;
}

/// 上アピールの溜め → 巨大な波動（30ダメージ。シールドや回避で防げる）
unsafe fn update_wave(fighter: &mut L2CFighterCommon, e: usize) {
    if WAVE_T[e] <= 0 {
        return;
    }
    let boma = fighter.module_accessor;
    let x = PostureModule::pos_x(boma);
    let y = PostureModule::pos_y(boma) + 10.0 * SCALE;
    WAVE_T[e] -= 1;
    let h = WAVE_EFF[e];
    if h != 0 {
        let sc = WAVE_SCALE * WAVE_T[e] as f32 / WAVE_CHARGE as f32;
        EffectModule::set_pos(boma, h, &Vector3f { x, y, z: 0.0 });
        EffectModule::set_rate(boma, h, SIDEB_EFFECT_RATE);
        EffectModule::set_scale(boma, h, &Vector3f { x: sc, y: sc, z: sc });
    }
    if WAVE_T[e] == 0 {
        if h != 0 {
            EffectModule::kill(boma, h, false, false);
            WAVE_EFF[e] = 0;
        }
        // 巨大な波動: 見た目と、本物の攻撃判定（シールド・回避がそのまま効く）
        EffectModule::req(boma, Hash40::new(WAVE_EFFECT), &Vector3f { x, y, z: 0.0 }, &Vector3f { x: 0.0, y: 0.0, z: 0.0 }, WAVE_SCALE * 1.5, 0, -1, false, 0);
        flash(boma, x, y, 1.0, true);
        remote_attack(fighter, e, x, y, WAVE_DAMAGE, 361, 60, 60, WAVE_RADIUS);
    }
}

/// −ボタンが押された瞬間か（つながっているどのコントローラーでも）
unsafe fn minus_pressed() -> bool {
    let ids: [u32; 9] = [0, 1, 2, 3, 4, 5, 6, 7, 0x20];
    let mut pressed = false;
    for (n, id) in ids.iter().enumerate() {
        let mut down = false;
        let mut st = skyline::nn::hid::NpadHandheldState::default();
        if *id == 0x20 {
            skyline::nn::hid::GetNpadHandheldState(&mut st, id);
            down |= st.Buttons & MINUS_BIT != 0;
        } else {
            skyline::nn::hid::GetNpadFullKeyState(&mut st, id);
            down |= st.Buttons & MINUS_BIT != 0;
            let mut st2 = skyline::nn::hid::NpadHandheldState::default();
            skyline::nn::hid::GetNpadJoyDualState(&mut st2, id);
            down |= st2.Buttons & MINUS_BIT != 0;
            let mut st3 = skyline::nn::hid::NpadHandheldState::default();
            skyline::nn::hid::GetNpadJoyLeftState(&mut st3, id);
            down |= st3.Buttons & MINUS_BIT != 0;
        }
        if down && !MINUS_PREV[n] {
            pressed = true;
        }
        MINUS_PREV[n] = down;
    }
    pressed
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
    // 攻撃判定は、LASER_SHOW の間、連続で出す（update_laser）
    LASER_X[e] = ex;
    LASER_Y[e] = ey;
    LASER_LR[e] = lr;
}

/// レーザーの攻撃判定: 目から前へ LASER_LEN の細長いカプセル（貫通）
unsafe fn laser_attack(fighter: &mut L2CFighterCommon, e: usize, damage: f32, angle: u64, kbg: i32, bkb: i32) {
    let boma = fighter.module_accessor;
    let s = PostureModule::scale(boma).max(0.1);
    let lr = PostureModule::lr(boma);
    let x = PostureModule::pos_x(boma);
    let y = PostureModule::pos_y(boma);
    let (ex, ey, llr) = (LASER_X[e], LASER_Y[e], LASER_LR[e]);
    let slot = REMOTE_NEXT[e] % REMOTE_ATTACK_IDS.len();
    REMOTE_NEXT[e] += 1;
    REMOTE_CLEAR[e][slot] = 2;
    let z1 = (ex - x) * lr / s;
    let z2 = (ex + llr * LASER_LEN - x) * lr / s;
    let yy = (ey - y) / s;
    macros::ATTACK(
        fighter, REMOTE_ATTACK_IDS[slot], 1, Hash40::new("top"), damage, angle, kbg, 0, bkb, LASER_SIZE / s,
        0.0, yy, z1, Some(0.0), Some(yy), Some(z2),
        1.0, 1.0, *ATTACK_SETOFF_KIND_OFF, *ATTACK_LR_CHECK_POS, false, 0, 0.0, 0,
        false, false, false, false, true,
        *COLLISION_SITUATION_MASK_GA, *COLLISION_CATEGORY_MASK_ALL, *COLLISION_PART_MASK_ALL, false,
        Hash40::new("collision_attr_purple"), *ATTACK_SOUND_LEVEL_M, *COLLISION_SOUND_ATTR_FIRE, *ATTACK_REGION_MAGIC,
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

/// 飛行を止める状態（ふっとび中・つかまれ中・空中回避・復活台など）
unsafe fn no_fly_status(st: i32) -> bool {
    [
        *FIGHTER_STATUS_KIND_DAMAGE,
        *FIGHTER_STATUS_KIND_DAMAGE_AIR,
        *FIGHTER_STATUS_KIND_DAMAGE_FLY,
        *FIGHTER_STATUS_KIND_DAMAGE_FLY_ROLL,
        *FIGHTER_STATUS_KIND_DAMAGE_FLY_METEOR,
        *FIGHTER_STATUS_KIND_DAMAGE_FLY_REFLECT_LR,
        *FIGHTER_STATUS_KIND_DAMAGE_FLY_REFLECT_U,
        *FIGHTER_STATUS_KIND_DAMAGE_FLY_REFLECT_D,
        *FIGHTER_STATUS_KIND_REBIRTH,
        *FIGHTER_STATUS_KIND_THROWN,
        *FIGHTER_STATUS_KIND_CAPTURE_PULLED,
        *FIGHTER_STATUS_KIND_CAPTURE_WAIT,
        *FIGHTER_STATUS_KIND_CAPTURE_DAMAGE,
        *FIGHTER_STATUS_KIND_DEAD,
    ]
    .contains(&st)
}

unsafe fn fly(boma: *mut app::BattleObjectModuleAccessor, e: usize, st: i32, m: u64) {
    let in_air = StatusModule::situation_kind(boma) == *SITUATION_KIND_AIR;
    // 地上で動ける状態になったら、すぐ飛び上がる
    if !in_air {
        FLY_ACTIVE[e] = false;
        if is_ground_idle(st) {
            StatusModule::change_status_request_from_script(boma, *FIGHTER_STATUS_KIND_JUMP_SQUAT, true);
        }
        return;
    }
    // 空中ジャンプはできない（ジャンプの回数を使い切った状態にしておく）
    let max = WorkModule::get_int(boma, *FIGHTER_INSTANCE_WORK_ID_INT_JUMP_COUNT_MAX);
    if WorkModule::get_int(boma, *FIGHTER_INSTANCE_WORK_ID_INT_JUMP_COUNT) < max {
        WorkModule::set_int(boma, max, *FIGHTER_INSTANCE_WORK_ID_INT_JUMP_COUNT);
    }
    // 上Bのあとの「しりもち落下」は、ふつうの落下に戻す（何度でもテレポートできるように）
    if st == *FIGHTER_STATUS_KIND_FALL_SPECIAL {
        StatusModule::change_status_request_from_script(boma, *FIGHTER_STATUS_KIND_FALL, false);
    }
    let teleport = m == hash40("special_hi") || m == hash40("special_air_hi") || m == hash40("special_hi_start") || m == hash40("special_air_hi_start");
    // ふっとび状態が終わったら、ダメージに応じてしばらく飛べない
    let nofly = no_fly_status(st);
    if WAS_NOFLY[e] && !nofly {
        let dmg = DamageModule::damage(boma, 0);
        NOFLY_T[e] = ((dmg - NOFLY_FROM).max(0.0) * NOFLY_PER_PERCENT) as i32;
    }
    WAS_NOFLY[e] = nofly;
    if NOFLY_T[e] > 0 {
        NOFLY_T[e] -= 1;
        FLY_ACTIVE[e] = false;
        return;
    }
    let flying = !nofly && !teleport && !(st == *FIGHTER_STATUS_KIND_JUMP && ST_T[e] <= 12);
    if !flying {
        FLY_ACTIVE[e] = false;
        return;
    }
    // 急降下しない
    WorkModule::off_flag(boma, *FIGHTER_STATUS_WORK_ID_FLAG_RESERVE_DIVE);
    KineticModule::clear_speed_energy_id(boma, *FIGHTER_KINETIC_ENERGY_ID_GRAVITY);
    KineticModule::clear_speed_energy_id(boma, *FIGHTER_KINETIC_ENERGY_ID_CONTROL);
    let x = PostureModule::pos_x(boma);
    let y = PostureModule::pos_y(boma);
    if !FLY_ACTIVE[e] {
        FLY_ACTIVE[e] = true;
        FLY_Y[e] = y;
    }
    let mut sx = ControlModule::get_stick_x(boma);
    let mut sy = ControlModule::get_stick_y(boma);
    if sx.abs() < 0.2 {
        sx = 0.0;
    }
    if sy.abs() < 0.2 {
        sy = 0.0;
    }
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
    // 高さを保つ: 目標の高さとのずれを毎フレーム直す（重力で少しずつ落ちるのを打ち消す）
    FLY_Y[e] += dy;
    let fix = FLY_Y[e] - y;
    if dx.abs() > 0.0001 || fix.abs() > 0.0001 {
        PostureModule::add_pos(boma, &Vector3f { x: dx, y: fix, z: 0.0 });
    }
}

/// 空中で、ふだん何もしない状態か（飛んでいるだけ）
unsafe fn air_idle(boma: *mut app::BattleObjectModuleAccessor, st: i32) -> bool {
    StatusModule::situation_kind(boma) == *SITUATION_KIND_AIR
        && (st == *FIGHTER_STATUS_KIND_FALL
            || st == *FIGHTER_STATUS_KIND_FALL_AERIAL
            || st == *FIGHTER_STATUS_KIND_JUMP
            || st == *FIGHTER_STATUS_KIND_JUMP_AERIAL
            || st == *FIGHTER_STATUS_KIND_DAMAGE_FALL)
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
        // 新しい試合: 「1回倒された」を消して、試合の経過時間を数え直す
        DIED_ONCE[e] = false;
        MATCH_T[e] = 0;
    }
    if MATCH_T[e] < ONE_LIFE_GRACE {
        MATCH_T[e] += 1;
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
    let prev_m = PREV_MOTION[e];
    let new_motion = m != PREV_MOTION[e] || mf + 1.0 < PREV_FRAME[e];
    PREV_ST[e] = st;
    PREV_MOTION[e] = m;
    PREV_FRAME[e] = mf;
    ST_T[e] = if started { 0 } else { ST_T[e] + 1 };

    // 1回倒されたら終わり（試合開始の登場で元に戻す）
    if st == *FIGHTER_STATUS_KIND_ENTRY {
        DIED_ONCE[e] = false;
    }
    if st == *FIGHTER_STATUS_KIND_DEAD && MATCH_T[e] >= ONE_LIFE_GRACE {
        DIED_ONCE[e] = true;
    }
    if ONE_LIFE && DIED_ONCE[e] && st != *FIGHTER_STATUS_KIND_DEAD && st != *FIGHTER_STATUS_KIND_STANDBY {
        // 復活したら、どのステージでも場外になる遠くへ送る
        PostureModule::set_pos(boma, &Vector3f { x: 0.0, y: -2000.0, z: 0.0 });
        return;
    }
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
        FLY_ACTIVE[e] = false;
        return;
    }

    slow_move(boma, e);
    fly(boma, e, st, m);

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

    // −ボタンでモードを切りかえ（頭の上の光: モード1 = 紫、モード2 = 青）
    if minus_pressed() {
        DARK_MODE = (DARK_MODE + 1) % 2;
    }
    if DARK_MODE != MODE_SHOWN[e] {
        MODE_SHOWN[e] = DARK_MODE;
        let h = EffectModule::req(boma, Hash40::new("sys_smash_flash"), &Vector3f { x, y: y + 30.0 * SCALE, z: 0.0 }, &Vector3f { x: 0.0, y: 0.0, z: 0.0 }, 1.2, 0, -1, false, 0) as u32;
        if h != 0 {
            if DARK_MODE == 0 {
                EffectModule::set_rgb(boma, h, 0.7, 0.2, 1.0);
            } else {
                EffectModule::set_rgb(boma, h, 0.2, 0.6, 1.0);
            }
        }
    }
    let cstick = DARK_MODE == 0; // モード1 = これまでの「右スティックの技」

    // 空中攻撃: チャージ中ならダーク技（右スティックとAボタンで別の技）
    if st == *FIGHTER_STATUS_KIND_ATTACK_AIR && (started || new_motion) {
        DAIR_PENDING[e] = false;
        ROOT_PENDING[e] = false;
        if charged {
            let mut used = true;
            let mut recharge = 0;
            if m == hash40("attack_air_n") {
                if cstick {
                    dark_nair(e, x, cy);
                } else {
                    dark_nair2(e, x, cy);
                }
                recharge = DARK_CHARGE - NAIR_RECHARGE;
            } else if m == hash40("attack_air_hi") {
                if cstick {
                    dark_uair(e, x, y);
                } else {
                    dark_orbit(e);
                }
            } else if m == hash40("attack_air_f") {
                if cstick {
                    dark_fair(e, x, cy, lr);
                    recharge = DARK_CHARGE - FAIR_RECHARGE;
                } else {
                    dark_fair_wall(e, x, cy, lr);
                    recharge = DARK_CHARGE - FAIR_WALL_RECHARGE;
                }
            } else if m == hash40("attack_air_b") {
                if cstick {
                    dark_bair(e, x, cy, lr);
                    recharge = DARK_CHARGE - BAIR_RECHARGE;
                } else {
                    dark_bair_homing(e, x, cy, lr);
                    recharge = DARK_CHARGE - HOMING_RECHARGE;
                }
            } else if m == hash40("attack_air_lw") {
                if cstick {
                    // 攻撃判定が出るタイミングに合わせて撃つ（空下は遅いので）
                    DAIR_PENDING[e] = true;
                    recharge = DARK_CHARGE - DAIR_RECHARGE;
                } else {
                    // 根っこも、攻撃判定が出るタイミングに合わせる
                    ROOT_PENDING[e] = true;
                }
            } else {
                used = false;
            }
            if used {
                DARK_T[e] = recharge;
            }
        }
    }
    // 空下: いつもとても遅い。ダーク技は攻撃判定が出た瞬間に撃つ
    if st == *FIGHTER_STATUS_KIND_ATTACK_AIR && m == hash40("attack_air_lw") {
        MotionModule::set_rate(boma, DAIR_RATE);
        if DAIR_PENDING[e] || ROOT_PENDING[e] {
            // 遅くした空下の攻撃判定が、実際に出た瞬間に撃つ（出なかったときのため、フレームでも見る）
            let mut hit = false;
            for id in 0..4 {
                if AttackModule::is_attack(boma, id, false) {
                    hit = true;
                }
            }
            if hit || mf >= DAIR_FIRE_FRAME + 6.0 {
                if DAIR_PENDING[e] {
                    dark_dair(e, x, y);
                } else {
                    dark_root(e, x, y);
                }
                DAIR_PENDING[e] = false;
                ROOT_PENDING[e] = false;
            }
        }
    } else {
        DAIR_PENDING[e] = false;
        ROOT_PENDING[e] = false;
    }

    // 横B: 少しあとに、ランダムな敵の位置で爆発
    if st == *FIGHTER_STATUS_KIND_SPECIAL_S && started {
        // 連打するたびに増える（空いている枠を使う）
        for k in 0..MAX_SB {
            if SB_WAIT[e][k] <= 0 && SB_T[e][k] <= 0 {
                SB_WAIT[e][k] = SIDEB_DELAY;
                break;
            }
        }
    }

    // 上B: テレポートで消えた瞬間に、一番近い敵へ小さいシャドーボール3発
    // （テレポートする前の位置から撃つので、消える動きの間は位置を覚えておく）
    let was_start = prev_m == hash40("special_hi_start") || prev_m == hash40("special_air_hi_start");
    if was_start && m != prev_m && (m == hash40("special_hi") || m == hash40("special_air_hi")) {
        let (bx, by) = (UPB_X[e], UPB_Y[e]);
        let (tx, ty) = nearest_enemy_pos(e, bx, by).unwrap_or((bx + lr * 100.0, by));
        let a = (ty - by).atan2(tx - bx).to_degrees();
        for n in 0..UPB_BALLS {
            spawn_straight(e, bx, by, a, UPB_BALL_SPEED, UPB_BALL_SCALE, UPB_BALL_DAMAGE, 80, 1 + n * 4);
        }
    }
    if m == hash40("special_hi_start") || m == hash40("special_air_hi_start") {
        UPB_X[e] = x;
        UPB_Y[e] = cy;
    }

    // 空中で何もしていないとき: 横アピールで向きを変える。チャージ中なら、つかみ・下アピール・上アピールでダーク技
    if air_idle(boma, st) {
        if ControlModule::check_button_trigger(boma, *CONTROL_PAD_BUTTON_APPEAL_S_L) {
            PostureModule::set_lr(boma, -1.0);
            PostureModule::update_rot_y_lr(boma);
        } else if ControlModule::check_button_trigger(boma, *CONTROL_PAD_BUTTON_APPEAL_S_R) {
            PostureModule::set_lr(boma, 1.0);
            PostureModule::update_rot_y_lr(boma);
        }
        if charged {
            if ControlModule::check_button_trigger(boma, *CONTROL_PAD_BUTTON_JUMP) {
                // ジャンプボタン: スティックの向きで5種類（前・後は向いている方向で決まる）
                let sx = ControlModule::get_stick_x(boma);
                let sy = ControlModule::get_stick_y(boma);
                DARK_T[e] = 0;
                if sy.abs() >= sx.abs() && sy < -0.5 {
                    CROSS_LEFT[e] = CROSS_WAVES;
                    CROSS_T[e] = 1;
                    DARK_T[e] = DARK_CHARGE - CROSS_RECHARGE;
                } else if sy.abs() >= sx.abs() && sy > 0.5 {
                    dark_firework(e, x, y);
                } else if sx.abs() > 0.5 && sx * lr > 0.0 {
                    dark_tri(e, x, cy, lr);
                } else if sx.abs() > 0.5 {
                    dark_ring(e, x, cy);
                    DARK_T[e] = DARK_CHARGE - RING_RECHARGE;
                } else {
                    dark_spiral(e, x, cy, lr);
                    DARK_T[e] = DARK_CHARGE - SPIRAL_RECHARGE;
                }
            } else if ControlModule::check_button_trigger(boma, *CONTROL_PAD_BUTTON_CATCH) {
                dark_grab(e, x, cy, lr);
                DARK_T[e] = 0;
            } else if ControlModule::check_button_trigger(boma, *CONTROL_PAD_BUTTON_APPEAL_LW) {
                dark_rain(boma, e, x, y);
                DARK_T[e] = 0;
            } else if ControlModule::check_button_trigger(boma, *CONTROL_PAD_BUTTON_APPEAL_HI) {
                dark_wave(fighter, e);
                DARK_T[e] = 0;
            }
        }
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
            // 元の下Bは攻撃判定ではない特別な判定なので、判定が出るフレームになったら撃つ
            if mf >= DOWNB_FIRE_FRAME {
                LASER_ARMED[e] = false;
                fire_laser(fighter, e);
            }
        }
    } else {
        LASER_ARMED[e] = false;
    }
    if LASER_T[e] > 0 {
        // レーザーの連続ヒット。最後の1発でふっとばす
        let done = LASER_SHOW - LASER_T[e];
        if LASER_T[e] == 1 {
            laser_attack(fighter, e, LASER_FINISH_DAMAGE, 40, LASER_FINISH_KBG, LASER_FINISH_BKB);
        } else if done % LASER_HIT_EVERY == 0 {
            laser_attack(fighter, e, LASER_DAMAGE, 0, 10, 20);
        }
        LASER_T[e] -= 1;
        if LASER_T[e] == 0 && LASER_EFF[e] != 0 {
            EffectModule::kill(boma, LASER_EFF[e], false, false);
            LASER_EFF[e] = 0;
        }
    }

    // 空中回避: 出した瞬間に、左右の位置を反転（x → -x）。空中回避はすぐまた使える
    if st == *FIGHTER_STATUS_KIND_ESCAPE_AIR && started && !ControlModule::check_button_on(boma, *CONTROL_PAD_BUTTON_CATCH) {
        let px = PostureModule::pos_x(boma);
        PostureModule::set_pos(boma, &Vector3f { x: -px, y: PostureModule::pos_y(boma), z: 0.0 });
        FLY_ACTIVE[e] = false;
        flash(boma, -px, y + 10.0 * SCALE, 0.8, true);
    }
    WorkModule::off_flag(boma, *FIGHTER_INSTANCE_WORK_ID_FLAG_DISABLE_ESCAPE_AIR);

    if SE_CD[e] > 0 {
        SE_CD[e] -= 1;
    }
    update_cross(boma, e);
    update_wave(fighter, e);
    update_sideb(fighter, e);
    update_balls(fighter, e);
}

/// NB: Trevenant のシャドーボールを長持ちさせる（ときどき残り時間を1フレーム戻す）
unsafe extern "C" fn shadowball_frame(weapon: &mut L2CWeaponCommon) {
    let wb = weapon.module_accessor;
    let owner_id = WorkModule::get_int(wb, *WEAPON_INSTANCE_WORK_ID_INT_LINK_OWNER) as u32;
    if !sv_battle_object::is_active(owner_id) || weapon.battle_object.is_null() {
        return;
    }
    let owner = sv_battle_object::module_accessor(owner_id);
    if owner.is_null() || WorkModule::get_int(owner, *FIGHTER_INSTANCE_WORK_ID_INT_COLOR) != TREVENANT_COLOR {
        return;
    }
    let slot = ((*weapon.battle_object).battle_object_id % 64) as usize;
    NB_TICK[slot] = NB_TICK[slot].wrapping_add(1);
    if NB_TICK[slot] % NB_LIFE_MUL_EVERY as u32 == 0 {
        let life = WorkModule::get_int(wb, *WEAPON_INSTANCE_WORK_ID_INT_LIFE);
        if life > 0 {
            WorkModule::set_int(wb, life + 1, *WEAPON_INSTANCE_WORK_ID_INT_LIFE);
        }
    }
}

#[skyline::main(name = "trevenant")]
pub fn main() {
    Agent::new("mewtwo")
        .on_line(Main, mewtwo_frame)
        .install();
    Agent::new("mewtwo_shadowball")
        .on_line(Main, shadowball_frame)
        .install();
}
