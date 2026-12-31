#![feature(proc_macro_hygiene)]
#![allow(non_snake_case, static_mut_refs)]

// 忍術ゲッコウガ（その1: 基本の仕組み ＋ 作りやすい技）
//   ゲッコウガの4番目のカラー（内部の値 3）にだけ効果がつく。
//
//   いつも: 敵から受けるダメージが 2倍。
//
//   忍術: 下アピールを 60フレーム、妨害されずに続けるとチャージ（電撃と光のエフェクト）。
//     チャージ中に、もう一度下アピールを 60フレーム続けると、残り時間が 30秒に戻る。
//     忍術の技を1回使うか、30秒たつと解除。解除中は、全部の技が普通。
//
//   忍術の技（その1で作ったもの）:
//     横強    : 当てた敵が電撃に包まれ、40フレームに1回、電気のダメージと少しのしびれ（しばらく続く）
//     DA      : 4倍の速さで敵を貫いて突っ込み、通った跡が次々に爆発する
//     前空中  : 当てた敵に呪いをかけ、10秒後に、敵の位置で強烈な斬撃（シールドは必ず割れる。回避でかわせる）
//     横スマ  : 近くに敵がいると、放つ瞬間に敵の目の前へ瞬間移動（シールドや回避ではかわせる）
//     下スマ  : 自分を中心に、白い氷の爆発（凍らせる）
//     上B     : 出してすぐ左スティックを下に倒すと、10秒間姿が見えなくなる（倒さなければふつうの上B）
//     下投げ  : 当てた敵に呪いをかけ、20フレームごとに、向きを反対にして混乱させる
//     横B     : 当たると、同じ攻撃が何回も繰り返される（最後の1回で吹っ飛ばす）
//     空中後ろ: 当たると、数フレームごとに止まりながら連撃
//     つかみ  : 範囲がとても広い（つかんでも忍術は使わない）
//   手裏剣の技（その2）:
//     弱      : 最小溜めの手裏剣を、どんどん前へ
//     上強    : 中くらいの手裏剣5枚が少し浮かんでから、敵を狙って飛ぶ
//     空中N   : 最大溜めの手裏剣8枚を、45度ずつ全方向へ
//     空中上  : 弱い手裏剣を、真下へたくさん
//     B       : 溜め途中は、当たった敵が長い毒になる / 最大溜めは、少し飛んで止まり、敵を吸い込み、触れると連続ヒット
//     後ろ投げ: 最小溜めの手裏剣4枚が、投げた敵を追いかける
//     上投げ  : 最大溜めの手裏剣が敵を追いかけ、連続ヒットして高く打ち上げる
//   その3:
//     横スマ  : 攻撃力 2倍
//     上スマ  : 水の玉を9個ばらまく
//     下B     : 回復の音を鳴らしながら 25% 回復
//     下空中  : 1フレームごとに横へずれて分身に見せ、横に広い攻撃判定で連続ヒット
//     下強    : 一番近い敵を真上に打ち上げ、2秒間操作できなくする
//     前投げ  : 少し待ってから、投げた敵を泡で包んで止める（追撃のチャンス）
//     上アピール: 丸太を4本、敵の上から落とす
//     横アピール: 火遁の術（地面を滑る赤い光。敵が触れるか、もう一度横アピールで火柱。止まったら地雷として残る）
//     回避    : 忍術がたまっている間は、速く動いて後隙なし（忍術は使わない）
//     下回避  : みがわり人形を出す（自動で敵を追いかけて攻撃。60秒か、3回殴られると消える）
//     横強    : 最大溜めの手裏剣が行って戻ってくる（ずっと当たり、戻るとき敵を引き寄せて目の前へ）
//     空中ジャンプ: 4回まで（回数ごとに弱くなる）
//     ジャストシールド: 弱い手裏剣を投げ返す（シールドを出してすぐに受けた攻撃も、成功扱い）
//     壁張りつき中に A: 前・斜め上・斜め下へ手裏剣
//     弱3段目 : 大きい手裏剣2枚が、出た場所を中心に逆向きに回りながら広がる（地面も突き抜ける）
//     その場の空中回避中に A: 縛りの術（一番近い敵と光の鎖でつながり、5秒間ゆっくり引き寄せる）
//     下スマ  : 下スマ本来の攻撃をなくして、氷の爆発だけにした（確実に凍らせる）
//   空上・空後・空N・横B・空前・壁の手裏剣は、当たったときだけ忍術を使う（外れたら1秒、忍術の技が出せない）
//   忍術を使った（なくなった）瞬間、0.5秒ほど体が青く光る
//   忍術はストック制: 下アピールでためるたびに1つ（最大3つ）。時間では消えない。頭の上の光で数がわかる
//   敵から受けるダメージ: ストック 0 で1.8倍、1 で2倍、2 で2.3倍、3 で2.7倍
//   忍術がたまった瞬間、0.5秒ほど体が青く光る

use smash::app::{self, lua_bind::*, sv_battle_object, utility};
use smash::hash40;
use smash::lib::lua_const::*;
use smash::lua2cpp::{L2CFighterCommon, L2CWeaponCommon};
use smash::phx::{Hash40, Vector2f, Vector3f, Vector4f};
use smash_script::*;
use smashline::*;

// ===== 調整用の数字 =====
/// 効果をつけるカラーの番号（0から数える。4番目のカラー = 3）
const NINJA_COLOR: i32 = 3;
/// 敵から受けるダメージの倍率
const DAMAGE_TAKEN_MUL: f32 = 2.0;
/// 忍術のチャージに必要な、下アピールのフレーム数
const CHARGE_FRAMES: f32 = 60.0;
/// 忍術が続く時間（フレーム。1800 = 30秒）
/// 忍術のストック（下アピールでためるたびに1つ増える。最大3つ。時間では消えない）
const MAX_STOCK: i32 = 3;
/// 敵から受けるダメージの倍率（ストック 0・1・2・3 のとき）
const DAMAGE_MUL_BY_STOCK: [f32; 4] = [1.8, 2.0, 2.3, 2.7];
/// チャージ中に、電撃のエフェクトを出す間隔（フレーム）

/// 横強: 電撃のダメージの間隔・回数・ダメージ
const SHOCK_INTERVAL: i32 = 40;
const SHOCK_COUNT: i32 = 8;
const SHOCK_DAMAGE: f32 = 2.0;

/// DA: 速さの倍率、爆発を残す間隔、爆発までの時間、爆発のダメージ・大きさ
const DASH_SPEED_MUL: f32 = 4.0;
const DASH_BOMB_EVERY: i32 = 4;
const DASH_BOMB_DELAY: i32 = 60; // 通ってから約1秒で爆発（見てから避けられる）
const DASH_BOMB_DAMAGE: f32 = 12.0;
const DASH_BOMB_SIZE: f32 = 17.0;
const DASH_BOMB_HITLAG: f32 = 1.2; // ヒットストップの長さ（倍率）

/// 前空中: 斬撃までの時間・ダメージ・大きさ・シールドへのダメージ（大きいほど割れやすい）
const CURSE_SLASH_DELAY: i32 = 600;
const CURSE_SLASH_DAMAGE: f32 = 22.0;
const CURSE_SLASH_SIZE: f32 = 14.0;
const CURSE_SLASH_SHIELD: i32 = 200;
/// 斬撃の何フレーム前に、ピカッと光るか
const CURSE_FLASH_BEFORE: i32 = 15;

/// 横スマ: 瞬間移動する敵を探す距離、敵の手前のどこに出るか
const FSMASH_FIND_RANGE: f32 = 160.0;
/// 瞬間移動したあと、向きを固定しておくフレーム
const FSMASH_LR_LOCK: i32 = 6;
const FSMASH_OFFSET: f32 = 14.0;

/// 横B: 当たると、同じ攻撃が何回も繰り返される
const SIDEB_REPEAT_COUNT: i32 = 8;
const SIDEB_REPEAT_EVERY: i32 = 6;
const SIDEB_REPEAT_DAMAGE: f32 = 3.0;

/// 空中後ろ: 当たると、数フレームごとに止まりながら連撃
const BAIR_REPEAT_COUNT: i32 = 10;
const BAIR_REPEAT_EVERY: i32 = 4;
const BAIR_REPEAT_DAMAGE: f32 = 1.5;

/// つかみ: 忍術中は範囲がとても広い（忍術は使わない）
const GRAB_SIZE: f32 = 9.0;
const GRAB_REACH: f32 = 45.0;

/// 横スマ: 攻撃力の倍率
const FSMASH_POWER_MUL: f32 = 2.0;

/// 上スマ: 水の玉の数・出す間隔、飛び方
const USMASH_BALLS: i32 = 12; // うち半分はばらまき、半分は一番近い敵の方へ
const USMASH_BALL_GAP: i32 = 2;
const USMASH_SPREAD_X: f32 = 0.35;
const USMASH_SPREAD_RAND: f32 = 0.15;
const USMASH_SPEED_Y_MIN: f32 = 2.6;
const USMASH_SPEED_Y_MAX: f32 = 3.4;
const USMASH_HEIGHT: f32 = 16.0;
const WBALL_COUNT: usize = 16;
const WBALL_GRAVITY: f32 = 0.09;
const WBALL_BOUNCE: f32 = 0.75;
const WBALL_LIFE: i32 = 300;
const WBALL_HIT_RADIUS: f32 = 12.0;
const WBALL_DAMAGE: f32 = 3.0;
const WBALL_BURST_SIZE: f32 = 7.0;

/// 下強: 一番近い敵を真上に打ち上げ、しばらく操作できなくする
const DTILT_FIRE_FRAME: i32 = 6; // 下強を出してから何フレーム目に打ち上げるか
const DTILT_DAMAGE: f32 = 8.0;
const DTILT_LOCK_FRAMES: i32 = 120; // 操作できない時間（2秒）

/// 下スマ: 溜めを離してから、氷の爆発が出るまでのフレーム
const DSMASH_ICE_DELAY: i32 = 15;

/// 前投げ: 投げ始めてから泡で止めるまでのフレーム、止めておく時間
const FTHROW_BUBBLE_WAIT: i32 = 60;
const BUBBLE_FRAMES: i32 = 100;
/// 泡の見た目に使うエフェクトの名前の候補（ゲームにない名前は出ないだけ）
const BUBBLE_EFFECTS: [&str; 3] = ["sys_shield", "gekkouga_attack_air_n", "sys_hit_aqua"];
const BUBBLE_SCALE: f32 = 2.2;

/// 空中N の手裏剣が、敵に触れたときに与えるダメージ
const NAIR_TOUCH_DAMAGE: f32 = 7.0;

/// 下B: 使ってから回復するまでのフレーム
const HEAL_DELAY: i32 = 15;
/// 回避: 忍術がたまっているときの、回避の速さと、行動できるようになるモーションのフレーム
const DODGE_RATE: f32 = 1.6;
const DODGE_CANCEL_SPOT: f32 = 18.0; // その場回避
const DODGE_CANCEL_ROLL: f32 = 16.0; // 前後の回避
const DODGE_CANCEL_AIR: f32 = 30.0; // 空中回避
/// 忍術がたまった瞬間、体が青く光る時間
const CHARGE_TINT_FRAMES: i32 = 30;
/// DA の爆発を置く間隔（距離）
const DASH_BOMB_SPACING: f32 = 28.0; // 半分の数に
/// DA の爆発: 置いた順に、この間隔で1つずつ爆発する（0.5秒）
const DASH_BOMB_CHAIN: i32 = 12; // 0.2秒
/// 下強: 打ち上げた敵の動きの遅さ（2 = 0.5倍速）
const DTILT_SLOW: u8 = 2;
/// 弱の手裏剣のダメージの倍率（最小溜め 3% → 約 1%）
const JAB_POWER_MUL: f32 = 0.34;
/// 空中N: 手裏剣を放つフレーム
const NAIR_FIRE_FRAME: i32 = 8;
/// 上スマ: 一番近い敵へ向かう玉の、ばらつき
const USMASH_AIM_RAND: f32 = 0.35;
/// 上強: 敵の中心から、こちら側へずらして狙う距離
const UTILT_AIM_BEFORE: f32 = 14.0;
/// 上アピール: 丸太の数・落とす間隔・高さ・ダメージ
const LOG_COUNT: i32 = 4;
const LOG_GAP: i32 = 8;
const DROP_HEIGHT: f32 = 70.0;
const LOG_DAMAGE: f32 = 10.0;
const LOG_SPIN: f32 = 15.0; // 丸太の回る速さ（度/フレーム）
/// 横アピール: 爆弾のダメージ・爆発の大きさ
const YLBOMB_DAMAGE: f32 = 12.0;
const YLBOMB_SIZE: f32 = 14.0;
/// 落ちてくる手裏剣の傾きが逆に見えたら -1.0 にする
const SH_ROT_SIGN: f32 = 1.0;
/// 前投げ: 投げた敵が手から離れてから、泡で止めるまでのフレーム
const FTHROW_AFTER_RELEASE: i32 = 6;

/// 忍術の下回避: みがわり人形（自動で動く）
const DOLL_LIFE: i32 = 3600; // 60秒
const DOLL_HP: i32 = 3; // 3回殴られると消える
const DOLL_SPEED: f32 = 0.6; // 地面を滑る速さ
const DOLL_SPIN: f32 = 18.0; // ふだんの回る速さ（度/フレーム）
const DOLL_DASH_SPEED: f32 = 3.0;
const DOLL_DAMAGE: f32 = 3.0;
const DOLL_JUMP: f32 = 3.2; // 跳ねるときの上向きの速さ
const DOLL_GRAVITY: f32 = 0.2;
const DOLL_WINDUP_FRAMES: i32 = 50; // 突撃する前に回る時間
const DOLL_LIFT: f32 = 4.0; // 地面からどれだけ浮かせて置くか（埋まって見えないように）
const DOLL_FLIP_EVERY: i32 = 3; // 何フレームごとに向きを反対にして、回っているように見せるか
const DOLL_HURT_SPEED: f32 = 1.0; // 人形がこの速さ以上で横に動いていたら、殴られたとみなす

/// 横アピール: 火遁の術
const FIRE_DELAY: i32 = 20; // 横アピールしてから光が出るまで
const FIRE_SPEED: f32 = 2.0; // 光が地面を滑る速さ
const FIRE_TRAVEL: i32 = 90; // 滑る時間（そのあとは地雷として残る）
const FIRE_MINE_LIFE: i32 = 600; // 地雷として残る時間（10秒）
const FIRE_LINE_HEIGHT: f32 = 70.0; // 光から上へ伸びる、見えない線の高さ
const FIRE_LINE_HALF: f32 = 6.0; // 線の太さ（半分）
const FIRE_FLASH_WAIT: i32 = 15; // ピカッと光ってから火柱が出るまで
const FIRE_FIRST_DAMAGE: f32 = 18.0;
const FIRE_MULTI_COUNT: i32 = 12; // 火柱の連続ヒット（2倍の長さ）
const FIRE_MULTI_EVERY: i32 = 4;
const FIRE_MULTI_DAMAGE: f32 = 2.0;
const FIRE_FINAL_DAMAGE: f32 = 4.0;
const FIRE_PILLAR_SIZE: f32 = 16.0;
const FIRE_PULL_RANGE: f32 = 45.0; // 火柱が吸い込む範囲
const FIRE_PULL_POWER: f32 = 1.2;

/// 外れやすい技: 外れたら忍術を使わない。外れたあと、次に忍術の技が出せるまでのフレーム
const MISS_COOLDOWN: i32 = 60;
/// 空中ジャンプ: 忍術がたまっていると4回まで。回数ごとの飛ぶ力
const AIR_JUMP_POWER: [f32; 4] = [1.0, 0.7, 0.45, 0.15];
/// ジャストシールド: 忍術がたまっていると、シールドを出してからこのフレーム以内に受けた攻撃も、ジャストシールド扱いにする
const PARRY_EASY_FRAMES: i32 = 12;
/// 横強: ブーメラン手裏剣（行く時間・戻る速さ・引き寄せる範囲）
const BOOMER_OUT: i32 = 28;
const BOOMER_SPEED: f32 = 4.5;
const BOOMER_BACK_SPEED: f32 = 4.5;
const BOOMER_DRAG_RANGE: f32 = 18.0;
const BOOMER_DAMAGE: f32 = 3.0;
/// 上投げ: 大きい手裏剣の吸い込み（範囲・強さ）
const UTHROW_PULL_RANGE: f32 = 30.0;
const UTHROW_PULL_POWER: f32 = 0.8;
/// 下強: 切りふだの板（畳）を出してみる（ゲームが落ちたら false にする）
const BOARD_TRY: bool = false;
/// 下強: 打ち上げた敵の落ちる速さの倍率
const DTILT_FALL_MUL: f32 = 0.5;
/// みがわり人形: 回って見せるために、左右反転も使うか（体の骨を回す方法が効かなかったら true にする）
const DOLL_USE_FLIP: bool = false;

/// 弱3段目: 螺旋の大手裏剣（広がり切るまでの時間・最大の半径・回る速さ・ダメージ）
const SPIRAL_FRAMES: i32 = 270; // 広がり方をゆっくりにして、範囲内をくまなく切る
const SPIRAL_RADIUS: f32 = 140.0;
const SPIRAL_SPEED: f32 = 9.0; // 中心近くでの回る速さの上限（度/フレーム）
const SPIRAL_LINEAR_SPEED: f32 = 4.0; // 外側でも、この速さ以上では動かない（外側の敵にも当たるように）
const SPIRAL_DAMAGE: f32 = 1.5;
const SPIRAL_SIZE: f32 = 20.0; // 攻撃判定の大きさ
/// 縛りの術（その場の空中回避）: 続く時間・ゆっくり引き寄せる強さ・離れられる距離
const CHAIN_FRAMES: i32 = 300; // 5秒
const CHAIN_PULL: f32 = 0.4; // ふだんの引き寄せる強さ
const CHAIN_FAR_MUL: f32 = 0.2; // 離れすぎたときの、引き戻す強さ（離れた距離 × この値）
const CHAIN_PULL_NEAR: f32 = 1.0; // 近いときの強さ（距離4で最大）
const CHAIN_NEAR_FROM: f32 = 80.0; // この距離から近づくほど強くなる
const CHAIN_MAX_DIST: f32 = 60.0;

/// 下B: 回復する量
const HEAL_TOTAL: f32 = 25.0;
/// 回復の音の名前の候補
const HEAL_SOUNDS: [&str; 5] = ["se_item_food_eat", "se_common_heal", "se_item_heal", "se_common_lifeup", "se_item_tabemono_eat"];

/// 下空中: 分身に見せるための横のずれ（1フレームごとに順番に）、連続ヒット
const DAIR_OFFSETS: [f32; 5] = [0.0, 12.0, -12.0, 24.0, -24.0];
const DAIR_HIT_START: i32 = 6;
const DAIR_HIT_EVERY: i32 = 2;
const DAIR_HIT_DAMAGE: f32 = 2.5;
const DAIR_HIT_HALF_WIDTH: f32 = 16.0;
const DAIR_HIT_SIZE: f32 = 6.0;

/// 下スマ: 氷の爆発の大きさ・ダメージ
const ICE_BLAST_SIZE: f32 = 34.0;
const ICE_BLAST_DAMAGE: f32 = 15.0;

/// 上B: 姿が見えなくなる時間（フレーム。600 = 10秒）
const INVISIBLE_FRAMES: i32 = 600;
/// 上B: 出してから、このフレーム以内に左スティックを下に倒すと透明になる
const UPB_DOWN_WINDOW: i32 = 10;

/// 下投げ: 混乱させる間隔・回数
const CONFUSE_INTERVAL: i32 = 20;
const CONFUSE_COUNT: i32 = 15;

/// 離れた場所に攻撃判定を出すときの番号（0〜7 しか使えない。ゲッコウガ本人の技と重なりにくい大きめの番号）
const REMOTE_ATTACK_IDS: [u64; 2] = [6, 7];
// ========================

extern "C" {
    #[link_name = "\u{1}_ZN3lib9SingletonIN3app14FighterManagerEE9instance_E"]
    static FIGHTER_MANAGER: *mut app::FighterManager;
    #[link_name = "\u{1}_ZN3lib9SingletonIN3app11ItemManagerEE9instance_E"]
    static ITEM_MANAGER: *mut app::ItemManager;
}

// ゲッコウガ（プレイヤー番号ごと）
static mut NINJUTSU_T: [i32; 8] = [0; 8]; // 忍術の残りフレーム（0 = 解除）
static mut CHARGE_DONE: [bool; 8] = [false; 8]; // この下アピールで、もうチャージしたか
static mut MOVE_STATUS: [i32; 8] = [-1; 8]; // 忍術を使っている技の状態（-1 = なし）
static mut MOVE_KIND: [i32; 8] = [0; 8]; // 忍術を使っている技の種類
static mut MOVE_HIT: [bool; 8] = [false; 8]; // その技が、もう当たったか
static mut MOVE_T: [i32; 8] = [0; 8]; // その技を始めてからのフレーム数
static mut INVIS_T: [i32; 8] = [0; 8]; // 姿が見えない残りフレーム
static mut UPB_WATCH: [i32; 8] = [0; 8]; // 上Bの「すぐ下」入力を見張る残りフレーム
static mut DASH_PREV_X: [f32; 8] = [0.0; 8];
static mut DASH_ADDED: [f32; 8] = [0.0; 8];
static mut JOSTLE_OFF: [bool; 8] = [false; 8]; // DA 中、敵を押さずにすり抜けているか
static mut FS_LR: [f32; 8] = [1.0; 8]; // 横スマで向く方向
static mut FS_LOCK: [i32; 8] = [0; 8]; // 横スマの向きを固定する残りフレーム
static mut CURSOR_SAVED: [(bool, bool); 8] = [(true, true); 8]; // 透明になる前の、名前表示の状態
static mut REMOTE_NEXT: [usize; 8] = [0; 8]; // 次に使う、離れた場所の攻撃判定の番号
static mut REMOTE_CLEAR: [[i32; 2]; 8] = [[0; 2]; 8]; // 離れた場所の攻撃判定を消すまでのフレーム

// 忍術の技の種類
const M_FTILT: i32 = 1;
const M_DASH: i32 = 2;
const M_FAIR: i32 = 3;
const M_FSMASH: i32 = 4;
const M_DSMASH: i32 = 5;
const M_DTHROW: i32 = 6;
const M_SIDEB: i32 = 7;
const M_BAIR: i32 = 8;
const M_JAB: i32 = 9;
const M_UTILT: i32 = 10;
const M_NAIR: i32 = 11;
const M_UAIR: i32 = 12;
const M_BTHROW: i32 = 13;
const M_UTHROW: i32 = 14;
const M_NB: i32 = 15;
const M_USMASH: i32 = 16;
const M_DOWNB: i32 = 17;
const M_DAIR: i32 = 18;
const M_DTILT: i32 = 19;
const M_FTHROW: i32 = 20;
const M_UTAUNT: i32 = 21;
const M_STAUNT: i32 = 22;
const M_SPOTDODGE: i32 = 23;
const M_JAB3: i32 = 25;
const M_CHAIN: i32 = 26;
static mut CHAIN_T: [i32; 8] = [0; 8];
static mut CHAIN_TGT: [i32; 8] = [-1; 8];
const M_WALL: i32 = 24;
static mut STOCK_SHOW: [i32; 8] = [0; 8]; // ストックの数を見せる残りフレーム
const STOCK_LIGHT_HEIGHT: f32 = 24.0; // ストックの光を出す高さ // 壁張りつき中の手裏剣（忍術の技の状態はない。当たったら忍術を使う判定だけに使う）
static mut PEND_T: [i32; 8] = [0; 8]; // 当たったら忍術を使う技: 当たるのを待つ残りフレーム
static mut PEND_KIND: [i32; 8] = [0; 8];
static mut NINJ_CD: [i32; 8] = [0; 8]; // 外れたあと、忍術の技が出せない残りフレーム
static mut PREV_ST: [i32; 8] = [-1; 8];
static mut AIR_JUMPS: [i32; 8] = [0; 8];
static mut LAST_JC: [i32; 8] = [0; 8];
static mut GUARD_T: [i32; 8] = [0; 8];
static mut PARRY_DONE: [bool; 8] = [false; 8];
static mut LOCK_LASTY: [f32; 8] = [0.0; 8];
static mut BOARD_ID: [u32; 8] = [0; 8];
static mut BOARD_PARENT: [u32; 8] = [0; 8];
static mut BOARD_T: [i32; 8] = [0; 8];
// 火遁の術の状態
const FIRE_NONE: i32 = 0;
const FIRE_WAIT: i32 = 1; // 光が出るのを待っている
const FIRE_MOVE: i32 = 2; // 光が地面を滑っている
const FIRE_MINE: i32 = 3; // 地雷として残っている
const FIRE_FLASH: i32 = 4; // ピカッと光って、火柱を待っている
const FIRE_PILLAR: i32 = 5; // 火柱
static mut FIRE_STATE: [i32; 8] = [0; 8];
static mut FIRE_T: [i32; 8] = [0; 8];
static mut FIRE_X: [f32; 8] = [0.0; 8];
static mut FIRE_Y: [f32; 8] = [0.0; 8];
static mut FIRE_DIR: [f32; 8] = [1.0; 8];
static mut FIRE_HITS: [i32; 8] = [0; 8];

// みがわり人形（ゲッコウガごとに1体）
const DOLL_CHASE: i32 = 0;
const DOLL_WINDUP: i32 = 1;
const DOLL_DASH: i32 = 2;
const DOLL_HURT: i32 = 3;
static mut DOLL_ID: [u32; 8] = [0; 8];
static mut DOLL_AGE: [i32; 8] = [0; 8];
static mut DOLL_HPV: [i32; 8] = [0; 8];
static mut DOLL_MODE: [i32; 8] = [0; 8];
static mut DOLL_T: [i32; 8] = [0; 8];
static mut DOLL_DIR: [f32; 8] = [1.0; 8];
static mut DOLL_VY: [f32; 8] = [0.0; 8];
static mut DOLL_AIR: [bool; 8] = [false; 8];
static mut DOLL_ROT: [f32; 8] = [0.0; 8];
static mut DOLL_SETX: [f32; 8] = [0.0; 8]; // 前のフレームに置いた位置（殴られて動いたか調べる）
static mut HEAL_WAIT: [i32; 8] = [0; 8];
static mut TINT_T: [i32; 8] = [0; 8];
static mut TINT_RED: [bool; 8] = [false; 8];
static mut DASH_DIST: [f32; 8] = [0.0; 8];
static mut DASH_BOMB_N: [i32; 8] = [0; 8]; // この DA で置いた爆発の数
static mut FTHROW_RELEASED: [bool; 8] = [false; 8];
static mut LOG_LEFT: [i32; 8] = [0; 8];
static mut LOG_T: [i32; 8] = [0; 8];
static mut YLB_T: [i32; 8] = [0; 8];
// 落ちてくるアイテム（丸太・爆弾）
const MAX_FI: usize = 8;
const FI_LOG: i32 = 1;
const FI_BOMB: i32 = 2;
static mut FI_ID: [[u32; MAX_FI]; 8] = [[0; MAX_FI]; 8];
static mut FI_KIND: [[i32; MAX_FI]; 8] = [[0; MAX_FI]; 8];
static mut FI_AGE: [[i32; MAX_FI]; 8] = [[0; MAX_FI]; 8];
static mut FI_LASTY: [[f32; MAX_FI]; 8] = [[0.0; MAX_FI]; 8];
static mut FI_STILL: [[i32; MAX_FI]; 8] = [[0; MAX_FI]; 8];
static mut DSM_T: [i32; 8] = [0; 8]; // 下スマを放ってからのフレーム
static mut BTHROW_TGT: [i32; 8] = [-1; 8]; // 後ろ投げで投げた敵
static mut FTHROW_TGT: [i32; 8] = [-1; 8]; // 前投げで投げた敵
static mut FTHROW_WAIT: [i32; 8] = [0; 8];
// 泡（[敵のプレイヤー番号]）
static mut BUB_LEFT: [i32; 8] = [0; 8];
static mut BUB_POS: [(f32, f32); 8] = [(0.0, 0.0); 8];
static mut BUB_BY: [usize; 8] = [0; 8];
static mut BUB_EFF: [[u32; 3]; 8] = [[0; 3]; 8];
// 下強で打ち上げた敵（[敵のプレイヤー番号]）
static mut LOCK_LEFT: [i32; 8] = [0; 8]; // 操作できない残りフレーム
static mut LOCK_WAIT: [i32; 8] = [0; 8]; // 当たったか確かめるまでの残りフレーム
static mut LOCK_DMG: [f32; 8] = [0.0; 8]; // 打ち上げる前の %
static mut LOCK_BY: [usize; 8] = [0; 8];

// 上スマの水の玉
static mut WB_ON: [[bool; WBALL_COUNT]; 8] = [[false; WBALL_COUNT]; 8];
static mut WB_X: [[f32; WBALL_COUNT]; 8] = [[0.0; WBALL_COUNT]; 8];
static mut WB_Y: [[f32; WBALL_COUNT]; 8] = [[0.0; WBALL_COUNT]; 8];
static mut WB_VX: [[f32; WBALL_COUNT]; 8] = [[0.0; WBALL_COUNT]; 8];
static mut WB_VY: [[f32; WBALL_COUNT]; 8] = [[0.0; WBALL_COUNT]; 8];
static mut WB_AGE: [[i32; WBALL_COUNT]; 8] = [[0; WBALL_COUNT]; 8];
static mut USMASH_LEFT: [i32; 8] = [0; 8];
static mut USMASH_T: [i32; 8] = [0; 8];
static mut RAND_STATE: u32 = 97531;
// 下空中の分身
static mut DAIR_OFF: [f32; 8] = [0.0; 8]; // 今ずらしている量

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
static mut REPEAT_LEFT: [i32; 8] = [0; 8]; // 横B・空中後ろの連続ヒット: 残り回数
static mut REPEAT_T: [i32; 8] = [0; 8];
static mut REPEAT_BY: [usize; 8] = [0; 8];
static mut REPEAT_KIND: [i32; 8] = [0; 8]; // M_SIDEB か M_BAIR
static mut REPEAT_PIN: [(f32, f32); 8] = [(0.0, 0.0); 8]; // 連続ヒットの間、敵を止めておく位置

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

/// effect_at と同じ。あとで止めたり消したりできるように、番号を返す
unsafe fn effect_at_h(boma: *mut app::BattleObjectModuleAccessor, name: &str, x: f32, y: f32, scale: f32) -> u32 {
    let pos = Vector3f { x, y, z: 0.0 };
    let rot = Vector3f { x: 0.0, y: 0.0, z: 0.0 };
    EffectModule::req(boma, Hash40::new(name), &pos, &rot, scale, 0, -1, false, 0) as u32
}

/// このフレームの間、ジャンプ・攻撃・回避・必殺ワザ・崖つかまりなど、自分からの行動を全部できなくする
unsafe fn lock_actions(t: *mut app::BattleObjectModuleAccessor) {
    let groups = [
        *FIGHTER_STATUS_TRANSITION_GROUP_CHK_AIR_ATTACK,
        *FIGHTER_STATUS_TRANSITION_GROUP_CHK_AIR_CLIFF,
        *FIGHTER_STATUS_TRANSITION_GROUP_CHK_AIR_ESCAPE,
        *FIGHTER_STATUS_TRANSITION_GROUP_CHK_AIR_ITEM_THROW,
        *FIGHTER_STATUS_TRANSITION_GROUP_CHK_AIR_JUMP_AERIAL,
        *FIGHTER_STATUS_TRANSITION_GROUP_CHK_AIR_LASSO,
        *FIGHTER_STATUS_TRANSITION_GROUP_CHK_AIR_SPECIAL,
        *FIGHTER_STATUS_TRANSITION_GROUP_CHK_AIR_TREAD_JUMP,
        *FIGHTER_STATUS_TRANSITION_GROUP_CHK_AIR_WALL_JUMP,
        *FIGHTER_STATUS_TRANSITION_GROUP_CHK_GROUND,
        *FIGHTER_STATUS_TRANSITION_GROUP_CHK_GROUND_ATTACK,
        *FIGHTER_STATUS_TRANSITION_GROUP_CHK_GROUND_CATCH,
        *FIGHTER_STATUS_TRANSITION_GROUP_CHK_GROUND_ESCAPE,
        *FIGHTER_STATUS_TRANSITION_GROUP_CHK_GROUND_GUARD,
        *FIGHTER_STATUS_TRANSITION_GROUP_CHK_GROUND_ITEM,
        *FIGHTER_STATUS_TRANSITION_GROUP_CHK_GROUND_JUMP,
        *FIGHTER_STATUS_TRANSITION_GROUP_CHK_GROUND_SPECIAL,
    ];
    for g in groups.iter() {
        WorkModule::unable_transition_term_group(t, *g);
    }
    ControlModule::clear_command(t, true);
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
    remote_attack_full(fighter, e, x, y, damage, angle, kbg, bkb, size, shield_damage, attr, sound, 0.5, 0.0);
}

/// remote_attack と同じ。hitlag = ヒットストップの長さの倍率（大きいほど長く止まる）
unsafe fn remote_attack_hitlag(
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
    hitlag: f32,
) {
    remote_attack_full(fighter, e, x, y, damage, angle, kbg, bkb, size, shield_damage, attr, sound, hitlag, 0.0);
}

/// いちばん細かく決められる版。half_w > 0 なら、横に half_w ずつ伸ばした細長い攻撃判定になる
unsafe fn remote_attack_full(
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
    hitlag: f32,
    half_w: f32,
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
        (x - half_w - px) * lr,
        if half_w > 0.0 { Some(0.0) } else { None },
        if half_w > 0.0 { Some(y - py) } else { None },
        if half_w > 0.0 { Some((x + half_w - px) * lr) } else { None },
        hitlag,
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
/// 外れやすい技（当たったときだけ忍術を使う）
fn is_pending_kind(kind: i32) -> bool {
    kind == M_UAIR || kind == M_BAIR || kind == M_NAIR || kind == M_SIDEB || kind == M_FAIR || kind == M_WALL
}

/// 忍術のストックを1つ使う
unsafe fn use_stock(boma: *mut app::BattleObjectModuleAccessor, e: usize) {
    if NINJUTSU_T[e] > 0 {
        NINJUTSU_T[e] -= 1;
    }
    ninjutsu_spent(boma, e);
}

/// 忍術を使った（なくなった）合図: 0.5秒ほど体が青く光る
unsafe fn ninjutsu_spent(boma: *mut app::BattleObjectModuleAccessor, e: usize) {
    TINT_T[e] = CHARGE_TINT_FRAMES;
    TINT_RED[e] = NINJUTSU_T[e] <= 0; // 0になったときは赤く光る
    effect_on_body(boma, "sys_smash_flash", 0.8);
    // 残りのストックの数も、頭の上でキラッと見せる
    STOCK_SHOW[e] = 9;
}

unsafe fn use_ninjutsu(boma: *mut app::BattleObjectModuleAccessor, e: usize, st: i32, kind: i32) {
    if is_pending_kind(kind) {
        // 当たるまで忍術は残しておく（当たったら使う）
        PEND_T[e] = 150;
        PEND_KIND[e] = kind;
    } else {
        use_stock(boma, e);
    }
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
    } else if st == *FIGHTER_STATUS_KIND_SPECIAL_S {
        M_SIDEB
    } else if st == *FIGHTER_STATUS_KIND_ATTACK_AIR && m == hash40("attack_air_b") {
        M_BAIR
    } else if st == *FIGHTER_STATUS_KIND_ATTACK_AIR && m == hash40("attack_air_n") {
        M_NAIR
    } else if st == *FIGHTER_STATUS_KIND_ATTACK_AIR && m == hash40("attack_air_hi") {
        M_UAIR
    } else if st == *FIGHTER_STATUS_KIND_ATTACK_100 {
        M_JAB
    } else if st == *FIGHTER_STATUS_KIND_ATTACK && m == hash40("attack_13") {
        M_JAB3
    } else if st == *FIGHTER_STATUS_KIND_ESCAPE_AIR
        && ControlModule::get_stick_x(boma).abs() < 0.2
        && ControlModule::get_stick_y(boma).abs() < 0.2
        && ControlModule::check_button_trigger(boma, *CONTROL_PAD_BUTTON_ATTACK)
    {
        // スティックを倒さない空中回避の途中で A を押した
        M_CHAIN
    } else if st == *FIGHTER_STATUS_KIND_ATTACK_HI3 {
        M_UTILT
    } else if st == *FIGHTER_STATUS_KIND_ATTACK_LW3 {
        M_DTILT
    } else if st == *FIGHTER_STATUS_KIND_THROW && m == hash40("throw_b") {
        M_BTHROW
    } else if st == *FIGHTER_STATUS_KIND_THROW && m == hash40("throw_hi") {
        M_UTHROW
    } else if st == *FIGHTER_STATUS_KIND_SPECIAL_N
        || st == *FIGHTER_GEKKOUGA_STATUS_KIND_SPECIAL_N_HOLD
        || st == *FIGHTER_GEKKOUGA_STATUS_KIND_SPECIAL_N_SHOT
        || st == *FIGHTER_GEKKOUGA_STATUS_KIND_SPECIAL_N_MAX_START
        || st == *FIGHTER_GEKKOUGA_STATUS_KIND_SPECIAL_N_MAX_SHOT
    {
        // B は始まった瞬間に別の状態へ変わることがあるので、B のどの状態でも見つける
        M_NB
    } else if st == *FIGHTER_STATUS_KIND_THROW && m == hash40("throw_f") {
        M_FTHROW
    } else if st == *FIGHTER_STATUS_KIND_APPEAL && (m == hash40("appeal_hi_l") || m == hash40("appeal_hi_r")) {
        M_UTAUNT
    } else if st == *FIGHTER_STATUS_KIND_APPEAL && (m == hash40("appeal_s_l") || m == hash40("appeal_s_r")) && FIRE_STATE[e_of(boma)] == FIRE_NONE && MotionModule::frame(boma) < 3.0 {
        // 火遁の光が出ている間の横アピールは、起爆の合図なので忍術を使わない
        M_STAUNT
    } else if st == *FIGHTER_STATUS_KIND_ESCAPE {
        M_SPOTDODGE
    } else if st == *FIGHTER_STATUS_KIND_ATTACK_HI4_START || st == *FIGHTER_STATUS_KIND_ATTACK_HI4_HOLD {
        M_USMASH
    } else if st == *FIGHTER_STATUS_KIND_SPECIAL_LW {
        M_DOWNB
    } else if st == *FIGHTER_STATUS_KIND_ATTACK_AIR && m == hash40("attack_air_lw") {
        M_DAIR
    } else {
        0
    }
}

unsafe fn gekkouga_frame(fighter: &mut L2CFighterCommon, e: usize) {
    let boma = fighter.module_accessor;
    let st = StatusModule::status_kind(boma);
    clear_remote_attacks(boma, e);

    // 敵から受けるダメージが 2倍（増えた分と同じだけ、さらに足す）
    //   足したダメージは、次のフレームになってから % に反映されるので、
    //   「前の %」は読み直さずに「今の % ＋ 足した分」として覚える（読み直すと、足した分をまた2倍にしてしまう）
    let dmg = DamageModule::damage(boma, 0);
    if st == *FIGHTER_STATUS_KIND_DEAD || st == *FIGHTER_STATUS_KIND_ENTRY || st == *FIGHTER_STATUS_KIND_REBIRTH {
        PREV_DAMAGE[e] = -1.0;
    } else if PREV_DAMAGE[e] < 0.0 {
        PREV_DAMAGE[e] = dmg;
    } else {
        let diff = dmg - PREV_DAMAGE[e];
        if diff > 0.01 && diff < 100.0 {
            let mul = DAMAGE_MUL_BY_STOCK[(NINJUTSU_T[e].clamp(0, MAX_STOCK)) as usize];
            let extra = diff * (mul - 1.0);
            DamageModule::add_damage(boma, extra, 0);
            PREV_DAMAGE[e] = dmg + extra;
        } else {
            PREV_DAMAGE[e] = dmg;
        }
    }

    // 撃墜されたら、忍術も透明も解除
    if st == *FIGHTER_STATUS_KIND_DEAD || st == *FIGHTER_STATUS_KIND_ENTRY {
        NINJUTSU_T[e] = 0;
        MOVE_STATUS[e] = -1;
        if INVIS_T[e] > 0 {
            INVIS_T[e] = 0;
            VisibilityModule::set_whole(boma, true);
            restore_cursor(boma, e);
        }
        if JOSTLE_OFF[e] {
            JOSTLE_OFF[e] = false;
            JostleModule::set_status(boma, true);
        }
        FS_LOCK[e] = 0;
        if MOVE_STATUS[e] >= 0 {
            end_move(boma, e);
        }
        MOVE_STATUS[e] = -1;
        USMASH_LEFT[e] = 0;
        return;
    }

    // 下アピールを 60フレーム続けると、忍術をチャージ（チャージ中なら、残り時間を戻す）
    if st == *FIGHTER_STATUS_KIND_APPEAL {
        let m = MotionModule::motion_kind(boma);
        let down = m == hash40("appeal_lw_l") || m == hash40("appeal_lw_r");
        let frame = MotionModule::frame(boma);
        if frame < 1.0 {
            CHARGE_DONE[e] = false;
        }
        if down && !CHARGE_DONE[e] && frame >= CHARGE_FRAMES {
            CHARGE_DONE[e] = true;
            // ストックを1つ増やす（最大3つ）
            if NINJUTSU_T[e] < MAX_STOCK {
                NINJUTSU_T[e] += 1;
            }
            STOCK_SHOW[e] = 17; // 2回キラッと光る
            effect_on_body(boma, "sys_hit_elec", 1.5);
            effect_on_body(boma, "sys_smash_flash", 1.5);
        }
    } else {
        CHARGE_DONE[e] = false;
    }

    // つかみ: 忍術中は、つかみの範囲をとても広くする（忍術は使わない）
    if NINJUTSU_T[e] > 0
        && (st == *FIGHTER_STATUS_KIND_CATCH || st == *FIGHTER_STATUS_KIND_CATCH_DASH || st == *FIGHTER_STATUS_KIND_CATCH_TURN)
        && GrabModule::is_grab(boma, 0)
    {
        // ゲッコウガ本人のつかみ判定（0番）が出ている間だけ、大きなつかみ判定で上書きする
        macros::CATCH(
            fighter,
            0,
            Hash40::new("top"),
            GRAB_SIZE,
            0.0,
            8.0,
            6.0,
            Some(0.0),
            Some(8.0),
            Some(GRAB_REACH),
            *FIGHTER_STATUS_KIND_CAPTURE_PULLED,
            *COLLISION_SITUATION_MASK_GA,
        );
    }

    // 忍術の時間が減っていく
    if NINJUTSU_T[e] > 0 {
        // 忍術で変わる技を出したら、忍術を使う
        //   （当たるのを待っている間・外れた直後・忍術の技を使っている途中は、次の忍術は出ない）
        if PEND_T[e] == 0 && NINJ_CD[e] == 0 && MOVE_STATUS[e] < 0 {
            let kind = ninjutsu_move(boma, st);
            if kind != 0 {
                use_ninjutsu(boma, e, st, kind);
                start_move(fighter, e, kind);
            }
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
            || (MOVE_KIND[e] == M_USMASH
                && (st == *FIGHTER_STATUS_KIND_ATTACK_HI4_START || st == *FIGHTER_STATUS_KIND_ATTACK_HI4_HOLD || st == *FIGHTER_STATUS_KIND_ATTACK_HI4))
            || (MOVE_KIND[e] == M_JAB && st == *FIGHTER_STATUS_KIND_ATTACK_100)
            || (MOVE_KIND[e] == M_NB
                && (st == *FIGHTER_STATUS_KIND_SPECIAL_N
                    || st == *FIGHTER_GEKKOUGA_STATUS_KIND_SPECIAL_N_HOLD
                    || st == *FIGHTER_GEKKOUGA_STATUS_KIND_SPECIAL_N_SHOT
                    || st == *FIGHTER_GEKKOUGA_STATUS_KIND_SPECIAL_N_MAX_START
                    || st == *FIGHTER_GEKKOUGA_STATUS_KIND_SPECIAL_N_MAX_SHOT))
            || (MOVE_KIND[e] == M_SIDEB
                && (st == *FIGHTER_STATUS_KIND_SPECIAL_S
                    || st == *FIGHTER_GEKKOUGA_STATUS_KIND_SPECIAL_S_ATTACK
                    || st == *FIGHTER_GEKKOUGA_STATUS_KIND_SPECIAL_S_END))
            || (MOVE_KIND[e] == M_DSMASH
                && (st == *FIGHTER_STATUS_KIND_ATTACK_LW4_START || st == *FIGHTER_STATUS_KIND_ATTACK_LW4_HOLD || st == *FIGHTER_STATUS_KIND_ATTACK_LW4));
        if !same {
            end_move(boma, e);
            MOVE_STATUS[e] = -1;
        } else {
            MOVE_T[e] += 1;
            during_move(fighter, e, st);
        }
    }

    // 当たったら忍術を使う技: 当たったか確かめる
    resolve_pending(fighter.module_accessor, e);
    // 空中ジャンプ4回・ジャストシールドのカウンター・壁張りつきの手裏剣
    extra_moves(fighter, e);

    // 下B: 少し待ってから回復
    if HEAL_WAIT[e] > 0 {
        HEAL_WAIT[e] -= 1;
        if HEAL_WAIT[e] == 0 {
            start_heal(fighter, e);
        }
    }

    // 上アピールの丸太・横アピールの爆弾
    update_drops(fighter, e);
    // みがわり人形
    update_doll(fighter, e);
    // 横アピール: 火遁の術
    update_fire(fighter, e);

    // 忍術がたまった瞬間の、青い光
    if TINT_T[e] > 0 {
        TINT_T[e] -= 1;
        if TINT_T[e] > 0 {
            let c = if TINT_RED[e] { Vector4f { x: 1.0, y: 0.15, z: 0.1, w: 0.6 } } else { Vector4f { x: 0.2, y: 0.5, z: 1.0, w: 0.6 } };
            ColorBlendModule::set_main_color(fighter.module_accessor, &c, &c, 1.0, 1.0, 10, true);
        } else {
            ColorBlendModule::cancel_main_color(fighter.module_accessor, 0);
        }
    }

    // 回避: 忍術がたまっていれば、速く動いて、後隙なしで動ける（忍術は使わない）
    fast_dodge(fighter.module_accessor, e);

    // 上スマの水の玉
    update_water_balls(fighter, e);

    // 前投げ: 少し待ってから、投げた敵を泡で止める
    if FTHROW_WAIT[e] > 0 {
        FTHROW_WAIT[e] -= 1;
        if !FTHROW_RELEASED[e] {
            // まだつかまれている（投げられている途中）か
            let held = match fighter_at(FTHROW_TGT[e]) {
                Some(t) => {
                    let ts = StatusModule::status_kind(t);
                    ts == *FIGHTER_STATUS_KIND_THROWN || ts == *FIGHTER_STATUS_KIND_CAPTURE_WAIT || ts == *FIGHTER_STATUS_KIND_CAPTURE_PULLED || ts == *FIGHTER_STATUS_KIND_CAPTURE_DAMAGE
                }
                None => false,
            };
            if !held || FTHROW_WAIT[e] == 0 {
                FTHROW_RELEASED[e] = true;
                FTHROW_WAIT[e] = FTHROW_AFTER_RELEASE;
            }
        } else if FTHROW_WAIT[e] == 0 {
            start_bubble(fighter.module_accessor, e, FTHROW_TGT[e]);
        }
    }

    // 手裏剣
    watch_b(fighter.module_accessor, e);
    update_throw_shurikens(fighter, e);
    update_shurikens(fighter, e);
    update_poison(fighter, e);

    // 全員の % を見ておく（次のフレームに、当たった敵を見つけるため）
    for i in 0..8 {
        if let Some(t) = fighter_at(i) {
            SEEN_DAMAGE[e][i as usize] = DamageModule::damage(t, 0);
        }
    }

    // DA の爆発（技が終わっても、残った爆発は続く）
    update_bombs(fighter, e);

    // 上B の透明（名前の表示も消す）
    if INVIS_T[e] > 0 {
        INVIS_T[e] -= 1;
        if INVIS_T[e] == 0 {
            VisibilityModule::set_whole(boma, true);
            restore_cursor(boma, e);
        } else {
            VisibilityModule::set_whole(boma, false);
            WorkModule::off_flag(boma, *FIGHTER_INSTANCE_WORK_ID_FLAG_NAME_CURSOR);
            WorkModule::off_flag(boma, *FIGHTER_INSTANCE_WORK_ID_FLAG_CURSOR);
        }
    }

    // 横スマ: 瞬間移動したあと、しばらく向きを固定（逆を向かないように）
    if FS_LOCK[e] > 0 {
        FS_LOCK[e] -= 1;
        if PostureModule::lr(boma) != FS_LR[e] {
            PostureModule::set_lr(boma, FS_LR[e]);
            PostureModule::update_rot_y_lr(boma);
        }
    }
}

/// 名前の表示を、透明になる前の状態に戻す
unsafe fn restore_cursor(boma: *mut app::BattleObjectModuleAccessor, e: usize) {
    let (name, cursor) = CURSOR_SAVED[e];
    if name {
        WorkModule::on_flag(boma, *FIGHTER_INSTANCE_WORK_ID_FLAG_NAME_CURSOR);
    }
    if cursor {
        WorkModule::on_flag(boma, *FIGHTER_INSTANCE_WORK_ID_FLAG_CURSOR);
    }
}

/// 横スマ: 近くの敵の目の前へ、瞬間移動して敵の方を向く（いなければ何もしない）
unsafe fn fsmash_teleport(boma: *mut app::BattleObjectModuleAccessor, e: usize) {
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
        // 今いる側から、敵の手前に出る（side = 敵から見て、どちら側に出るか）
        let side: f32 = if x <= tx { -1.0 } else { 1.0 };
        let nx = tx + side * FSMASH_OFFSET;
        effect_at(boma, "sys_smash_flash", x, y + 8.0, 1.0, Some((0.4, 0.6, 1.0)));
        PostureModule::set_pos(boma, &Vector3f { x: nx, y: ty, z: 0.0 });
        // 敵の方を向く: 敵が右にいれば右（+1）、左にいれば左（-1）
        let lr: f32 = if tx >= nx { 1.0 } else { -1.0 };
        PostureModule::set_lr(boma, lr);
        PostureModule::update_rot_y_lr(boma);
        FS_LR[e] = lr;
        FS_LOCK[e] = FSMASH_LR_LOCK;
        effect_at(boma, "sys_smash_flash", nx, ty + 8.0, 1.0, Some((0.4, 0.6, 1.0)));
    }
}

/// 忍術の技を出した瞬間
unsafe fn start_move(fighter: &mut L2CFighterCommon, e: usize, kind: i32) {
    let boma = fighter.module_accessor;
    if kind == M_BTHROW {
        BTHROW_LEFT[e] = 4;
        BTHROW_T[e] = 18;
        // つかんでいる敵（一番近い敵）を覚えて、その敵だけを狙う
        BTHROW_TGT[e] = grabbed_enemy(boma, e);
    } else if kind == M_FTHROW {
        FTHROW_TGT[e] = grabbed_enemy(boma, e);
        // 投げた敵が手から離れるのを待ってから、少しして泡で止める（最大 FTHROW_BUBBLE_WAIT フレーム待つ）
        FTHROW_WAIT[e] = if FTHROW_TGT[e] >= 0 { FTHROW_BUBBLE_WAIT } else { 0 };
        FTHROW_RELEASED[e] = false;
    } else if kind == M_DSMASH {
        DSM_T[e] = 0;
    } else if kind == M_UTAUNT {
        LOG_LEFT[e] = LOG_COUNT;
        LOG_T[e] = 6;
    } else if kind == M_STAUNT {
        FIRE_STATE[e] = FIRE_WAIT;
        FIRE_T[e] = FIRE_DELAY;
        FIRE_DIR[e] = PostureModule::lr(boma);
    } else if kind == M_SPOTDODGE {
        spawn_doll(boma, e);
    } else if kind == M_CHAIN {
        let i = nearest_enemy(boma, e, PostureModule::pos_x(boma), PostureModule::pos_y(boma) + 8.0, 1000.0);
        if i >= 0 {
            CHAIN_TGT[e] = i;
            CHAIN_T[e] = CHAIN_FRAMES;
            effect_on_body(boma, "sys_smash_flash", 1.0);
        }
    } else if kind == M_UTHROW {
        UTHROW_T[e] = 16;
        UTHROW_TGT[e] = grabbed_enemy(boma, e);
    } else if kind == M_NB {
        start_b_watch(boma, e);
    } else if kind == M_DOWNB {
        HEAL_WAIT[e] = HEAL_DELAY;
    } else if kind == M_DAIR {
        DAIR_OFF[e] = 0.0;
        // 分身している間は無敵（体の当たり判定が広がって見えるのを補う）
        HitModule::set_whole(boma, app::HitStatus(*HIT_STATUS_XLU), 0);
    } else if kind == M_DASH {
        DASH_PREV_X[e] = PostureModule::pos_x(boma);
        DASH_ADDED[e] = 0.0;
        DASH_DIST[e] = 0.0;
        DASH_BOMB_N[e] = 0;
        // 敵を押さずに、すり抜ける
        JostleModule::set_status(boma, false);
        JOSTLE_OFF[e] = true;
    }
}

/// 忍術の技を使っている途中（毎フレーム）
unsafe fn during_move(fighter: &mut L2CFighterCommon, e: usize, st: i32) {
    let boma = fighter.module_accessor;
    match MOVE_KIND[e] {
        M_FAIR | M_DTHROW | M_SIDEB | M_BAIR => {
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
                M_SIDEB | M_BAIR => {
                    REPEAT_KIND[v] = MOVE_KIND[e];
                    REPEAT_BY[v] = e;
                    REPEAT_PIN[v] = (PostureModule::pos_x(t), PostureModule::pos_y(t));
                    if MOVE_KIND[e] == M_SIDEB {
                        REPEAT_LEFT[v] = SIDEB_REPEAT_COUNT;
                        REPEAT_T[v] = 1; // 1回目は、すぐに
                        effect_on_body(t, "sys_smash_flash", 0.8);
                    } else {
                        REPEAT_LEFT[v] = BAIR_REPEAT_COUNT;
                        REPEAT_T[v] = BAIR_REPEAT_EVERY;
                    }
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
            // 4倍の速さ: ゲームが動かした移動量の 3倍を、位置ごと強制的に動かす（速度は変えない）
            // 敵を押さないので、そのまま貫いていく
            JostleModule::set_status(boma, false);
            //   前のフレームの「動かす前の位置」から今の位置までの差 ＝ ゲームが動かした分 ＋ 前に足した分
            let x = PostureModule::pos_x(boma);
            let natural = (x - DASH_PREV_X[e]) - DASH_ADDED[e];
            DASH_PREV_X[e] = x;
            let add = (natural * (DASH_SPEED_MUL - 1.0)).clamp(-8.0, 8.0);
            if add.abs() > 0.001 {
                PostureModule::add_pos(boma, &Vector3f { x: add, y: 0.0, z: 0.0 });
                DASH_ADDED[e] = add;
            } else {
                DASH_ADDED[e] = 0.0;
            }
            // 通った跡に、爆発を残す（動いている間だけ。止まった場所には置かない）
            DASH_DIST[e] += (natural * DASH_SPEED_MUL).abs();
            if natural.abs() > 0.6 && DASH_DIST[e] >= DASH_BOMB_SPACING {
                DASH_DIST[e] -= DASH_BOMB_SPACING;
                if let Some(s) = BOMB_T[e].iter().position(|&t| t == 0) {
                    BOMB_POS[e][s] = (PostureModule::pos_x(boma), PostureModule::pos_y(boma) + 6.0);
                    // 後に置いたものほど遅れて、0.5秒ごとに1つずつ爆発する
                    BOMB_T[e][s] = DASH_BOMB_DELAY + DASH_BOMB_N[e] * DASH_BOMB_CHAIN;
                    DASH_BOMB_N[e] += 1;
                    effect_at(boma, "sys_smash_flash", BOMB_POS[e][s].0, BOMB_POS[e][s].1, 0.4, Some((0.4, 0.9, 1.0)));
                }
            }
            let _ = DASH_BOMB_EVERY;
        }
        M_FSMASH if st == *FIGHTER_STATUS_KIND_ATTACK_S4 && MOVE_HIT[e] => {
            // 攻撃力 2倍（放っている間ずっと）
            AttackModule::set_power_mul(boma, FSMASH_POWER_MUL);
        }
        M_USMASH => {
            // 放つ瞬間に、水の玉を9個ばらまき始める
            if st == *FIGHTER_STATUS_KIND_ATTACK_HI4 && !MOVE_HIT[e] {
                MOVE_HIT[e] = true;
                USMASH_LEFT[e] = USMASH_BALLS;
                USMASH_T[e] = 0;
            }
        }
        M_DAIR => {
            // 1フレームごとに横へずらして、分身しているように見せる
            let off = DAIR_OFFSETS[(MOVE_T[e] as usize) % DAIR_OFFSETS.len()];
            PostureModule::add_pos(boma, &Vector3f { x: off - DAIR_OFF[e], y: 0.0, z: 0.0 });
            DAIR_OFF[e] = off;
            // 横に大きく広い攻撃判定で、連続ヒット
            if MOVE_T[e] >= DAIR_HIT_START && (MOVE_T[e] - DAIR_HIT_START) % DAIR_HIT_EVERY == 0 {
                let cx = PostureModule::pos_x(boma) - off;
                // 体の高さと足元の高さを、交互に出す（足元に当てても連続ヒットするように）
                let n = (MOVE_T[e] - DAIR_HIT_START) / DAIR_HIT_EVERY;
                let cy = PostureModule::pos_y(boma) + if n % 2 == 0 { 6.0 } else { -3.0 };
                remote_attack_full(fighter, e, cx, cy, DAIR_HIT_DAMAGE, 361, 0, 15, DAIR_HIT_SIZE, 0, "collision_attr_normal", *COLLISION_SOUND_ATTR_KICK, 0.5, DAIR_HIT_HALF_WIDTH);
            }
        }
        M_JAB => {
            // 百裂（連打）になったら、最小溜めの手裏剣をどんどん前へ
            //   百裂を続けている間は、ずっと出し続ける。向きは少しずつランダムにばらつかせる
            if MOVE_T[e] % JAB_EVERY == 1 && MotionModule::motion_kind(boma) != hash40("attack_100_end") {
                let lr = PostureModule::lr(boma);
                let x = PostureModule::pos_x(boma) + lr * 8.0;
                let y = PostureModule::pos_y(boma) + 7.0 + (rand01() * 2.0 - 1.0) * 2.0;
                let a = (rand01() * 2.0 - 1.0) * JAB_SPREAD_DEG.to_radians();
                if let Some(s) = spawn_shuriken(fighter, e, x, y, lr * 3.2 * a.cos(), 3.2 * a.sin(), 0.0, 0.7, 45, SH_STRAIGHT, FX_NONE) {
                    SH_POWER[s] = JAB_POWER_MUL;
                }
            }
        }
        M_JAB3 => {
            // 目の前に大きい手裏剣を2枚重ねて出し、出た場所を中心に、逆向きに回りながら広がる
            if MOVE_T[e] == 4 {
                let lr = PostureModule::lr(boma);
                let cx = PostureModule::pos_x(boma) + lr * 14.0;
                let cy = PostureModule::pos_y(boma) + 8.0;
                for dir in [1.0f32, -1.0].iter() {
                    if let Some(s) = spawn_shuriken(fighter, e, cx, cy, 0.0, 0.0, 1.0, 1.6, SPIRAL_FRAMES, SH_SPIRAL, FX_NONE) {
                        SH_PIN[s] = (cx, cy);
                        SH_ANG[s] = if lr > 0.0 { 0.0 } else { 180.0 };
                        SH_SPIN_DIR[s] = *dir;
                    }
                }
                effect_at(boma, "sys_smash_flash", cx, cy, 0.8, Some((0.6, 0.8, 1.0)));
            }
        }
        M_FTILT => {
            // 最大溜めの手裏剣が、行って戻ってくる
            if MOVE_T[e] == 6 {
                let lr = PostureModule::lr(boma);
                let x = PostureModule::pos_x(boma) + lr * 10.0;
                let y = PostureModule::pos_y(boma) + 8.0;
                if let Some(s) = spawn_shuriken(fighter, e, x, y, lr * BOOMER_SPEED, 0.0, 1.0, 1.5, 150, SH_BOOMER, FX_NONE) {
                    SH_LR[s] = lr;
                }
            }
        }
        M_DTILT => {
            // 一番近い敵の足元から、真上に打ち上げる
            if MOVE_T[e] == DTILT_FIRE_FRAME {
                let i = nearest_enemy(boma, e, PostureModule::pos_x(boma), PostureModule::pos_y(boma) + 8.0, 400.0);
                if let Some(t) = fighter_at(i) {
                    let v = i as usize;
                    let tx = PostureModule::pos_x(t);
                    let ty = PostureModule::pos_y(t);
                    effect_at(boma, "sys_smash_flash", tx, ty + 2.0, 1.5, Some((0.3, 0.7, 1.0)));
                    effect_at(boma, "sys_hit_aqua", tx, ty + 6.0, 1.5, None);
                    remote_attack(fighter, e, tx, ty + 6.0, DTILT_DAMAGE, 90, 70, 70, 14.0, 0, "collision_attr_normal", *COLLISION_SOUND_ATTR_KICK);
                    LOCK_DMG[v] = DamageModule::damage(t, 0);
                    LOCK_WAIT[v] = 6;
                    if BOARD_TRY {
                        // （板は今は使わない）
                        try_board(boma, e, tx, ty);
                    }
                    LOCK_LEFT[v] = 0;
                    LOCK_BY[v] = e;
                }
            }
        }
        M_UTILT => {
            // 中くらいの手裏剣を5枚、少し浮かべてから敵へ
            //   並び方はサイコロの5
            if MOVE_T[e] == 5 {
                let x = PostureModule::pos_x(boma);
                let y = PostureModule::pos_y(boma) + 18.0;
                let dice: [(f32, f32); 5] = [(-10.0, 10.0), (10.0, 10.0), (0.0, 0.0), (-10.0, -10.0), (10.0, -10.0)];
                for (ox, oy) in dice.iter() {
                    spawn_shuriken(fighter, e, x + ox, y + oy, 0.0, 0.0, 0.5, 1.0, 140, SH_HOVER, FX_NONE);
                }
            }
        }
        M_NAIR => {
            // 最大溜めの手裏剣を8枚、45度ずつ全方向へ
            if MOVE_T[e] == NAIR_FIRE_FRAME {
                let x = PostureModule::pos_x(boma);
                let y = PostureModule::pos_y(boma) + 8.0;
                for k in 0..8 {
                    let a = (k as f32) * std::f32::consts::FRAC_PI_4;
                    if let Some(s) = spawn_shuriken(fighter, e, x, y, a.cos() * 2.6, a.sin() * 2.6, 1.0, 1.5, 45, SH_STRAIGHT, FX_NONE) {
                        SH_TOUCH_DMG[s] = NAIR_TOUCH_DAMAGE;
                    }
                }
            }
        }
        M_UAIR => {
            // 弱い手裏剣を、真下へたくさん
            if MOVE_T[e] >= 3 && MOVE_T[e] <= 30 && MOVE_T[e] % 3 == 0 {
                //   ほんの少しだけ、ランダムに広がる。手裏剣は下向きに傾ける
                let x = PostureModule::pos_x(boma) + (rand01() * 2.0 - 1.0) * 6.0;
                let y = PostureModule::pos_y(boma);
                let vx = (rand01() * 2.0 - 1.0) * 0.9;
                if let Some(s) = spawn_shuriken(fighter, e, x, y, vx, -4.0, 0.0, 0.6, 30, SH_STRAIGHT, FX_NONE) {
                    SH_ROT[s] = true;
                }
            }
        }
        M_FSMASH => {
            // 溜めが終わって、放つ瞬間に瞬間移動
            if st == *FIGHTER_STATUS_KIND_ATTACK_S4 && !MOVE_HIT[e] {
                MOVE_HIT[e] = true;
                fsmash_teleport(boma, e);
            }
        }
        M_DSMASH => {
            // 下スマ本来の攻撃は消す（先に吹っ飛んで凍らなくならないように）。氷の爆発（6・7番）だけ残す
            for id in 0..6 {
                AttackModule::clear(boma, id, false);
            }
            // 溜めを離してから 15フレーム目に、氷の爆発
            if st == *FIGHTER_STATUS_KIND_ATTACK_LW4 {
                DSM_T[e] += 1;
            }
            if st == *FIGHTER_STATUS_KIND_ATTACK_LW4 && DSM_T[e] >= DSMASH_ICE_DELAY && !MOVE_HIT[e] {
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
        let (x, y) = BOMB_POS[e][s];
        let boma = fighter.module_accessor;
        if BOMB_T[e][s] > 0 && BOMB_T[e][s] % 12 == 0 {
            // 爆発する前の目印（水色に光る）
            effect_at(boma, "sys_smash_flash", x, y, 0.3, Some((0.4, 0.9, 1.0)));
        }
        if BOMB_T[e][s] == 0 {
            effect_at(boma, "sys_bomb_a", x, y, 1.3, Some((0.4, 0.9, 1.0)));
            effect_at(boma, "sys_hit_aqua", x, y, 1.5, None);
            remote_attack_hitlag(
                fighter,
                e,
                x,
                y,
                DASH_BOMB_DAMAGE,
                361,
                75,
                55,
                DASH_BOMB_SIZE,
                0,
                "collision_attr_normal",
                *COLLISION_SOUND_ATTR_BOMB,
                DASH_BOMB_HITLAG,
            );
        }
    }
}

/// 上B は、忍術の技の種類とは別に、出した瞬間に透明にする
unsafe fn check_special_hi(boma: *mut app::BattleObjectModuleAccessor, e: usize, st: i32) {
    // 上Bを出した瞬間から、少しの間だけ見張る
    if NINJUTSU_T[e] > 0 && PEND_T[e] == 0 && NINJ_CD[e] == 0 && st == *FIGHTER_STATUS_KIND_SPECIAL_HI && PREV_ST[e] != *FIGHTER_STATUS_KIND_SPECIAL_HI {
        UPB_WATCH[e] = UPB_DOWN_WINDOW;
    }
    if UPB_WATCH[e] <= 0 {
        return;
    }
    UPB_WATCH[e] -= 1;
    // その間に左スティックを下に倒したら、忍術を使って透明になる（倒さなければ、ふつうの上B）
    if NINJUTSU_T[e] > 0 && ControlModule::get_stick_y(boma) < -0.5 {
        UPB_WATCH[e] = 0;
        use_stock(boma, e);
        if INVIS_T[e] == 0 {
            // 名前表示の今の状態を覚えておく（透明が終わったら戻す）
            CURSOR_SAVED[e] = (
                WorkModule::is_flag(boma, *FIGHTER_INSTANCE_WORK_ID_FLAG_NAME_CURSOR),
                WorkModule::is_flag(boma, *FIGHTER_INSTANCE_WORK_ID_FLAG_CURSOR),
            );
        }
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
                REPEAT_LEFT[v] = 0;
                LOCK_LEFT[v] = 0;
                LOCK_WAIT[v] = 0;
                BUB_LEFT[v] = 0;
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

        // 横B・空中後ろ: 同じ攻撃を何回も繰り返す（最後の1回で吹っ飛ばす）
        if REPEAT_LEFT[v] > 0 && REPEAT_BY[v] == e {
            // 最後の1回まで、当たった場所に止めておく（全部当たるように。最後の1回で吹っ飛ぶ）
            let (pxv, pyv) = REPEAT_PIN[v];
            PostureModule::set_pos(t, &Vector3f { x: pxv, y: pyv, z: 0.0 });
            KineticModule::clear_speed_all(t);
            let (tx, ty) = (pxv, pyv + 8.0);
            REPEAT_T[v] -= 1;
            if REPEAT_T[v] <= 0 {
                REPEAT_LEFT[v] -= 1;
                let last = REPEAT_LEFT[v] == 0;
                if REPEAT_KIND[v] == M_SIDEB {
                    REPEAT_T[v] = SIDEB_REPEAT_EVERY;
                    // ゲッコウガが、敵の左右へ何度も移動しながら斬る（連撃に見えるように）
                    let gb = fighter.module_accessor;
                    let side: f32 = if REPEAT_LEFT[v] % 2 == 0 { 1.0 } else { -1.0 };
                    PostureModule::set_pos(gb, &Vector3f { x: pxv + side * 12.0, y: pyv, z: 0.0 });
                    KineticModule::clear_speed_all(gb);
                    PostureModule::set_lr(gb, -side);
                    PostureModule::update_rot_y_lr(gb);
                    effect_at(gb, "sys_smash_flash", pxv + side * 12.0, pyv + 8.0, 0.4, Some((0.5, 0.6, 1.0)));
                    effect_at(fighter.module_accessor, "sys_smash_flash", tx, ty, 0.6, Some((0.5, 0.6, 1.0)));
                    let (kbg, bkb) = if last { (70, 60) } else { (0, 20) };
                    remote_attack(fighter, e, tx, ty, SIDEB_REPEAT_DAMAGE, 361, kbg, bkb, 10.0, 0, "collision_attr_normal", *COLLISION_SOUND_ATTR_PUNCH);
                } else {
                    REPEAT_T[v] = BAIR_REPEAT_EVERY;
                    effect_at(fighter.module_accessor, "sys_smash_flash", tx, ty, 0.4, Some((1.0, 1.0, 1.0)));
                    // ヒットストップを長めにして、止まりながら打ちこむ見た目に
                    let (kbg, bkb) = if last { (80, 50) } else { (0, 5) };
                    remote_attack_hitlag(fighter, e, tx, ty, BAIR_REPEAT_DAMAGE, 361, kbg, bkb, 10.0, 0, "collision_attr_normal", *COLLISION_SOUND_ATTR_KICK, 1.5);
                }
            }
        }

        // 前投げの泡
        update_bubble(fighter.module_accessor, e, v, t);

        // 下強: 当たったら、しばらく操作できなくする
        if LOCK_BY[v] == e && (LOCK_WAIT[v] > 0 || LOCK_LEFT[v] > 0) {
            if LOCK_WAIT[v] > 0 {
                LOCK_WAIT[v] -= 1;
                if DamageModule::damage(t, 0) > LOCK_DMG[v] + 0.01 {
                    // 当たった（シールドや回避でかわされたら、何もしない）
                    LOCK_WAIT[v] = 0;
                    LOCK_LEFT[v] = DTILT_LOCK_FRAMES;
                    LOCK_LASTY[v] = PostureModule::pos_y(t);
                }
            } else {
                LOCK_LEFT[v] -= 1;
                // ふっとび方はそのまま、自分からの行動だけをできなくする
                lock_actions(t);
                // 落ちるときだけ、落ちる速さを半分にする（ふわっと浮く）
                let yy = PostureModule::pos_y(t);
                if yy < LOCK_LASTY[v] {
                    let back = (LOCK_LASTY[v] - yy) * (1.0 - DTILT_FALL_MUL);
                    PostureModule::add_pos(t, &Vector3f { x: 0.0, y: back, z: 0.0 });
                    LOCK_LASTY[v] = yy + back;
                } else {
                    LOCK_LASTY[v] = yy;
                }
                if LOCK_LEFT[v] % 20 == 0 {
                    effect_on_body(t, "sys_smash_flash", 0.4);
                }
            }
        }

        // 前空中の呪い: 10秒後に、強烈な斬撃（シールドは必ず割れる）
        if CURSE_T[v] > 0 && CURSE_BY[v] == e {
            CURSE_T[v] -= 1;
            if CURSE_T[v] % 60 == 0 && CURSE_T[v] > 0 {
                effect_on_body(t, "sys_hit_magic", 0.4);
            }
            // 斬撃の直前に、ピカッと光る
            if CURSE_T[v] == CURSE_FLASH_BEFORE {
                effect_at(fighter.module_accessor, "sys_smash_flash", tx, ty, 2.0, Some((1.0, 1.0, 1.0)));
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
        REPEAT_LEFT[e] = 0;
        POISON_LEFT[e] = 0;
        LOCK_LEFT[e] = 0;
        LOCK_WAIT[e] = 0;
        BUB_LEFT[e] = 0;
        TINT_T[e] = 0;
        HEAL_WAIT[e] = 0;
        DOLL_ID[e] = 0;
        FIRE_STATE[e] = FIRE_NONE;
        PEND_T[e] = 0;
        NINJ_CD[e] = 0;
        AIR_JUMPS[e] = 0;
        CHAIN_T[e] = 0;
        BOMB_T[e] = [0; MAX_BOMBS];
    }

    let is_ninja = utility::get_kind(&mut *boma) == *FIGHTER_KIND_GEKKOUGA
        && WorkModule::get_int(boma, *FIGHTER_INSTANCE_WORK_ID_INT_COLOR) == NINJA_COLOR;
    if is_ninja {
        check_special_hi(boma, e, st);
        gekkouga_frame(fighter, e);
        update_debuffs(fighter, e);
    }

    // （忍術ゲッコウガの「前の %」は、ダメージ 2倍の処理の中で覚える）
}

// ---------------------------------------------------------------
// 忍術の技が終わったときの後片付け
// ---------------------------------------------------------------
unsafe fn end_move(boma: *mut app::BattleObjectModuleAccessor, e: usize) {
    if JOSTLE_OFF[e] {
        JOSTLE_OFF[e] = false;
        JostleModule::set_status(boma, true);
    }
    if MOVE_KIND[e] == M_FSMASH {
        AttackModule::set_power_mul(boma, 1.0);
    }
    if MOVE_KIND[e] == M_DAIR {
        HitModule::set_whole(boma, app::HitStatus(*HIT_STATUS_NORMAL), 0);
    }
    if MOVE_KIND[e] == M_DAIR && DAIR_OFF[e] != 0.0 {
        // ずらしていた分を戻す
        PostureModule::add_pos(boma, &Vector3f { x: -DAIR_OFF[e], y: 0.0, z: 0.0 });
        DAIR_OFF[e] = 0.0;
    }
}

/// つかんでいる（投げている）敵。分からなければ、一番近い敵
unsafe fn grabbed_enemy(boma: *mut app::BattleObjectModuleAccessor, e: usize) -> i32 {
    let x = PostureModule::pos_x(boma);
    let y = PostureModule::pos_y(boma) + 8.0;
    let mut best = -1;
    let mut best_d = 60.0 * 60.0;
    for i in 0..fighter_count() {
        let t = match fighter_at(i) {
            Some(t) => t,
            None => continue,
        };
        if !is_enemy(boma, e, i, t) {
            continue;
        }
        let ts = StatusModule::status_kind(t);
        let held = ts == *FIGHTER_STATUS_KIND_THROWN
            || ts == *FIGHTER_STATUS_KIND_CAPTURE_WAIT
            || ts == *FIGHTER_STATUS_KIND_CAPTURE_PULLED
            || ts == *FIGHTER_STATUS_KIND_CAPTURE_DAMAGE;
        if !held {
            continue;
        }
        let dx = PostureModule::pos_x(t) - x;
        let dy = PostureModule::pos_y(t) + 8.0 - y;
        let d2 = dx * dx + dy * dy;
        if d2 < best_d {
            best = i;
            best_d = d2;
        }
    }
    if best >= 0 {
        best
    } else {
        nearest_enemy(boma, e, x, y, 50.0)
    }
}

/// 回避: 忍術がたまっていれば、速く動いて、無敵が終わったらすぐ動ける
unsafe fn fast_dodge(boma: *mut app::BattleObjectModuleAccessor, e: usize) {
    if NINJUTSU_T[e] <= 0 {
        return;
    }
    let st = StatusModule::status_kind(boma);
    let cancel = if st == *FIGHTER_STATUS_KIND_ESCAPE {
        DODGE_CANCEL_SPOT
    } else if st == *FIGHTER_STATUS_KIND_ESCAPE_F || st == *FIGHTER_STATUS_KIND_ESCAPE_B {
        DODGE_CANCEL_ROLL
    } else if st == *FIGHTER_STATUS_KIND_ESCAPE_AIR {
        DODGE_CANCEL_AIR
    } else {
        return;
    };
    MotionModule::set_rate(boma, DODGE_RATE);
    if MotionModule::frame(boma) >= cancel {
        CancelModule::enable_cancel(boma);
    }
}

// ---------------------------------------------------------------
// 上アピール: 丸太を4本、敵の上から落とす / 横アピール: 一番遠い敵の上から爆弾を落とす
// ---------------------------------------------------------------
/// アイテムを1つ出して、(x, y) から落とす
unsafe fn drop_item_at(boma: *mut app::BattleObjectModuleAccessor, e: usize, kind: i32, item_kind: i32, x: f32, y: f32) {
    if ItemModule::is_have_item(boma, 0) {
        return;
    }
    let slot = match FI_ID[e].iter().position(|&id| id == 0) {
        Some(k) => k,
        None => return,
    };
    ItemModule::have_item(boma, app::ItemKind(item_kind), 0, 0, false, false);
    if !ItemModule::is_have_item(boma, 0) {
        return;
    }
    let id = ItemModule::get_have_item_id(boma, 0) as u32;
    ItemModule::drop_item(boma, 0.0, 0.0, 0);
    if ItemModule::is_have_item(boma, 0) {
        ItemModule::eject_have_item(boma, 0, false, false);
    }
    if id == 0 || !sv_battle_object::is_active(id) {
        return;
    }
    let ib = sv_battle_object::module_accessor(id);
    if ib.is_null() {
        return;
    }
    PostureModule::set_pos(ib, &Vector3f { x, y, z: 0.0 });
    KineticModule::clear_speed_all(ib);
    // （拾えないようにする処理は、丸太でゲームが落ちたので使わない）
    FI_ID[e][slot] = id;
    FI_KIND[e][slot] = kind;
    FI_AGE[e][slot] = 0;
    FI_LASTY[e][slot] = y;
    FI_STILL[e][slot] = 0;
    effect_at(boma, "sys_smash_flash", x, y, 0.8, Some((0.6, 0.8, 1.0)));
}

/// こどもリンクが試合に出ているか
unsafe fn younglink_in_match() -> bool {
    for i in 0..fighter_count() {
        let tid = app::Fighter::get_id_from_entry_id(i);
        if sv_battle_object::is_active(tid) {
            let t = sv_battle_object::module_accessor(tid);
            if !t.is_null() && utility::get_kind(&mut *t) == *FIGHTER_KIND_YOUNGLINK {
                return true;
            }
        }
    }
    false
}

/// 敵の番号の一覧（場にいる敵だけ）
unsafe fn enemy_list(boma: *mut app::BattleObjectModuleAccessor, e: usize) -> ([i32; 8], usize) {
    let mut list = [-1; 8];
    let mut n = 0;
    for i in 0..fighter_count() {
        if let Some(t) = fighter_at(i) {
            if is_enemy(boma, e, i, t) {
                list[n] = i;
                n += 1;
            }
        }
    }
    (list, n)
}

unsafe fn remove_drop(e: usize, k: usize) {
    let id = FI_ID[e][k];
    FI_ID[e][k] = 0;
    if id != 0 && sv_battle_object::is_active(id) && !ITEM_MANAGER.is_null() {
        ItemManager::remove_item_from_id(ITEM_MANAGER, id);
    }
}

unsafe fn update_drops(fighter: &mut L2CFighterCommon, e: usize) {
    let boma = fighter.module_accessor;
    // 上アピール: 丸太を少しずつ落とす（敵を順番に狙う）
    if LOG_LEFT[e] > 0 {
        LOG_T[e] -= 1;
        if LOG_T[e] <= 0 {
            LOG_T[e] = LOG_GAP;
            let (list, n) = enemy_list(boma, e);
            if n > 0 {
                let k = (LOG_COUNT - LOG_LEFT[e]) as usize;
                if let Some((tx, ty)) = body_pos(list[k % n]) {
                    let x = tx + (rand01() * 2.0 - 1.0) * 10.0;
                    drop_item_at(boma, e, FI_LOG, *ITEM_KIND_LOG, x, ty + DROP_HEIGHT);
                }
            }
            LOG_LEFT[e] -= 1;
        }
    }
    // 横アピール: 一番遠い敵の頭上から、少し横にずらして爆弾を落とす
    if YLB_T[e] > 0 {
        YLB_T[e] -= 1;
        if YLB_T[e] == 0 {
            let (list, n) = enemy_list(boma, e);
            let gx = PostureModule::pos_x(boma);
            let gy = PostureModule::pos_y(boma);
            let mut far = -1;
            let mut far_d = -1.0;
            for k in 0..n {
                if let Some((tx, ty)) = body_pos(list[k]) {
                    let d = (tx - gx) * (tx - gx) + (ty - gy) * (ty - gy);
                    if d > far_d {
                        far = list[k];
                        far_d = d;
                    }
                }
            }
            if let Some((tx, ty)) = body_pos(far) {
                let x = tx + (rand01() * 2.0 - 1.0) * 15.0;
                // こどもリンクの爆弾は、こどもリンクが試合にいないと出せない（ゲームが止まる）ので、
                // いないときはボム兵を落とす
                let kind = if younglink_in_match() { *ITEM_KIND_YOUNGLINKBOMB } else { *ITEM_KIND_BOMBHEI };
                drop_item_at(boma, e, FI_BOMB, kind, x, ty + DROP_HEIGHT);
            }
        }
    }
    // 落ちているアイテム: 敵に当たったら（爆弾は、地面に着いても）効果を出して消す
    for k in 0..MAX_FI {
        let id = FI_ID[e][k];
        if id == 0 {
            continue;
        }
        if !sv_battle_object::is_active(id) {
            FI_ID[e][k] = 0;
            continue;
        }
        let ib = sv_battle_object::module_accessor(id);
        if ib.is_null() {
            FI_ID[e][k] = 0;
            continue;
        }
        FI_AGE[e][k] += 1;
        let x = PostureModule::pos_x(ib);
        let y = PostureModule::pos_y(ib);
        // 止まっている（地面に着いた）フレームを数える
        if (y - FI_LASTY[e][k]).abs() < 0.05 && FI_AGE[e][k] > 5 {
            FI_STILL[e][k] += 1;
        } else {
            FI_STILL[e][k] = 0;
        }
        FI_LASTY[e][k] = y;
        if FI_KIND[e][k] == FI_LOG && FI_STILL[e][k] == 0 {
            // 落ちている間、丸太を回す
            let deg = (FI_AGE[e][k] as f32) * LOG_SPIN;
            PostureModule::set_rot(ib, &Vector3f { x: 0.0, y: 0.0, z: deg }, 0);
        }
        let hit = nearest_enemy(boma, e, x, y + 4.0, 14.0) >= 0;
        if FI_KIND[e][k] == FI_LOG {
            if hit {
                effect_at(boma, "sys_hit_normal_s", x, y + 4.0, 1.2, None);
                effect_at(boma, "sys_smash_flash", x, y + 4.0, 0.8, None);
                remote_attack(fighter, e, x, y + 4.0, LOG_DAMAGE, 80, 60, 40, 12.0, 0, "collision_attr_normal", *COLLISION_SOUND_ATTR_KICK);
                remove_drop(e, k);
            } else if FI_STILL[e][k] > 40 || FI_AGE[e][k] > 240 {
                effect_at(boma, "sys_dash_smoke", x, y, 1.0, None);
                remove_drop(e, k);
            }
        } else {
            if hit || FI_STILL[e][k] > 2 || FI_AGE[e][k] > 180 {
                effect_at(boma, "sys_bomb_b", x, y + 4.0, 1.0, None);
                remote_attack(fighter, e, x, y + 4.0, YLBOMB_DAMAGE, 361, 70, 50, YLBOMB_SIZE, 0, "collision_attr_fire", *COLLISION_SOUND_ATTR_BOMB);
                remove_drop(e, k);
            }
        }
    }
}

/// キャラクターのプレイヤー番号
unsafe fn e_of(boma: *mut app::BattleObjectModuleAccessor) -> usize {
    let e = WorkModule::get_int(boma, *FIGHTER_INSTANCE_WORK_ID_INT_ENTRY_ID);
    if e >= 0 && e < 8 { e as usize } else { 0 }
}

// ---------------------------------------------------------------
// 当たったら忍術を使う技 / 空中ジャンプ4回 / ジャストシールドのカウンター / 壁張りつきの手裏剣
// ---------------------------------------------------------------
unsafe fn resolve_pending(boma: *mut app::BattleObjectModuleAccessor, e: usize) {
    if NINJ_CD[e] > 0 {
        NINJ_CD[e] -= 1;
    }
    if PEND_T[e] <= 0 {
        return;
    }
    PEND_T[e] -= 1;
    let k = PEND_KIND[e];
    let shuriken = k == M_NAIR || k == M_UAIR || k == M_WALL;
    let hit = if shuriken { find_hit_enemy(boma, e, 200.0) >= 0 } else { MOVE_HIT[e] };
    if hit {
        // 当たった: ここで忍術を使う
        PEND_T[e] = 0;
        use_stock(boma, e);
        return;
    }
    if !shuriken && MOVE_STATUS[e] < 0 {
        // 技が終わっても当たらなかった
        PEND_T[e] = 0;
    } else if shuriken && MOVE_STATUS[e] < 0 && PEND_T[e] > 40 {
        // 手裏剣の技は、技が終わってからも少しだけ待つ
        PEND_T[e] = 40;
    }
    if PEND_T[e] == 0 {
        // 外れた: 忍術は残る。少しの間だけ、忍術の技が出せない
        NINJ_CD[e] = MISS_COOLDOWN;
        effect_on_body(boma, "sys_dash_smoke", 0.5);
    }
}

unsafe fn extra_moves(fighter: &mut L2CFighterCommon, e: usize) {
    let boma = fighter.module_accessor;
    let st = StatusModule::status_kind(boma);
    let prev = PREV_ST[e];
    PREV_ST[e] = st;
    let ready = NINJUTSU_T[e] > 0 && PEND_T[e] == 0 && NINJ_CD[e] == 0;

    // ためた瞬間だけ、ストックの数を、頭の左上・真上・右上の光でキラッと見せる
    if STOCK_SHOW[e] > 0 {
        STOCK_SHOW[e] -= 1;
        if STOCK_SHOW[e] % 8 == 0 {
            let x = PostureModule::pos_x(boma);
            let y = PostureModule::pos_y(boma) + STOCK_LIGHT_HEIGHT;
            let offs: [(f32, f32); 3] = [(-6.0, -1.5), (0.0, 1.5), (6.0, -1.5)];
            for k in 0..(NINJUTSU_T[e].min(MAX_STOCK) as usize) {
                effect_at(boma, "sys_smash_flash", x + offs[k].0, y + offs[k].1, 0.3, Some((0.3, 0.7, 1.0)));
            }
        }
    }

    // 空中ジャンプ: 忍術がたまっていると4回まで。回数ごとに飛ぶ力が弱くなる
    if StatusModule::situation_kind(boma) == *SITUATION_KIND_GROUND {
        AIR_JUMPS[e] = 0;
    }
    let jc = WorkModule::get_int(boma, *FIGHTER_INSTANCE_WORK_ID_INT_JUMP_COUNT);
    let new_jump = st == *FIGHTER_STATUS_KIND_JUMP_AERIAL && (prev != *FIGHTER_STATUS_KIND_JUMP_AERIAL || jc > LAST_JC[e]);
    LAST_JC[e] = jc;
    if new_jump {
        AIR_JUMPS[e] += 1;
        let n = AIR_JUMPS[e];
        if n >= 2 && n <= 4 {
            let f = AIR_JUMP_POWER[(n - 1) as usize];
            KineticModule::mul_speed(boma, &Vector3f { x: 1.0, y: f, z: 1.0 }, *KINETIC_ENERGY_RESERVE_ATTRIBUTE_MAIN);
            effect_at(boma, "sys_smash_flash", PostureModule::pos_x(boma), PostureModule::pos_y(boma), 0.4, Some((0.4, 0.7, 1.0)));
        }
    }
    if NINJUTSU_T[e] > 0 && AIR_JUMPS[e] >= 1 && AIR_JUMPS[e] < 4 && StatusModule::situation_kind(boma) != *SITUATION_KIND_GROUND {
        let max = WorkModule::get_int(boma, *FIGHTER_INSTANCE_WORK_ID_INT_JUMP_COUNT_MAX);
        if WorkModule::get_int(boma, *FIGHTER_INSTANCE_WORK_ID_INT_JUMP_COUNT) >= max {
            WorkModule::set_int(boma, max - 1, *FIGHTER_INSTANCE_WORK_ID_INT_JUMP_COUNT);
            LAST_JC[e] = max - 1;
        }
    }

    // ジャストシールド: 成功したら、弱い手裏剣を敵へ投げ返す（忍術がたまっていると、成功しやすい）
    let guarding = st == *FIGHTER_STATUS_KIND_GUARD_ON || st == *FIGHTER_STATUS_KIND_GUARD || st == *FIGHTER_STATUS_KIND_GUARD_DAMAGE || st == *FIGHTER_STATUS_KIND_GUARD_OFF;
    if st == *FIGHTER_STATUS_KIND_GUARD_ON && prev != *FIGHTER_STATUS_KIND_GUARD_ON {
        GUARD_T[e] = 0;
        PARRY_DONE[e] = false;
    }
    if guarding {
        GUARD_T[e] += 1;
        let real = WorkModule::is_flag(boma, *FIGHTER_STATUS_GUARD_ON_WORK_FLAG_JUST_SHIELD);
        let easy = st == *FIGHTER_STATUS_KIND_GUARD_DAMAGE && prev != *FIGHTER_STATUS_KIND_GUARD_DAMAGE && GUARD_T[e] <= PARRY_EASY_FRAMES;
        if ready && !PARRY_DONE[e] && (real || easy) {
            PARRY_DONE[e] = true;
            use_stock(boma, e);
            let x = PostureModule::pos_x(boma);
            let y = PostureModule::pos_y(boma) + 8.0;
            effect_at(boma, "sys_smash_flash", x, y, 1.2, Some((0.6, 0.9, 1.0)));
            let i = nearest_enemy(boma, e, x, y, 400.0);
            let base = if let Some((tx, ty)) = body_pos(i) { (ty - y).atan2(tx - x) } else if PostureModule::lr(boma) > 0.0 { 0.0 } else { std::f32::consts::PI };
            for k in 0..5 {
                let a = base + ((k as f32) - 2.0) * 10.0f32.to_radians();
                if let Some(s) = spawn_shuriken(fighter, e, x, y, a.cos() * 4.0, a.sin() * 4.0, 0.0, 0.7, 40, SH_STRAIGHT, FX_NONE) {
                    SH_POWER[s] = JAB_POWER_MUL * 2.0;
                }
            }
        }
    } else {
        PARRY_DONE[e] = false;
    }

    // 壁張りつき: A を押すと、壁と反対側の前・斜め上・斜め下へ手裏剣を3枚
    if ready && (st == *FIGHTER_STATUS_KIND_ATTACH_WALL || st == *FIGHTER_STATUS_KIND_ATTACH_WALL_WAIT)
        && ControlModule::check_button_trigger(boma, *CONTROL_PAD_BUTTON_ATTACK)
    {
        let x = PostureModule::pos_x(boma);
        let y = PostureModule::pos_y(boma) + 8.0;
        // 右に壁があれば左へ、なければ右へ投げる
        let right_wall = {
            let from = Vector2f { x, y };
            let dir = Vector2f { x: 14.0, y: 0.0 };
            (GroundModule::ray_check(boma, &from, &dir, true) as u64) != 0
        };
        let dir: f32 = if right_wall { -1.0 } else { 1.0 };
        // 一番近い敵へ向けて、6枚を扇形に投げる（少し追いかける）
        let i = nearest_enemy(boma, e, x, y, 400.0);
        let base = if let Some((tx, ty)) = body_pos(i) { (ty - y).atan2(tx - x) } else if dir > 0.0 { 0.0 } else { std::f32::consts::PI };
        for k in 0..6 {
            let a = base + ((k as f32) - 2.5) * 6.0f32.to_radians();
            if let Some(s) = spawn_shuriken(fighter, e, x + dir * 6.0, y, a.cos() * 4.5, a.sin() * 4.5, 0.7, 1.2, 60, SH_HOMING, FX_NONE) {
                SH_LOCK_TARGET[s] = i;
            }
        }
        // 当たったら忍術を使う
        PEND_T[e] = 60;
        PEND_KIND[e] = M_WALL;
    }

    // 縛りの術: 光の鎖でつないだ敵を、ゆっくり引き寄せる。離れすぎると強く引き戻す
    if CHAIN_T[e] > 0 {
        CHAIN_T[e] -= 1;
        match fighter_at(CHAIN_TGT[e]) {
            Some(t) => {
                let gx = PostureModule::pos_x(boma);
                let gy = PostureModule::pos_y(boma) + 8.0;
                let tx = PostureModule::pos_x(t);
                let ty = PostureModule::pos_y(t) + 8.0;
                let dx = gx - tx;
                let dy = gy - ty;
                let d = (dx * dx + dy * dy).sqrt().max(0.01);
                let _ = (CHAIN_PULL_NEAR, CHAIN_NEAR_FROM);
                if d > 12.0 {
                    // ゆっくり引き寄せる。離れすぎた分だけ強く引き戻す（最初の形を少し弱くしたもの）
                    let mut p = CHAIN_PULL;
                    if d > CHAIN_MAX_DIST {
                        p += (d - CHAIN_MAX_DIST) * CHAIN_FAR_MUL;
                    }
                    let p = p.min(d - 12.0);
                    let grounded = StatusModule::situation_kind(t) == *SITUATION_KIND_GROUND;
                    // 地上にいる敵は横だけ引っぱる（宙に浮かないように）
                    let py = if grounded { 0.0 } else { dy / d * p };
                    PostureModule::add_pos(t, &Vector3f { x: dx / d * p, y: py, z: 0.0 });
                    // 地上にいたのに足元に地面がなくなったら、落ちる状態にする（崖の外で浮かないように）
                    if grounded && !ground_below(boma, PostureModule::pos_x(t), PostureModule::pos_y(t), 4.0) {
                        StatusModule::change_status_force(t, *FIGHTER_STATUS_KIND_FALL, false);
                    }
                }
                // 鎖の見た目: ゲッコウガと敵の間に、光の点を並べる
                if CHAIN_T[e] % 3 == 0 {
                    for k in 1..6 {
                        let f = k as f32 / 6.0;
                        effect_at(boma, "sys_smash_flash", tx + dx * f, ty + dy * f, 0.15, Some((0.7, 0.5, 1.0)));
                    }
                }
                if CHAIN_T[e] == 0 {
                    effect_at(boma, "sys_smash_flash", tx, ty, 0.6, Some((0.7, 0.5, 1.0)));
                }
            }
            None => {
                CHAIN_T[e] = 0;
            }
        }
    }

    // 下強の板: しばらくしたら片付ける
    if BOARD_T[e] > 0 {
        BOARD_T[e] -= 1;
        if BOARD_T[e] == 0 {
            for id in [BOARD_ID[e], BOARD_PARENT[e]].iter() {
                if *id != 0 && sv_battle_object::is_active(*id) {
                    ArticleModule::remove_exist_object_id(boma, *id);
                }
            }
            BOARD_ID[e] = 0;
            BOARD_PARENT[e] = 0;
        }
    }
}

/// 下強: 切りふだの板（畳）を、敵の足元に出してみる
///   畳は「切りふだ用の分身」から出る部品なので、分身を出して、そこから畳を出す（実験的）
unsafe fn try_board(boma: *mut app::BattleObjectModuleAccessor, e: usize, x: f32, y: f32) {
    if BOARD_T[e] > 0 {
        return;
    }
    let ret = ArticleModule::generate_article(boma, *FIGHTER_GEKKOUGA_GENERATE_ARTICLE_GEKKOUGAS, false, -1);
    if ret == 0 {
        return;
    }
    let pid = Article::get_battle_object_id(ret as *mut app::Article) as u32;
    if !sv_battle_object::is_active(pid) {
        return;
    }
    let pb = sv_battle_object::module_accessor(pid);
    if pb.is_null() {
        return;
    }
    // 分身そのものは見えないようにする
    VisibilityModule::set_whole(pb, false);
    BOARD_PARENT[e] = pid;
    BOARD_T[e] = 60;
    let tret = ArticleModule::generate_article(pb, *WEAPON_GEKKOUGA_GEKKOUGAS_GENERATE_ARTICLE_TATAMI, false, -1);
    if tret == 0 {
        return;
    }
    let tid = Article::get_battle_object_id(tret as *mut app::Article) as u32;
    if !sv_battle_object::is_active(tid) {
        return;
    }
    let tb = sv_battle_object::module_accessor(tid);
    if tb.is_null() {
        return;
    }
    PostureModule::set_pos(tb, &Vector3f { x, y, z: 0.0 });
    BOARD_ID[e] = tid;
}

// ---------------------------------------------------------------
// 横アピール: 火遁の術
//   20フレーム後に、小さな赤い光が地面に沿って滑っていく。止まったら地雷として残る
//   光の上の見えない線に敵が触れるか、もう一度横アピールを押すと、ピカッと光ってから火柱
// ---------------------------------------------------------------
/// 地面の高さ（見つからなければ None）
unsafe fn ground_y_at(boma: *mut app::BattleObjectModuleAccessor, x: f32, y: f32) -> Option<f32> {
    let from = Vector2f { x, y: y + 10.0 };
    let dir = Vector2f { x: 0.0, y: -30.0 };
    let mut hit = Vector2f { x: 0.0, y: 0.0 };
    if GroundModule::ray_check_hit_pos(boma, &from, &dir, &mut hit, true) {
        Some(hit.y)
    } else {
        None
    }
}

unsafe fn fire_detonate(boma: *mut app::BattleObjectModuleAccessor, e: usize) {
    FIRE_STATE[e] = FIRE_FLASH;
    FIRE_T[e] = FIRE_FLASH_WAIT;
    // 敵を見つけたときのように、ピカッと光る
    effect_at(boma, "sys_smash_flash", FIRE_X[e], FIRE_Y[e] + 6.0, 1.2, Some((1.0, 1.0, 1.0)));
}

unsafe fn update_fire(fighter: &mut L2CFighterCommon, e: usize) {
    let boma = fighter.module_accessor;
    let st = FIRE_STATE[e];
    if st == FIRE_NONE {
        return;
    }
    // 光が出ている間に横アピールを押したら、その瞬間に起爆
    if st == FIRE_MOVE || st == FIRE_MINE {
        if ControlModule::check_button_trigger(boma, *CONTROL_PAD_BUTTON_APPEAL_S_L)
            || ControlModule::check_button_trigger(boma, *CONTROL_PAD_BUTTON_APPEAL_S_R)
        {
            fire_detonate(boma, e);
            return;
        }
    }
    match st {
        FIRE_WAIT => {
            FIRE_T[e] -= 1;
            if FIRE_T[e] <= 0 {
                let x = PostureModule::pos_x(boma) + FIRE_DIR[e] * 10.0;
                let y = PostureModule::pos_y(boma);
                FIRE_X[e] = x;
                FIRE_Y[e] = ground_y_at(boma, x, y).unwrap_or(y);
                FIRE_STATE[e] = FIRE_MOVE;
                FIRE_T[e] = FIRE_TRAVEL;
                effect_at(boma, "sys_smash_flash", FIRE_X[e], FIRE_Y[e] + 2.0, 0.5, Some((1.0, 0.2, 0.1)));
            }
        }
        FIRE_MOVE | FIRE_MINE => {
            if st == FIRE_MOVE {
                // 地面に沿って滑る。崖や壁に着いたら、そこで止まる
                let nx = FIRE_X[e] + FIRE_DIR[e] * FIRE_SPEED;
                let wall = {
                    let from = Vector2f { x: FIRE_X[e], y: FIRE_Y[e] + 3.0 };
                    let dir = Vector2f { x: FIRE_DIR[e] * FIRE_SPEED * 2.0, y: 0.0 };
                    (GroundModule::ray_check(boma, &from, &dir, true) as u64) != 0
                };
                let gy = ground_y_at(boma, nx, FIRE_Y[e]);
                FIRE_T[e] -= 1;
                if wall || gy.is_none() || FIRE_T[e] <= 0 {
                    FIRE_STATE[e] = FIRE_MINE;
                    FIRE_T[e] = FIRE_MINE_LIFE;
                } else {
                    FIRE_X[e] = nx;
                    FIRE_Y[e] = gy.unwrap();
                }
                if FIRE_T[e] % 3 == 0 {
                    effect_at(boma, "sys_smash_flash", FIRE_X[e], FIRE_Y[e] + 1.5, 0.3, Some((1.0, 0.15, 0.1)));
                }
            } else {
                FIRE_T[e] -= 1;
                if FIRE_T[e] % 12 == 0 {
                    effect_at(boma, "sys_smash_flash", FIRE_X[e], FIRE_Y[e] + 1.5, 0.35, Some((1.0, 0.15, 0.1)));
                }
                if FIRE_T[e] <= 0 {
                    FIRE_STATE[e] = FIRE_NONE;
                    effect_at(boma, "sys_dash_smoke", FIRE_X[e], FIRE_Y[e], 0.6, None);
                    return;
                }
            }
            // 光の上へ伸びる見えない線に、敵が触れたら起爆
            for i in 0..fighter_count() {
                let t = match fighter_at(i) {
                    Some(t) => t,
                    None => continue,
                };
                if !is_enemy(boma, e, i, t) {
                    continue;
                }
                let tx = PostureModule::pos_x(t);
                let ty = PostureModule::pos_y(t);
                if (tx - FIRE_X[e]).abs() < FIRE_LINE_HALF && ty > FIRE_Y[e] - 4.0 && ty < FIRE_Y[e] + FIRE_LINE_HEIGHT {
                    fire_detonate(boma, e);
                    return;
                }
            }
        }
        FIRE_FLASH => {
            FIRE_T[e] -= 1;
            if FIRE_T[e] <= 0 {
                FIRE_STATE[e] = FIRE_PILLAR;
                FIRE_T[e] = 0;
                FIRE_HITS[e] = 0;
            }
        }
        _ => {
            // 火柱: 最初に大きな一撃、そのあと連続ダメージ、最後にまあまあ強く吹っ飛ばす。その間、近くの敵を吸い込む
            let (x, y) = (FIRE_X[e], FIRE_Y[e]);
            let cy = y + FIRE_LINE_HEIGHT * 0.4;
            for i in 0..fighter_count() {
                let t = match fighter_at(i) {
                    Some(t) => t,
                    None => continue,
                };
                if !is_enemy(boma, e, i, t) {
                    continue;
                }
                let dx = x - PostureModule::pos_x(t);
                let dy = cy - (PostureModule::pos_y(t) + 8.0);
                let d = (dx * dx + dy * dy).sqrt();
                if d < FIRE_PULL_RANGE && d > 2.0 {
                    let p = FIRE_PULL_POWER.min(d);
                    PostureModule::add_pos(t, &Vector3f { x: dx / d * p, y: dy / d * p * 0.5, z: 0.0 });
                }
            }
            if FIRE_T[e] % 5 == 0 {
                // 高さ2倍。上へいくほど、ほんの少しずつ小さく
                for k in 0..5 {
                    effect_at(boma, "sys_hit_fire", x, y + 4.0 + k as f32 * 15.0, 1.4 - k as f32 * 0.06, None);
                }
            }
            if FIRE_T[e] % FIRE_MULTI_EVERY == 0 {
                let n = FIRE_HITS[e];
                if n == 0 {
                    effect_at(boma, "sys_bomb_a", x, cy, 1.0, Some((1.0, 0.4, 0.1)));
                    remote_attack(fighter, e, x, cy, FIRE_FIRST_DAMAGE, 90, 0, 20, FIRE_PILLAR_SIZE, 0, "collision_attr_fire", *COLLISION_SOUND_ATTR_FIRE);
                    remote_attack(fighter, e, x, cy + FIRE_PILLAR_SIZE * 1.8, FIRE_FIRST_DAMAGE, 90, 0, 20, FIRE_PILLAR_SIZE, 0, "collision_attr_fire", *COLLISION_SOUND_ATTR_FIRE);
                } else if n <= FIRE_MULTI_COUNT {
                    remote_attack(fighter, e, x, cy, FIRE_MULTI_DAMAGE, 90, 0, 15, FIRE_PILLAR_SIZE, 0, "collision_attr_fire", *COLLISION_SOUND_ATTR_FIRE);
                    remote_attack(fighter, e, x, cy + FIRE_PILLAR_SIZE * 1.8, FIRE_MULTI_DAMAGE, 90, 0, 15, FIRE_PILLAR_SIZE, 0, "collision_attr_fire", *COLLISION_SOUND_ATTR_FIRE);
                } else {
                    effect_at(boma, "sys_bomb_b", x, cy + 10.0, 1.2, Some((1.0, 0.4, 0.1)));
                    remote_attack(fighter, e, x, cy, FIRE_FINAL_DAMAGE, 80, 85, 60, FIRE_PILLAR_SIZE, 0, "collision_attr_fire", *COLLISION_SOUND_ATTR_FIRE);
                    remote_attack(fighter, e, x, cy + FIRE_PILLAR_SIZE * 1.8, FIRE_FINAL_DAMAGE, 80, 85, 60, FIRE_PILLAR_SIZE, 0, "collision_attr_fire", *COLLISION_SOUND_ATTR_FIRE);
                    FIRE_STATE[e] = FIRE_NONE;
                    return;
                }
                FIRE_HITS[e] += 1;
            }
            FIRE_T[e] += 1;
        }
    }
}

// ---------------------------------------------------------------
// 忍術の下回避: みがわり人形
// ---------------------------------------------------------------
unsafe fn remove_doll(boma: *mut app::BattleObjectModuleAccessor, e: usize) {
    let id = DOLL_ID[e];
    DOLL_ID[e] = 0;
    if id != 0 && sv_battle_object::is_active(id) {
        let ib = sv_battle_object::module_accessor(id);
        if !ib.is_null() {
            effect_at(boma, "sys_dash_smoke", PostureModule::pos_x(ib), PostureModule::pos_y(ib) + 4.0, 1.5, None);
            effect_at(boma, "sys_smash_flash", PostureModule::pos_x(ib), PostureModule::pos_y(ib) + 6.0, 0.8, None);
        }
        if !ITEM_MANAGER.is_null() {
            ItemManager::remove_item_from_id(ITEM_MANAGER, id);
        }
    }
}

unsafe fn spawn_doll(boma: *mut app::BattleObjectModuleAccessor, e: usize) {
    if DOLL_ID[e] != 0 {
        remove_doll(boma, e);
    }
    if ItemModule::is_have_item(boma, 0) {
        return;
    }
    ItemModule::have_item(boma, app::ItemKind(*ITEM_KIND_DOLL), 0, 0, false, false);
    if !ItemModule::is_have_item(boma, 0) {
        return;
    }
    let id = ItemModule::get_have_item_id(boma, 0) as u32;
    ItemModule::drop_item(boma, 0.0, 0.0, 0);
    if ItemModule::is_have_item(boma, 0) {
        ItemModule::eject_have_item(boma, 0, false, false);
    }
    if id == 0 || !sv_battle_object::is_active(id) {
        return;
    }
    let ib = sv_battle_object::module_accessor(id);
    if ib.is_null() {
        return;
    }
    let lr = PostureModule::lr(boma);
    let x = PostureModule::pos_x(boma) + lr * 10.0;
    let y = PostureModule::pos_y(boma) + 2.0;
    PostureModule::set_pos(ib, &Vector3f { x, y, z: 0.0 });
    KineticModule::clear_speed_all(ib);
    DOLL_ID[e] = id;
    DOLL_AGE[e] = 0;
    DOLL_HPV[e] = DOLL_HP;
    DOLL_MODE[e] = DOLL_CHASE;
    DOLL_T[e] = 0;
    DOLL_DIR[e] = lr;
    DOLL_VY[e] = 0.0;
    DOLL_AIR[e] = false;
    DOLL_SETX[e] = x;
    effect_at(boma, "sys_dash_smoke", x, y + 4.0, 1.5, None);
}

/// 人形の足元（下 len の範囲）に地面があるか
unsafe fn ground_below(boma: *mut app::BattleObjectModuleAccessor, x: f32, y: f32, len: f32) -> bool {
    let from = Vector2f { x, y: y + 2.0 };
    let dir = Vector2f { x: 0.0, y: -len };
    (GroundModule::ray_check(boma, &from, &dir, true) as u64) != 0
}

unsafe fn update_doll(fighter: &mut L2CFighterCommon, e: usize) {
    let boma = fighter.module_accessor;
    let id = DOLL_ID[e];
    if id == 0 {
        return;
    }
    if !sv_battle_object::is_active(id) {
        DOLL_ID[e] = 0;
        return;
    }
    let ib = sv_battle_object::module_accessor(id);
    if ib.is_null() {
        DOLL_ID[e] = 0;
        return;
    }
    DOLL_AGE[e] += 1;
    if DOLL_AGE[e] >= DOLL_LIFE {
        remove_doll(boma, e);
        return;
    }
    let x = PostureModule::pos_x(ib);
    let y = PostureModule::pos_y(ib);

    // 殴られた: 人形に横向きの勢いがついていたら、吹っ飛ばされたとみなす
    //   （こちらは位置を直接動かしているだけなので、勢いがつくのは殴られたときだけ）
    let sx = KineticModule::get_sum_speed_x(ib, *KINETIC_ENERGY_RESERVE_ATTRIBUTE_MAIN);
    if DOLL_MODE[e] != DOLL_HURT && DOLL_AGE[e] > 2 && (sx.abs() > DOLL_HURT_SPEED || (x - DOLL_SETX[e]).abs() > 4.0) {
        DOLL_HPV[e] -= 1;
        effect_at(boma, "sys_hit_normal_s", x, y + 6.0, 1.0, None);
        if DOLL_HPV[e] <= 0 {
            remove_doll(boma, e);
            return;
        }
        DOLL_MODE[e] = DOLL_HURT;
        DOLL_T[e] = 40;
    }

    // 目標: 一番近い敵
    let target = nearest_enemy(boma, e, x, y + 6.0, 1000.0);
    let tpos = body_pos(target);
    let mut dx = 0.0;
    match DOLL_MODE[e] {
        DOLL_HURT => {
            // 吹っ飛んでいる間は、ゲームにまかせる
            DOLL_T[e] -= 1;
            if DOLL_T[e] <= 0 {
                DOLL_MODE[e] = DOLL_CHASE;
            }
            DOLL_SETX[e] = x;
            DOLL_AIR[e] = true;
            DOLL_VY[e] = 0.0;
            return;
        }
        DOLL_CHASE => {
            if let Some((tx, ty)) = tpos {
                DOLL_DIR[e] = if tx >= x { 1.0 } else { -1.0 };
                let ddx = tx - x;
                let ddy = ty - (y + 6.0);
                if ddx * ddx + ddy * ddy < 16.0 * 16.0 {
                    // 敵に触れた: さらにクルクル回ってから突撃
                    DOLL_MODE[e] = DOLL_WINDUP;
                    DOLL_T[e] = DOLL_WINDUP_FRAMES;
                } else {
                    dx = DOLL_DIR[e] * DOLL_SPEED;
                }
            }
            DOLL_ROT[e] += DOLL_SPIN;
        }
        DOLL_WINDUP => {
            DOLL_ROT[e] += DOLL_SPIN * 3.0;
            DOLL_T[e] -= 1;
            if DOLL_T[e] <= 0 {
                DOLL_MODE[e] = DOLL_DASH;
                DOLL_T[e] = 24;
                if let Some((tx, _)) = tpos {
                    DOLL_DIR[e] = if tx >= x { 1.0 } else { -1.0 };
                }
            }
        }
        _ => {
            // 突撃
            DOLL_ROT[e] += DOLL_SPIN * 3.0;
            dx = DOLL_DIR[e] * DOLL_DASH_SPEED;
            if DOLL_T[e] % 6 == 0 {
                remote_attack(fighter, e, x, y + 6.0, DOLL_DAMAGE, 361, 40, 30, 8.0, 0, "collision_attr_normal", *COLLISION_SOUND_ATTR_PUNCH);
            }
            DOLL_T[e] -= 1;
            if DOLL_T[e] <= 0 {
                DOLL_MODE[e] = DOLL_CHASE;
            }
        }
    }

    // 段差や谷間は、跳ねて飛び越える
    let mut nx = x + dx;
    let mut ny = y;
    if !DOLL_AIR[e] && dx != 0.0 {
        let ahead = x + DOLL_DIR[e] * 10.0;
        let wall = {
            let from = Vector2f { x, y: y + 4.0 };
            let dir = Vector2f { x: DOLL_DIR[e] * 10.0, y: 0.0 };
            (GroundModule::ray_check(boma, &from, &dir, true) as u64) != 0
        };
        if wall || !ground_below(boma, ahead, y, 30.0) {
            DOLL_AIR[e] = true;
            DOLL_VY[e] = DOLL_JUMP;
        }
    }
    if DOLL_AIR[e] {
        ny = y + DOLL_VY[e];
        DOLL_VY[e] -= DOLL_GRAVITY;
        if DOLL_VY[e] < 0.0 && ground_below(boma, nx, ny - DOLL_LIFT, 3.0) {
            DOLL_AIR[e] = false;
            DOLL_VY[e] = 0.0;
        }
        if DOLL_VY[e] < -4.0 {
            DOLL_VY[e] = -4.0;
        }
    } else {
        // 地面の高さを調べて、少し浮かせて置く（埋まって見えないように）
        let from = Vector2f { x: nx, y: y + 10.0 };
        let dir = Vector2f { x: 0.0, y: -16.0 };
        let mut hit = Vector2f { x: 0.0, y: 0.0 };
        if GroundModule::ray_check_hit_pos(boma, &from, &dir, &mut hit, true) {
            ny = hit.y + DOLL_LIFT;
        } else {
            // 足元に地面がない（落ちている）
            DOLL_AIR[e] = true;
            DOLL_VY[e] = 0.0;
        }
    }
    if nx.is_nan() {
        nx = x;
    }
    PostureModule::set_pos(ib, &Vector3f { x: nx, y: ny, z: 0.0 });
    KineticModule::clear_speed_all(ib);
    // クルクル回る: 回転を指定しつつ、数フレームごとに向きを反対にする（回転が効かなくても回って見えるように）
    let spin_every = if DOLL_MODE[e] == DOLL_CHASE { DOLL_FLIP_EVERY * 2 } else { DOLL_FLIP_EVERY };
    // 体の根元の骨を回す（向きの指定がゲームに上書きされても、骨の回転は残ることがある）
    ModelModule::set_joint_rotate(
        ib,
        Hash40::new("rot"),
        &Vector3f { x: 0.0, y: DOLL_ROT[e], z: 0.0 },
        app::MotionNodeRotateCompose { _address: *MOTION_NODE_ROTATE_COMPOSE_AFTER as u8 },
        app::MotionNodeRotateOrder { _address: *MOTION_NODE_ROTATE_ORDER_XYZ as u8 },
    );
    if DOLL_USE_FLIP && DOLL_AGE[e] % spin_every == 0 {
        let lr = -PostureModule::lr(ib);
        PostureModule::set_lr(ib, lr);
        PostureModule::update_rot_y_lr(ib);
    }
    PostureModule::set_rot(ib, &Vector3f { x: 0.0, y: DOLL_ROT[e], z: 0.0 }, 0);
    DOLL_SETX[e] = nx;
}

// ---------------------------------------------------------------
// 前投げ: 泡で包んで、その場に止める（追撃のチャンス）
// ---------------------------------------------------------------
unsafe fn start_bubble(boma: *mut app::BattleObjectModuleAccessor, e: usize, i: i32) {
    let t = match fighter_at(i) {
        Some(t) => t,
        None => return,
    };
    let v = i as usize;
    BUB_LEFT[v] = BUBBLE_FRAMES;
    BUB_BY[v] = e;
    BUB_POS[v] = (PostureModule::pos_x(t), PostureModule::pos_y(t));
    let (x, y) = (BUB_POS[v].0, BUB_POS[v].1 + 8.0);
    // 泡のエフェクトは、止める敵の体につける（ゲッコウガの動きが変わっても消えないように）
    for k in 0..BUBBLE_EFFECTS.len() {
        BUB_EFF[v][k] = bubble_effect(t, BUBBLE_EFFECTS[k]);
    }
    effect_at(boma, "sys_smash_flash", x, y, 1.2, Some((0.5, 0.8, 1.0)));
}

unsafe fn bubble_effect(t: *mut app::BattleObjectModuleAccessor, name: &str) -> u32 {
    let zero = Vector3f { x: 0.0, y: 0.0, z: 0.0 };
    let h = EffectModule::req_on_joint(t, Hash40::new(name), Hash40::new("hip"), &zero, &zero, BUBBLE_SCALE, &zero, &zero, false, 0, 0, 0) as u32;
    if name == "sys_shield" && h != 0 {
        // シールドの泡を、水色にする
        EffectModule::set_rgb(t, h, 0.3, 0.7, 1.0);
    }
    h
}

/// 泡の中の敵を止めておく（ゲッコウガの処理で呼ぶ）
unsafe fn update_bubble(boma: *mut app::BattleObjectModuleAccessor, e: usize, v: usize, t: *mut app::BattleObjectModuleAccessor) {
    if BUB_LEFT[v] <= 0 || BUB_BY[v] != e {
        return;
    }
    BUB_LEFT[v] -= 1;
    let age = BUBBLE_FRAMES - BUB_LEFT[v];
    // 泡のエフェクトは、少し広がったところで止める（泡に見えるように）。消えてしまったら出し直す
    for k in 0..BUBBLE_EFFECTS.len() {
        let h = BUB_EFF[v][k];
        if BUB_LEFT[v] > 0 && (h == 0 || !EffectModule::is_exist_effect(t, h)) && age % 4 == 0 {
            BUB_EFF[v][k] = bubble_effect(t, BUBBLE_EFFECTS[k]);
        } else if h != 0 && age % 4 == 2 && k != 0 {
            EffectModule::set_rate(t, h, 0.0);
        }
    }
    if BUB_LEFT[v] > 0 {
        // その場に止めて、動きも止め、何もできなくする
        PostureModule::set_pos(t, &Vector3f { x: BUB_POS[v].0, y: BUB_POS[v].1, z: 0.0 });
        KineticModule::clear_speed_all(t);
        MotionModule::set_rate(t, 0.0);
        lock_actions(t);
    } else {
        // 泡が割れる
        MotionModule::set_rate(t, 1.0);
        for k in 0..BUBBLE_EFFECTS.len() {
            if BUB_EFF[v][k] != 0 {
                EffectModule::kill(t, BUB_EFF[v][k], false, false);
                BUB_EFF[v][k] = 0;
            }
        }
        let (x, y) = (BUB_POS[v].0, BUB_POS[v].1 + 8.0);
        effect_at(boma, "sys_hit_aqua", x, y, 1.5, None);
    }
}

// ---------------------------------------------------------------
// 上スマ: 水の玉をばらまく（アイスカービィの上スマと同じしくみ）
// ---------------------------------------------------------------
unsafe fn rand01() -> f32 {
    RAND_STATE = RAND_STATE.wrapping_mul(1103515245).wrapping_add(12345);
    ((RAND_STATE >> 16) & 0x7FFF) as f32 / 32767.0
}

unsafe fn update_water_balls(fighter: &mut L2CFighterCommon, e: usize) {
    let boma = fighter.module_accessor;
    // 出す予定の玉を、少しずつ出す
    if USMASH_LEFT[e] > 0 {
        USMASH_T[e] -= 1;
        if USMASH_T[e] <= 0 {
            USMASH_T[e] = USMASH_BALL_GAP;
            let k = USMASH_BALLS - USMASH_LEFT[e]; // 0〜11
            USMASH_LEFT[e] -= 1;
            let x = PostureModule::pos_x(boma);
            let y = PostureModule::pos_y(boma) + USMASH_HEIGHT;
            let vy = USMASH_SPEED_Y_MIN + rand01() * (USMASH_SPEED_Y_MAX - USMASH_SPEED_Y_MIN);
            let half = USMASH_BALLS / 2;
            let i = nearest_enemy(boma, e, x, y, 400.0);
            let vx = if k % 2 == 1 && body_pos(i).is_some() {
                // 一番近い敵の方へ（落ちてくるまでの時間で割って、届く速さにする）＋少しばらつき
                let (tx, _) = body_pos(i).unwrap();
                let flight = 2.0 * vy / WBALL_GRAVITY;
                ((tx - x) / flight).clamp(-3.0, 3.0) + (rand01() * 2.0 - 1.0) * USMASH_AIM_RAND
            } else {
                // 今まで通り、ばらまく
                let j = k / 2;
                let side = (j as f32 - (half - 1) as f32 / 2.0) * 0.8;
                side * USMASH_SPREAD_X + (rand01() * 2.0 - 1.0) * USMASH_SPREAD_RAND
            };
            if let Some(n) = WB_ON[e].iter().position(|&on| !on) {
                WB_ON[e][n] = true;
                WB_X[e][n] = x;
                WB_Y[e][n] = y;
                WB_VX[e][n] = vx;
                WB_VY[e][n] = vy;
                WB_AGE[e][n] = 0;
                effect_at(boma, "sys_smash_flash", x, y, 0.6, Some((0.2, 0.6, 1.0)));
            }
        }
    }
    for k in 0..WBALL_COUNT {
        if !WB_ON[e][k] {
            continue;
        }
        WB_AGE[e][k] += 1;
        WB_VY[e][k] -= WBALL_GRAVITY;
        let from = Vector2f { x: WB_X[e][k], y: WB_Y[e][k] };
        // 地面・天井・壁で跳ね返る
        let vdir = Vector2f { x: 0.0, y: WB_VY[e][k] };
        if (GroundModule::ray_check(boma, &from, &vdir, true) as u64) != 0 {
            WB_VY[e][k] = -WB_VY[e][k] * WBALL_BOUNCE;
        }
        let hdir = Vector2f { x: WB_VX[e][k], y: 0.0 };
        if (GroundModule::ray_check(boma, &from, &hdir, true) as u64) != 0 {
            WB_VX[e][k] = -WB_VX[e][k] * WBALL_BOUNCE;
        }
        WB_X[e][k] += WB_VX[e][k];
        WB_Y[e][k] += WB_VY[e][k];
        let (x, y) = (WB_X[e][k], WB_Y[e][k]);
        if WB_AGE[e][k] % 2 == 0 {
            effect_at(boma, "sys_smash_flash", x, y, 0.35, Some((0.2, 0.6, 1.0)));
        }
        // 敵に当たるか、時間切れで破裂
        let hit = WB_AGE[e][k] >= WBALL_LIFE || nearest_enemy(boma, e, x, y, WBALL_HIT_RADIUS) >= 0;
        if hit {
            WB_ON[e][k] = false;
            effect_at(boma, "sys_hit_aqua", x, y, 0.9, Some((0.6, 1.0, 1.0)));
            effect_at(boma, "sys_hit_ice", x, y, 0.9, Some((0.6, 1.0, 1.0)));
            remote_attack(fighter, e, x, y, WBALL_DAMAGE, 361, 60, 20, WBALL_BURST_SIZE, 0, "collision_attr_normal", *COLLISION_SOUND_ATTR_WATER);
        }
    }
}

// ---------------------------------------------------------------
// 下B: 回復の音を鳴らしながら 25% 回復（たべものは使わない）
// ---------------------------------------------------------------
unsafe fn start_heal(fighter: &mut L2CFighterCommon, e: usize) {
    let boma = fighter.module_accessor;
    let d = DamageModule::damage(boma, 0);
    let heal = HEAL_TOTAL.min(d);
    if heal > 0.0 {
        DamageModule::add_damage(boma, -heal, 0);
    }
    PREV_DAMAGE[e] = d - heal;
    // 回復の音（名前の候補をいくつか鳴らす。ゲームにない名前は、鳴らないだけ）
    for name in HEAL_SOUNDS.iter() {
        macros::PLAY_SE(fighter, Hash40::new(name));
    }
    effect_on_body(boma, "sys_hit_aqua", 1.0);
    effect_on_body(boma, "sys_smash_flash", 1.0);
}

// ---------------------------------------------------------------
// 手裏剣（本物の手裏剣を出して、位置を毎フレーム動かす）
// ---------------------------------------------------------------

/// 手裏剣を同時に出せる数（ゲームの上限を、この数に広げる）
const SHURIKEN_LIMIT: i32 = 16;
const MAX_SH: usize = 24;

// 手裏剣の動き方
const SH_STRAIGHT: i32 = 0; // まっすぐ飛ぶ
const SH_HOVER: i32 = 1; //    少し上がってから、敵を狙って飛ぶ
const SH_HOMING: i32 = 2; //   敵を追いかける
const SH_LINGER: i32 = 3; //   少し飛んで止まり、残って敵を吸い込む
const SH_BOOMER: i32 = 4; //   行って戻ってくる（戻るとき敵を引き寄せる）
const SH_SPIRAL: i32 = 5; //   出た場所を中心に、回りながら広がる

// 手裏剣の効果
const FX_NONE: i32 = 0;
const FX_POISON: i32 = 1; // 当たった敵が毒になる
const FX_LAUNCH: i32 = 2; // 当たると連続ヒットして、高く打ち上げる
const FX_TRAP: i32 = 3; //   触れた敵に連続ヒットして、消える

/// 弱: 何フレームごとに1枚出すか、1回の弱で最大何枚か
const JAB_EVERY: i32 = 5;
const JAB_SPREAD_DEG: f32 = 12.0; // 弱の手裏剣の向きのばらつき（度）
/// 上強: 浮かぶ時間・上がる速さ・狙って飛ぶ速さ
const HOVER_FRAMES: i32 = 20;
const HOVER_RISE: f32 = 0.6;
const HOVER_SHOT_SPEED: f32 = 3.5;
/// 最大溜めの B: 止まるまでの時間、残る時間、吸い込む範囲・強さ、触れたとみなす距離
const LINGER_TRAVEL: i32 = 25;
const LINGER_LIFE: i32 = 420;
const PULL_RANGE: f32 = 55.0;
const PULL_POWER: f32 = 0.8;
const TOUCH_RANGE: f32 = 12.0;
/// 最大溜めの B: 触れた敵に当てる回数（16回 × 5フレーム）
const LINGER_HITS: i32 = 16;
/// B（溜め途中）の毒: 回数・間隔・1回のダメージ（20回 × 30フレーム = 10秒）
const POISON_COUNT: i32 = 20;
const POISON_INTERVAL: i32 = 30;
const POISON_DAMAGE: f32 = 1.0;

static mut SH_ID: [u32; MAX_SH] = [0; MAX_SH];
static mut SH_OWNER: [usize; MAX_SH] = [0; MAX_SH];
static mut SH_X: [f32; MAX_SH] = [0.0; MAX_SH];
static mut SH_Y: [f32; MAX_SH] = [0.0; MAX_SH];
static mut SH_VX: [f32; MAX_SH] = [0.0; MAX_SH];
static mut SH_VY: [f32; MAX_SH] = [0.0; MAX_SH];
static mut SH_SPEED: [f32; MAX_SH] = [0.0; MAX_SH];
static mut SH_SCALE: [f32; MAX_SH] = [1.0; MAX_SH];
static mut SH_T: [i32; MAX_SH] = [0; MAX_SH]; // 出てからのフレーム
static mut SH_LIFE: [i32; MAX_SH] = [0; MAX_SH];
static mut SH_MODE: [i32; MAX_SH] = [0; MAX_SH];
static mut SH_FX: [i32; MAX_SH] = [0; MAX_SH];
static mut SH_CONTROL: [bool; MAX_SH] = [true; MAX_SH]; // こちらで位置を動かすか（B の手裏剣は、最初はゲームまかせ）
static mut SH_VIRTUAL: [bool; MAX_SH] = [false; MAX_SH]; // 本物の手裏剣が消えたあと、光だけで効果を続けているか
static mut SH_DONE: [bool; MAX_SH] = [false; MAX_SH]; // もう効果を出したか
static mut SH_HITS: [i32; MAX_SH] = [0; MAX_SH]; // 連続ヒットの残り回数
static mut SH_HIT_T: [i32; MAX_SH] = [0; MAX_SH];
static mut SH_TARGET: [i32; MAX_SH] = [-1; MAX_SH]; // 連続ヒット中の敵
static mut SH_CHARGE: [f32; MAX_SH] = [0.0; MAX_SH];
static mut SH_LOCK_TARGET: [i32; MAX_SH] = [-1; MAX_SH]; // 追いかける敵を決めておく（-1 = 一番近い敵）
static mut SH_TOUCH_DMG: [f32; MAX_SH] = [0.0; MAX_SH]; // 敵に触れたときに与えるダメージ（0 = なし）
static mut SH_ROT: [bool; MAX_SH] = [false; MAX_SH]; // 飛ぶ向きに合わせて、手裏剣を傾けるか
static mut SH_POWER: [f32; MAX_SH] = [1.0; MAX_SH]; // 手裏剣のダメージの倍率
static mut SH_PIN: [(f32, f32); MAX_SH] = [(0.0, 0.0); MAX_SH]; // 上投げ: 敵と一緒に上がっていく位置
static mut SH_DRAG: [u8; MAX_SH] = [0; MAX_SH]; // ブーメラン: 引き寄せている敵（ビットごと）
static mut SH_LR: [f32; MAX_SH] = [1.0; MAX_SH];
static mut SH_ANG: [f32; MAX_SH] = [0.0; MAX_SH]; // 螺旋: 今の角度（度）
static mut SH_SPIN_DIR: [f32; MAX_SH] = [1.0; MAX_SH]; // 螺旋: 回る向き（1 = 反時計回り、-1 = 時計回り）
static mut SH_SPAWNED: [bool; MAX_SH] = [false; MAX_SH]; // こちらで出した手裏剣か（B で投げたものは false）

// 投げのあとに、時間をずらして手裏剣を出す
static mut BTHROW_LEFT: [i32; 8] = [0; 8];
static mut BTHROW_T: [i32; 8] = [0; 8];
static mut UTHROW_T: [i32; 8] = [0; 8];
static mut UTHROW_TGT: [i32; 8] = [-1; 8];
// 忍術の B: しばらくの間、新しく出た手裏剣を見つけて登録する
static mut B_WATCH: [i32; 8] = [0; 8];
static mut B_IGNORE: [[u32; 16]; 8] = [[0; 16]; 8];

// 毒（[敵のプレイヤー番号]）
static mut POISON_LEFT: [i32; 8] = [0; 8];
static mut POISON_T: [i32; 8] = [0; 8];
static mut POISON_BY: [usize; 8] = [0; 8];

/// 点 (x, y) に一番近い敵（いなければ -1）
unsafe fn nearest_enemy(boma: *mut app::BattleObjectModuleAccessor, e: usize, x: f32, y: f32, range: f32) -> i32 {
    let mut best = -1;
    let mut best_d = range * range;
    for i in 0..fighter_count() {
        let t = match fighter_at(i) {
            Some(t) => t,
            None => continue,
        };
        if !is_enemy(boma, e, i, t) {
            continue;
        }
        let dx = PostureModule::pos_x(t) - x;
        let dy = PostureModule::pos_y(t) + 8.0 - y;
        let d2 = dx * dx + dy * dy;
        if d2 < best_d {
            best = i;
            best_d = d2;
        }
    }
    best
}

/// 敵の体の中心あたりの位置
unsafe fn body_pos(i: i32) -> Option<(f32, f32)> {
    fighter_at(i).map(|t| (PostureModule::pos_x(t), PostureModule::pos_y(t) + 8.0))
}

/// 今ある手裏剣の番号を、全部集める
unsafe fn shuriken_ids(boma: *mut app::BattleObjectModuleAccessor) -> ([u32; 32], usize) {
    let art = *FIGHTER_GEKKOUGA_GENERATE_ARTICLE_SHURIKEN;
    let mut ids = [0u32; 32];
    let n = (ArticleModule::get_active_num(boma, art) as usize).min(32);
    let mut k = 0;
    for i in 0..n {
        let a = ArticleModule::get_article_from_no(boma, art, i as i32);
        if !a.is_null() {
            ids[k] = Article::get_battle_object_id(a) as u32;
            k += 1;
        }
    }
    (ids, k)
}

unsafe fn is_registered(id: u32) -> bool {
    id != 0 && SH_ID.iter().any(|&s| s == id)
}

unsafe fn free_slot() -> Option<usize> {
    SH_ID.iter().position(|&s| s == 0)
}

unsafe fn register(s: usize, e: usize, id: u32, x: f32, y: f32, vx: f32, vy: f32, scale: f32, life: i32, mode: i32, fx: i32, control: bool) {
    SH_ID[s] = id;
    SH_OWNER[s] = e;
    SH_X[s] = x;
    SH_Y[s] = y;
    SH_VX[s] = vx;
    SH_VY[s] = vy;
    SH_SPEED[s] = (vx * vx + vy * vy).sqrt();
    SH_SCALE[s] = scale;
    SH_T[s] = 0;
    SH_LIFE[s] = life;
    SH_MODE[s] = mode;
    SH_FX[s] = fx;
    SH_CONTROL[s] = control;
    SH_VIRTUAL[s] = false;
    SH_DONE[s] = false;
    SH_HITS[s] = 0;
    SH_HIT_T[s] = 0;
    SH_TARGET[s] = -1;
    SH_SPAWNED[s] = control;
    SH_LOCK_TARGET[s] = -1;
    SH_TOUCH_DMG[s] = 0.0;
    SH_ROT[s] = false;
    SH_POWER[s] = 1.0;
    SH_DRAG[s] = 0;
}

/// 本物の手裏剣を1枚出して、飛ばす
///   charge = 溜め具合（0.0 = 最小、1.0 = 最大）、scale = 見た目の大きさ
unsafe fn spawn_shuriken(
    fighter: &mut L2CFighterCommon,
    e: usize,
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    charge: f32,
    scale: f32,
    life: i32,
    mode: i32,
    fx: i32,
) -> Option<usize> {
    let boma = fighter.module_accessor;
    let s = free_slot()?;
    let art = *FIGHTER_GEKKOUGA_GENERATE_ARTICLE_SHURIKEN;
    let (before, nb) = shuriken_ids(boma);
    // 溜め具合: ゲッコウガ本人の「B の溜め」の値を一時的に変えてから出す
    let key = *FIGHTER_GEKKOUGA_INSTANCE_WORK_ID_FLOAT_SPECIAL_N_CHARGE_RATE;
    let old = WorkModule::get_float(boma, key);
    WorkModule::set_float(boma, charge, key);
    let ret = ArticleModule::generate_article(boma, art, false, -1);
    WorkModule::set_float(boma, old, key);
    let mut id: u32 = 0;
    if ret != 0 {
        let i = Article::get_battle_object_id(ret as *mut app::Article) as u32;
        if sv_battle_object::is_active(i) && !is_registered(i) {
            id = i;
        }
    }
    if id == 0 {
        // 戻り値で分からなければ、出す前になかった手裏剣を探す
        let (after, na) = shuriken_ids(boma);
        for k in 0..na {
            let i = after[k];
            if i != 0 && !before[..nb].contains(&i) && !is_registered(i) {
                id = i;
                break;
            }
        }
    }
    if id == 0 || !sv_battle_object::is_active(id) {
        return None;
    }
    let wb = sv_battle_object::module_accessor(id);
    if wb.is_null() {
        return None;
    }
    WorkModule::set_float(wb, charge, *WEAPON_GEKKOUGA_SHURIKEN_INSTANCE_WORK_ID_FLOAT_CHARGE_RATE);
    // 手から離して「投げた」ことにする（B で投げるときと同じ合図）
    WorkModule::on_flag(wb, *WEAPON_GEKKOUGA_SHURIKEN_INSTANCE_WORK_ID_FLAG_SHOT);
    ArticleModule::shoot(boma, art, app::ArticleOperationTarget(*ARTICLE_OPE_TARGET_LAST), false);
    StatusModule::change_status_force(wb, *WEAPON_GEKKOUGA_SHURIKEN_STATUS_KIND_SHOT, false);
    register(s, e, id, x, y, vx, vy, scale, life, mode, fx, true);
    SH_CHARGE[s] = charge;
    place_shuriken(s, wb);
    Some(s)
}

/// 手裏剣を、決めた位置・大きさ・向きに置く
unsafe fn place_shuriken(s: usize, wb: *mut app::BattleObjectModuleAccessor) {
    // 壁や床に当たって消えないようにする
    GroundModule::set_collidable(wb, false);
    // 敵に触れたときのダメージをこちらで出す手裏剣は、手裏剣自身では当てない（当たって消えずに貫通する）
    if SH_TOUCH_DMG[s] > 0.0 || SH_MODE[s] == SH_SPIRAL {
        AttackModule::clear_all(wb);
    }
    PostureModule::set_pos(wb, &Vector3f { x: SH_X[s], y: SH_Y[s], z: 0.0 });
    KineticModule::clear_speed_all(wb);
    PostureModule::set_scale(wb, SH_SCALE[s], false);
    if SH_POWER[s] != 1.0 {
        AttackModule::set_power_mul(wb, SH_POWER[s]);
    }
    if SH_ROT[s] {
        // 飛ぶ向きに合わせて傾ける（右向きを基準に、z 軸で回す）
        if PostureModule::lr(wb) != 1.0 {
            PostureModule::set_lr(wb, 1.0);
        }
        let deg = SH_VY[s].atan2(SH_VX[s]).to_degrees() * SH_ROT_SIGN;
        PostureModule::set_rot(wb, &Vector3f { x: 0.0, y: 0.0, z: deg }, 0);
        return;
    }
    if SH_VX[s].abs() > 0.05 {
        let lr = if SH_VX[s] > 0.0 { 1.0 } else { -1.0 };
        if PostureModule::lr(wb) != lr {
            PostureModule::set_lr(wb, lr);
            PostureModule::update_rot_y_lr(wb);
        }
    }
}

/// 手裏剣自身の処理（ゲームが手裏剣の向きや位置を上書きしたあとに、もう一度こちらの値にする）
unsafe extern "C" fn shuriken_frame(weapon: &mut L2CWeaponCommon) {
    let wb = weapon.module_accessor;
    // 忍術の B で投げた手裏剣を、手裏剣の側からも探す（持ち主の側からは見つからないことがあるため）
    let owner_id = WorkModule::get_int(wb, *WEAPON_INSTANCE_WORK_ID_INT_LINK_OWNER) as u32;
    if sv_battle_object::is_active(owner_id) && !weapon.battle_object.is_null() {
        let owner = sv_battle_object::module_accessor(owner_id);
        if !owner.is_null() {
            let oe = WorkModule::get_int(owner, *FIGHTER_INSTANCE_WORK_ID_INT_ENTRY_ID);
            if oe >= 0 && oe < 8 && B_WATCH[oe as usize] > 0 {
                let id = (*weapon.battle_object).battle_object_id;
                try_register_b(owner, oe as usize, id);
            }
        }
    }
    for s in 0..MAX_SH {
        if SH_ID[s] == 0 || !SH_CONTROL[s] || SH_VIRTUAL[s] {
            continue;
        }
        if sv_battle_object::is_active(SH_ID[s]) && sv_battle_object::module_accessor(SH_ID[s]) == wb {
            place_shuriken(s, wb);
            return;
        }
    }
}

/// 手裏剣が、本当にまだ飛んでいるか
unsafe fn shuriken_alive(id: u32) -> Option<*mut app::BattleObjectModuleAccessor> {
    if id == 0 || !sv_battle_object::is_active(id) {
        return None;
    }
    let wb = sv_battle_object::module_accessor(id);
    if wb.is_null() {
        return None;
    }
    let st = StatusModule::status_kind(wb);
    if st == *WEAPON_GEKKOUGA_SHURIKEN_STATUS_KIND_VANISH || st == *WEAPON_GEKKOUGA_SHURIKEN_STATUS_KIND_MAX_VANISH {
        return None;
    }
    Some(wb)
}

/// 手裏剣を消す
unsafe fn kill_shuriken(fighter: &mut L2CFighterCommon, s: usize) {
    let id = SH_ID[s];
    SH_ID[s] = 0;
    if let Some(wb) = shuriken_alive(id) {
        AttackModule::clear_all(wb);
        StatusModule::change_status_force(wb, *WEAPON_GEKKOUGA_SHURIKEN_STATUS_KIND_VANISH, false);
        ArticleModule::remove_exist_object_id(fighter.module_accessor, id);
    }
}

/// 敵に毒をかける
unsafe fn give_poison(e: usize, v: usize) {
    POISON_LEFT[v] = POISON_COUNT;
    POISON_T[v] = POISON_INTERVAL;
    POISON_BY[v] = e;
}

/// 忍術の B を出した瞬間: 今ある手裏剣は無視して、これから出る手裏剣を見張る
unsafe fn start_b_watch(boma: *mut app::BattleObjectModuleAccessor, e: usize) {
    // 無視するのは、もう飛んでいる（前に投げた）手裏剣だけ。手に持ち始めた手裏剣は無視しない
    let (ids, n) = shuriken_ids(boma);
    B_IGNORE[e] = [0; 16];
    let mut m = 0;
    for k in 0..n {
        if m >= 16 {
            break;
        }
        if let Some(wb) = shuriken_alive(ids[k]) {
            let st = StatusModule::status_kind(wb);
            if st == *WEAPON_GEKKOUGA_SHURIKEN_STATUS_KIND_SHOT || st == *WEAPON_GEKKOUGA_SHURIKEN_STATUS_KIND_MAX_SHOT {
                B_IGNORE[e][m] = ids[k];
                m += 1;
            }
        }
    }
    B_WATCH[e] = 240;
    // 忍術の B を出した印（白く光る）
    effect_on_body(boma, "sys_smash_flash", 1.2);
}

/// 忍術の B で投げた手裏剣を見つけて、登録する
unsafe fn watch_b(boma: *mut app::BattleObjectModuleAccessor, e: usize) {
    if B_WATCH[e] <= 0 {
        return;
    }
    B_WATCH[e] -= 1;
    let (mut ids, mut n) = shuriken_ids(boma);
    // 念のため、「今の手裏剣」として返ってくるものも候補に入れる
    let a = ArticleModule::get_article(boma, *FIGHTER_GEKKOUGA_GENERATE_ARTICLE_SHURIKEN);
    if !a.is_null() && n < 32 {
        let id = Article::get_battle_object_id(a) as u32;
        if !ids[..n].contains(&id) {
            ids[n] = id;
            n += 1;
        }
    }
    for k in 0..n {
        if try_register_b(boma, e, ids[k]) {
            return;
        }
    }
}

/// 忍術の B で投げた手裏剣なら登録する（登録したら true）
unsafe fn try_register_b(boma: *mut app::BattleObjectModuleAccessor, e: usize, id: u32) -> bool {
    if B_WATCH[e] <= 0 || id == 0 || is_registered(id) || B_IGNORE[e].contains(&id) {
        return false;
    }
    let wb = match shuriken_alive(id) {
        Some(wb) => wb,
        None => return false,
    };
    let st = StatusModule::status_kind(wb);
    let holding = st == *WEAPON_GEKKOUGA_SHURIKEN_STATUS_KIND_START
        || st == *WEAPON_GEKKOUGA_SHURIKEN_STATUS_KIND_HOLD
        || st == *WEAPON_GEKKOUGA_SHURIKEN_STATUS_KIND_MAX_START
        || st == *WEAPON_GEKKOUGA_SHURIKEN_STATUS_KIND_NONE;
    if holding {
        // まだ手に持っているなら、次のフレームにまた見る
        return false;
    }
    let s = match free_slot() {
        Some(s) => s,
        None => return false,
    };
    let x = PostureModule::pos_x(wb);
    let y = PostureModule::pos_y(wb);
    if st == *WEAPON_GEKKOUGA_SHURIKEN_STATUS_KIND_MAX_SHOT {
        // 最大溜め: 少し飛んだら止まって残り、敵を吸い込む（見つけた印に、青く光る）
        register(s, e, id, x, y, 0.0, 0.0, PostureModule::scale(wb), LINGER_LIFE, SH_LINGER, FX_TRAP, false);
        effect_at(boma, "sys_smash_flash", x, y, 1.0, Some((0.3, 0.6, 1.0)));
    } else {
        // 溜め途中: 当たった敵を毒にする（飛び方はゲームまかせ。見つけた印に、紫に光る）
        register(s, e, id, x, y, 0.0, 0.0, 1.0, 300, SH_STRAIGHT, FX_POISON, false);
        effect_at(boma, "sys_smash_flash", x, y, 1.0, Some((0.7, 0.1, 1.0)));
    }
    B_WATCH[e] = 0;
    true
}

/// 手裏剣を全部動かす（このゲッコウガが出したものだけ）
unsafe fn update_shurikens(fighter: &mut L2CFighterCommon, e: usize) {
    let boma = fighter.module_accessor;
    for s in 0..MAX_SH {
        if SH_ID[s] == 0 || SH_OWNER[s] != e {
            continue;
        }
        let alive = shuriken_alive(SH_ID[s]);
        SH_T[s] += 1;

        // こちらで出した手裏剣と、止まって残る手裏剣は、ゲーム側の寿命で消えないようにする
        if (SH_SPAWNED[s] || SH_MODE[s] == SH_LINGER) && !SH_VIRTUAL[s] && SH_T[s] < SH_LIFE[s] {
            if let Some(wb) = alive {
                WorkModule::set_int(wb, 600, *WEAPON_INSTANCE_WORK_ID_INT_LIFE);
            }
        }

        // こちらで出した手裏剣が、まだ「手に持って溜めている」状態なら、飛んでいる状態にし直す
        if SH_SPAWNED[s] && !SH_VIRTUAL[s] {
            if let Some(wb) = alive {
                let wst = StatusModule::status_kind(wb);
                if wst != *WEAPON_GEKKOUGA_SHURIKEN_STATUS_KIND_SHOT && wst != *WEAPON_GEKKOUGA_SHURIKEN_STATUS_KIND_MAX_SHOT {
                    WorkModule::set_float(wb, SH_CHARGE[s], *WEAPON_GEKKOUGA_SHURIKEN_INSTANCE_WORK_ID_FLOAT_CHARGE_RATE);
                    WorkModule::on_flag(wb, *WEAPON_GEKKOUGA_SHURIKEN_INSTANCE_WORK_ID_FLAG_SHOT);
                    StatusModule::change_status_force(wb, *WEAPON_GEKKOUGA_SHURIKEN_STATUS_KIND_SHOT, false);
                }
            }
        }

        // ゲームまかせの手裏剣は、今の位置を読む
        if let Some(wb) = alive {
            if !SH_CONTROL[s] && !SH_VIRTUAL[s] {
                SH_X[s] = PostureModule::pos_x(wb);
                SH_Y[s] = PostureModule::pos_y(wb);
            }
        }

        // 毒: 手裏剣の近くで % が増えた敵を毒にする（消える直前のフレームも見る）
        if SH_FX[s] == FX_POISON && !SH_DONE[s] {
            for i in 0..fighter_count() {
                let t = match fighter_at(i) {
                    Some(t) => t,
                    None => continue,
                };
                if !is_enemy(boma, e, i, t) || DamageModule::damage(t, 0) <= SEEN_DAMAGE[e][i as usize] + 0.01 {
                    continue;
                }
                let dx = PostureModule::pos_x(t) - SH_X[s];
                let dy = PostureModule::pos_y(t) + 8.0 - SH_Y[s];
                if dx * dx + dy * dy < 30.0 * 30.0 {
                    give_poison(e, i as usize);
                    SH_DONE[s] = true;
                    effect_at(boma, "sys_hit_magic", PostureModule::pos_x(t), PostureModule::pos_y(t) + 8.0, 1.2, Some((0.7, 0.1, 1.0)));
                }
            }
        }

        // 本物の手裏剣が消えた
        if alive.is_none() && !SH_VIRTUAL[s] {
            if SH_MODE[s] == SH_LINGER || SH_MODE[s] == SH_BOOMER || SH_MODE[s] == SH_SPIRAL || (SH_FX[s] == FX_LAUNCH && !SH_DONE[s]) {
                // 残る手裏剣・打ち上げの手裏剣は、光だけで効果を続ける
                SH_VIRTUAL[s] = true;
                if SH_FX[s] == FX_LAUNCH {
                    // 敵に当たって消えたなら、そこで連続ヒットを始める
                    let i = nearest_enemy(boma, e, SH_X[s], SH_Y[s], 30.0);
                    if i >= 0 {
                        SH_DONE[s] = true;
                        SH_TARGET[s] = i;
                        SH_HITS[s] = 6;
                        SH_HIT_T[s] = 0;
                        if let Some(p) = body_pos(i) {
                            SH_PIN[s] = p;
                        }
                    } else {
                        SH_ID[s] = 0;
                        continue;
                    }
                }
            } else {
                SH_ID[s] = 0;
                continue;
            }
        }

        // 動き
        match SH_MODE[s] {
            SH_HOVER => {
                if SH_T[s] < HOVER_FRAMES {
                    SH_Y[s] += HOVER_RISE;
                } else if SH_T[s] == HOVER_FRAMES {
                    // 一番近い敵を狙う（いなければ前へ）
                    let lr = PostureModule::lr(boma);
                    let (mut dx, mut dy) = (lr, 0.0);
                    let i = nearest_enemy(boma, e, SH_X[s], SH_Y[s], 300.0);
                    if let Some((tx, ty)) = body_pos(i) {
                        // 敵の中心から、ゲッコウガ側へ少しずらした場所を狙う（敵の目の前で交差して広がる）
                        let gx = PostureModule::pos_x(boma) - tx;
                        let gy = PostureModule::pos_y(boma) + 8.0 - ty;
                        let gl = (gx * gx + gy * gy).sqrt().max(0.01);
                        let ax = tx + gx / gl * UTILT_AIM_BEFORE.min(gl);
                        let ay = ty + gy / gl * UTILT_AIM_BEFORE.min(gl);
                        dx = ax - SH_X[s];
                        dy = ay - SH_Y[s];
                    }
                    let len = (dx * dx + dy * dy).sqrt().max(0.01);
                    SH_VX[s] = dx / len * HOVER_SHOT_SPEED;
                    SH_VY[s] = dy / len * HOVER_SHOT_SPEED;
                    effect_at(boma, "sys_smash_flash", SH_X[s], SH_Y[s], 0.3, Some((0.5, 0.7, 1.0)));
                } else {
                    SH_X[s] += SH_VX[s];
                    SH_Y[s] += SH_VY[s];
                }
            }
            SH_HOMING => {
                if SH_HITS[s] == 0 {
                    let lock = SH_LOCK_TARGET[s];
                    let i = if lock >= 0 && body_pos(lock).is_some() { lock } else { nearest_enemy(boma, e, SH_X[s], SH_Y[s], 300.0) };
                    if let Some((tx, ty)) = body_pos(i) {
                        let dx = tx - SH_X[s];
                        let dy = ty - SH_Y[s];
                        let len = (dx * dx + dy * dy).sqrt().max(0.01);
                        // 少しずつ向きを変えて追いかける
                        let nvx = SH_VX[s] + dx / len * 0.5;
                        let nvy = SH_VY[s] + dy / len * 0.5;
                        let nl = (nvx * nvx + nvy * nvy).sqrt().max(0.01);
                        SH_VX[s] = nvx / nl * SH_SPEED[s];
                        SH_VY[s] = nvy / nl * SH_SPEED[s];
                    }
                    SH_X[s] += SH_VX[s];
                    SH_Y[s] += SH_VY[s];
                }
            }
            SH_SPIRAL => {
                // 出た場所を中心に、回りながら、だんだん遠くへ
                let r = SPIRAL_RADIUS * (SH_T[s] as f32 / SPIRAL_FRAMES as f32).min(1.0);
                // 外側ほど角度の進みをゆっくりにして、手裏剣の動く速さを一定にする
                let step = if r > 1.0 { (SPIRAL_LINEAR_SPEED / r).to_degrees().min(SPIRAL_SPEED) } else { SPIRAL_SPEED };
                SH_ANG[s] += SH_SPIN_DIR[s] * step;
                let a = SH_ANG[s].to_radians();
                let (cx, cy) = SH_PIN[s];
                let nx = cx + r * a.cos();
                let ny = cy + r * a.sin();
                SH_VX[s] = nx - SH_X[s];
                SH_VY[s] = ny - SH_Y[s];
                SH_X[s] = nx;
                SH_Y[s] = ny;
                if SH_T[s] % 3 == 0 {
                    remote_attack(fighter, e, nx, ny, SPIRAL_DAMAGE, 361, 0, 25, SPIRAL_SIZE, 0, "collision_attr_cutup", *COLLISION_SOUND_ATTR_CUTUP);
                }
            }
            SH_BOOMER => {
                let gx = PostureModule::pos_x(boma);
                let gy = PostureModule::pos_y(boma) + 8.0;
                if SH_T[s] <= BOOMER_OUT {
                    // 行き: だんだん遅くなる
                    let k = 1.0 - SH_T[s] as f32 / BOOMER_OUT as f32;
                    SH_X[s] += SH_VX[s] * k;
                } else {
                    // 帰り: ゲッコウガへ戻り、触れた敵を引き寄せる
                    let dx = gx - SH_X[s];
                    let dy = gy - SH_Y[s];
                    let d = (dx * dx + dy * dy).sqrt().max(0.01);
                    if d < 14.0 {
                        // 戻った: 引き寄せた敵を、ゲッコウガの目の前に置く
                        let lr = PostureModule::lr(boma);
                        for i in 0..8 {
                            if SH_DRAG[s] & (1 << i) != 0 {
                                if let Some(t) = fighter_at(i as i32) {
                                    PostureModule::set_pos(t, &Vector3f { x: gx + lr * 14.0, y: PostureModule::pos_y(boma), z: 0.0 });
                                    KineticModule::clear_speed_all(t);
                                }
                            }
                        }
                        kill_shuriken(fighter, s);
                        continue;
                    }
                    SH_VX[s] = dx / d * BOOMER_BACK_SPEED;
                    SH_X[s] += SH_VX[s];
                    SH_Y[s] += dy / d * BOOMER_BACK_SPEED;
                    for i in 0..fighter_count() {
                        if let Some(t) = fighter_at(i) {
                            if !is_enemy(boma, e, i, t) {
                                continue;
                            }
                            let ex = PostureModule::pos_x(t) - SH_X[s];
                            let ey = PostureModule::pos_y(t) + 8.0 - SH_Y[s];
                            if ex * ex + ey * ey < BOOMER_DRAG_RANGE * BOOMER_DRAG_RANGE {
                                SH_DRAG[s] |= 1 << i;
                            }
                        }
                    }
                    for i in 0..8 {
                        if SH_DRAG[s] & (1 << i) != 0 {
                            if let Some(t) = fighter_at(i as i32) {
                                PostureModule::set_pos(t, &Vector3f { x: SH_X[s], y: SH_Y[s] - 8.0, z: 0.0 });
                                KineticModule::clear_speed_all(t);
                            }
                        }
                    }
                }
                // 行き帰りの間、ずっと当たる
                if SH_T[s] % 6 == 0 {
                    remote_attack(fighter, e, SH_X[s], SH_Y[s], BOOMER_DAMAGE, 361, 0, 20, 10.0, 0, "collision_attr_cutup", *COLLISION_SOUND_ATTR_CUTUP);
                }
            }
            SH_LINGER => {
                if SH_T[s] == LINGER_TRAVEL {
                    // ここで止まる（ここから先は、こちらで位置を固定する）
                    SH_CONTROL[s] = true;
                    SH_VX[s] = 0.0;
                    SH_VY[s] = 0.0;
                    effect_at(boma, "sys_smash_flash", SH_X[s], SH_Y[s], 0.8, Some((0.4, 0.8, 1.0)));
                }
                if SH_T[s] > LINGER_TRAVEL && SH_HITS[s] == 0 && !SH_DONE[s] {
                    // 近くの敵を吸い込む
                    for i in 0..fighter_count() {
                        let t = match fighter_at(i) {
                            Some(t) => t,
                            None => continue,
                        };
                        if !is_enemy(boma, e, i, t) {
                            continue;
                        }
                        let dx = SH_X[s] - PostureModule::pos_x(t);
                        let dy = SH_Y[s] - (PostureModule::pos_y(t) + 8.0);
                        let d = (dx * dx + dy * dy).sqrt();
                        if d < TOUCH_RANGE {
                            // 触れた: 連続ヒット
                            SH_DONE[s] = true;
                            SH_TARGET[s] = i;
                            SH_HITS[s] = LINGER_HITS;
                            SH_HIT_T[s] = 0;
                            break;
                        } else if d < PULL_RANGE {
                            let p = PULL_POWER.min(d);
                            PostureModule::add_pos(t, &Vector3f { x: dx / d * p, y: dy / d * p, z: 0.0 });
                        }
                    }
                    if SH_T[s] % 8 == 0 {
                        effect_at(boma, "sys_hit_aqua", SH_X[s], SH_Y[s], 0.6, None);
                    }
                }
            }
            _ => {
                SH_X[s] += SH_VX[s];
                SH_Y[s] += SH_VY[s];
            }
        }

        // 敵に触れたら、決めたダメージを与えて消える（空中N など）
        if SH_TOUCH_DMG[s] > 0.0 && !SH_VIRTUAL[s] {
            // 触れた敵に1回ずつ当てて、そのまま貫通していく
            for i in 0..fighter_count() {
                if SH_DRAG[s] & (1 << i) != 0 {
                    continue;
                }
                if let Some(t) = fighter_at(i) {
                    if !is_enemy(boma, e, i, t) {
                        continue;
                    }
                    let tx = PostureModule::pos_x(t);
                    let ty = PostureModule::pos_y(t) + 8.0;
                    let dx = tx - SH_X[s];
                    let dy = ty - SH_Y[s];
                    if dx * dx + dy * dy < TOUCH_RANGE * TOUCH_RANGE {
                        SH_DRAG[s] |= 1 << i;
                        remote_attack(fighter, e, tx, ty, SH_TOUCH_DMG[s], 361, 50, 30, 10.0, 0, "collision_attr_cutup", *COLLISION_SOUND_ATTR_CUTUP);
                    }
                }
            }
        }

        // 上投げの手裏剣: 追いかけている間、近くの敵を少し吸い込む
        if SH_FX[s] == FX_LAUNCH && SH_HITS[s] == 0 {
            for i in 0..fighter_count() {
                if let Some(t) = fighter_at(i) {
                    if !is_enemy(boma, e, i, t) {
                        continue;
                    }
                    let dx = SH_X[s] - PostureModule::pos_x(t);
                    let dy = SH_Y[s] - (PostureModule::pos_y(t) + 8.0);
                    let d = (dx * dx + dy * dy).sqrt();
                    if d < UTHROW_PULL_RANGE && d > 1.0 {
                        let p = UTHROW_PULL_POWER.min(d);
                        PostureModule::add_pos(t, &Vector3f { x: dx / d * p, y: dy / d * p, z: 0.0 });
                    }
                }
            }
        }

        // 打ち上げの手裏剣: 敵に近づいたら、連続ヒットを始める
        if SH_FX[s] == FX_LAUNCH && !SH_DONE[s] {
            let lock = SH_LOCK_TARGET[s];
            let i = if lock >= 0 { if let Some((tx, ty)) = body_pos(lock) { let dx = tx - SH_X[s]; let dy = ty - SH_Y[s]; if dx * dx + dy * dy < TOUCH_RANGE * TOUCH_RANGE { lock } else { -1 } } else { -1 } } else { nearest_enemy(boma, e, SH_X[s], SH_Y[s], TOUCH_RANGE) };
            if i >= 0 {
                SH_DONE[s] = true;
                SH_TARGET[s] = i;
                SH_HITS[s] = 6;
                SH_HIT_T[s] = 0;
                if let Some(p) = body_pos(i) {
                    SH_PIN[s] = p;
                }
            }
        }

        // 連続ヒット（打ち上げ・残る手裏剣）: 敵にくっついて、何回も当てる
        if SH_HITS[s] > 0 {
            if SH_FX[s] == FX_LAUNCH {
                // 上投げ: 連続ヒットの間、敵と手裏剣が一緒に上がっていく
                if let Some(t) = fighter_at(SH_TARGET[s]) {
                    SH_PIN[s].1 += 1.6;
                    PostureModule::set_pos(t, &Vector3f { x: SH_PIN[s].0, y: SH_PIN[s].1 - 8.0, z: 0.0 });
                    KineticModule::clear_speed_all(t);
                }
            }
            if let Some((tx, ty)) = body_pos(SH_TARGET[s]) {
                let (tx, ty) = if SH_FX[s] == FX_LAUNCH { SH_PIN[s] } else { (tx, ty) };
                SH_X[s] = tx;
                SH_Y[s] = ty;
                SH_HIT_T[s] -= 1;
                if SH_HIT_T[s] <= 0 {
                    SH_HIT_T[s] = if SH_FX[s] == FX_LAUNCH { 4 } else { 5 };
                    SH_HITS[s] -= 1;
                    let last = SH_HITS[s] == 0;
                    if SH_FX[s] == FX_LAUNCH {
                        // 最後の1回で、真上に高く打ち上げる
                        let (ang, kbg, bkb) = if last { (90, 100, 70) } else { (90, 0, 25) };
                        remote_attack(fighter, e, tx, ty, 2.0, ang, kbg, bkb, 12.0, 0, "collision_attr_cutup", *COLLISION_SOUND_ATTR_CUTUP);
                    } else {
                        let (kbg, bkb) = if last { (70, 50) } else { (0, 15) };
                        remote_attack(fighter, e, tx, ty, 2.0, 361, kbg, bkb, 12.0, 0, "collision_attr_cutup", *COLLISION_SOUND_ATTR_CUTUP);
                    }
                    effect_at(fighter.module_accessor, "sys_hit_aqua", tx, ty, 0.6, None);
                    if last {
                        kill_shuriken(fighter, s);
                        continue;
                    }
                }
            } else {
                kill_shuriken(fighter, s);
                continue;
            }
        }

        // 本物の手裏剣を、決めた位置に置く
        if SH_CONTROL[s] {
            if let Some(wb) = shuriken_alive(SH_ID[s]) {
                place_shuriken(s, wb);
            }
        }
        // 光だけで続けている手裏剣は、光で場所を見せる
        if SH_VIRTUAL[s] && SH_T[s] % 6 == 0 {
            effect_at(fighter.module_accessor, "sys_smash_flash", SH_X[s], SH_Y[s], 0.3, Some((0.5, 0.8, 1.0)));
        }

        // 時間切れ
        if SH_T[s] >= SH_LIFE[s] {
            kill_shuriken(fighter, s);
        }
    }
}

/// 投げのあとの手裏剣（時間をずらして出す）
unsafe fn update_throw_shurikens(fighter: &mut L2CFighterCommon, e: usize) {
    let boma = fighter.module_accessor;
    let lr = PostureModule::lr(boma);
    let x = PostureModule::pos_x(boma);
    let y = PostureModule::pos_y(boma) + 8.0;
    // 後ろ投げ: 最小溜めの手裏剣を4枚、投げた敵へ
    if BTHROW_LEFT[e] > 0 {
        BTHROW_T[e] -= 1;
        if BTHROW_T[e] <= 0 {
            BTHROW_T[e] = 7;
            BTHROW_LEFT[e] -= 1;
            // 投げた敵を狙う（分からなければ一番近い敵）
            let i = if BTHROW_TGT[e] >= 0 && body_pos(BTHROW_TGT[e]).is_some() { BTHROW_TGT[e] } else { nearest_enemy(boma, e, x, y, 300.0) };
            let (mut dx, mut dy) = (-lr, 0.0);
            if let Some((tx, ty)) = body_pos(i) {
                dx = tx - x;
                dy = ty - y;
            }
            let len = (dx * dx + dy * dy).sqrt().max(0.01);
            if let Some(s) = spawn_shuriken(fighter, e, x, y, dx / len * 4.0, dy / len * 4.0, 0.0, 0.7, 45, SH_HOMING, FX_NONE) {
                SH_LOCK_TARGET[s] = i;
            }
        }
    }
    // 上投げ: 最大溜めの手裏剣が敵を追いかけ、連続ヒットして高く打ち上げる
    if UTHROW_T[e] > 0 {
        UTHROW_T[e] -= 1;
        if UTHROW_T[e] == 0 {
            if let Some(s) = spawn_shuriken(fighter, e, x, y + 6.0, 0.0, 3.0, 1.0, 1.8, 120, SH_HOMING, FX_LAUNCH) {
                SH_LOCK_TARGET[s] = UTHROW_TGT[e];
            }
        }
    }
}

/// 毒のダメージ（ひるまない、% だけ増える）
unsafe fn update_poison(fighter: &mut L2CFighterCommon, e: usize) {
    for v in 0..8 {
        if POISON_LEFT[v] <= 0 || POISON_BY[v] != e {
            continue;
        }
        let t = match fighter_at(v as i32) {
            Some(t) => t,
            None => {
                POISON_LEFT[v] = 0;
                continue;
            }
        };
        POISON_T[v] -= 1;
        if POISON_T[v] <= 0 {
            POISON_T[v] = POISON_INTERVAL;
            POISON_LEFT[v] -= 1;
            DamageModule::add_damage(t, POISON_DAMAGE, 0);
            effect_at(fighter.module_accessor, "sys_hit_magic", PostureModule::pos_x(t), PostureModule::pos_y(t) + 10.0, 0.5, Some((0.6, 0.1, 0.9)));
        }
    }
}

#[skyline::main(name = "ninja_greninja")]
pub fn main() {
    // 手裏剣を同時にたくさん出せるようにする
    update_weapon_count(*FIGHTER_KIND_GEKKOUGA, *FIGHTER_GEKKOUGA_GENERATE_ARTICLE_SHURIKEN, SHURIKEN_LIMIT);
    Agent::new("fighter")
        .on_line(Main, fighter_frame)
        .install();
    Agent::new("gekkouga_shuriken")
        .on_line(Main, shuriken_frame)
        .install();
}
