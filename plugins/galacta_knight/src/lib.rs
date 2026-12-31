//! ギャラクティックナイト（メタナイトの7番目のカラー = 内部値6）用プラグイン（galacta_knight）
//!
//! 光の剣（メタナイトの下強の「突く光」= metaknight_lw3_sword を使う）:
//!   - 順番に（5フレームずつ間をあけて）現れて、一瞬その場で止まってから、向いている方へ飛ぶ
//!   - 敵に当たると消える。シールドで守られると、何もせずに消える（シールドは削らない）
//!   - 地形にぶつかると、1回だけ跳ね返る（2回目は消える）
//!
//! 技ごとの光の剣（角度は「真上 = 0度、右回り、右を向いているとき」の数え方）:
//!   横スマ: 3本（真横・少し上・もう少し上）
//!   上強  : 真上に1本（空上と同じく、止まってから近くの敵を狙う）
//!   横B   : 近くの敵を軽く吸いこむ
//!   下強  : 1本（向いている方から15度下）
//!   下スマ: 4本（前に2本・後ろに2本。横スマの下2本を両側に）
//!   空N   : 2本（一番近い敵へ1本、そこから15度下へ傾けた1本）
//!   空前  : 3本（80度・100度・120度）
//!   空後  : 2本（280度・260度）
//!   空下  : 動き全体が0.5倍速。斬撃に合わせて4本（下向きに並べる）
//!
//! そのほか:
//!   CPUが使うときだけ: 空中で何もしていないとき、近くの攻撃に85%で空中回避 / 地上では85%でジャストシールド / 30秒に1回くらい、地上で上スマ
//!   ふっとばされやすさ: 0.5倍
//!   シールドを張る・解除する速さ: 3倍 / 回避の後隙を少し短く
//!   空上: 4本。しばらくして止まり、近くの敵を狙って飛ぶ（自分より上に敵がいると出ない）
//!   弱連打の締め: 三日月の斬撃を飛ばす
//!   上スマ: 光の柱。パターン1（3本）とパターン2（4本）を交互に。合図から1秒後に、電気属性で1発ふっとばす
//!   下B（ディメンジョンマント）: 動き全体が2倍速
//!   空中で横に動く速さ: 1.3倍
//!   空N・空前・空下・空上の間: 落ちない（空中で止まる）
//!   つかみ攻撃: ヒットの見た目を魔法属性に（ダメージなどは同じ）
//!   NB（マッハトルネイド）: 出るまでのすきが2倍。回っている間は元の攻撃判定を消して、
//!     弱い連続ヒットで相手を巻きこみ続ける。終わる瞬間に強い攻撃判定を出してふっとばす

#![feature(proc_macro_hygiene)]
#![allow(non_snake_case)]

use smash::app::{self, lua_bind::*, sv_battle_object};
use smash::hash40;
use smash::lib::lua_const::*;
use smash::app::sv_animcmd::{frame, wait};
use smash::app::sv_system;
use smash::lua2cpp::{L2CAgentBase, L2CFighterCommon};
use smash::phx::{Hash40, Vector2f, Vector3f};
use smash_script::*;
use smashline::*;

// ===== 調整用の数字 =====
/// 効果をつけるカラーの番号（0から数える。7番目のカラー = 6）
const GALACTA_COLOR: i32 = 6;

/// 光の剣の見た目の候補（見比べモード）
/// 横スマを出すたびに、次の候補に切り替わる（最後まで行ったら1番目に戻る）。
/// 切り替わったとき、頭の上に「候補の番号」の数だけ光が縦に並ぶ（1つなら1番目）。
/// それぞれ: (エフェクトの名前, 向きの補正（度）, 何フレーム再生してから止めるか, 大きさ)
const SWORD_CANDIDATES: [(&str, f32, i32, f32); 5] = [
    ("metaknight_sword", -90.0, 8, 1.3),      // 1: 剣にまとう光（上向きの形と考えた場合）
    ("metaknight_sword", 0.0, 4, 1.3),        // 2: 剣にまとう光（横向きの形と考えた場合）
    ("metaknight_smash_trace", 0.0, 6, 1.0),  // 3: 横スマの剣の軌跡
    ("sys_attack_line", 0.0, 10, 1.3),        // 4: 最初の試作の光（伸びきってから止める）
    ("metaknight_lw3_sword", -90.0, 4, 1.3),  // 5: 今の「突く勢いの線」（比べる用）
];
/// 見比べモードを使うか。気に入った候補が決まったら false にして、SWORD_PICK をその番号（0から数える）にする
const SWORD_COMPARE_MODE: bool = false;
/// 剣の横幅の倍率（剣の先の向きを「縦」として、横だけ太くする）
const SWORD_WIDTH_MUL: f32 = 2.2;
const SWORD_PICK: usize = 0;

/// 次の剣が現れるまでの間（フレーム）
const SWORD_GAP: i32 = 5;
/// 現れてから、その場で止まっている時間
const SWORD_HOLD: i32 = 32;
/// 飛ぶ速さ・飛ぶ時間
const SWORD_SPEED: f32 = 5.0;
const SWORD_FLY: i32 = 60;
/// 当たったとみなす距離・ダメージ・ふっとばし
const SWORD_HIT_RANGE: f32 = 11.0;
const SWORD_DAMAGE: f32 = 5.0;
const SWORD_KBG: i32 = 45;
const SWORD_BKB: i32 = 30;

/// シールドを張る・解除する動きの速さ
const GUARD_RATE: f32 = 3.0;
/// 回避: このフレームを過ぎたら、次の行動ができる（後隙を少し減らす）
const DODGE_CANCEL_SPOT: f32 = 22.0; // その場回避
const DODGE_CANCEL_ROLL: f32 = 22.0; // 前後の回避
const DODGE_CANCEL_AIR: f32 = 36.0; // 空中回避

/// 空上の剣: 飛んでから止まるまで・止まっている時間・狙って飛ぶ速さ
const UAIR_FLY_BEFORE_STOP: i32 = 20;
const UAIR_HOVER: i32 = 30;
const UAIR_HOME_SPEED: f32 = 3.0;
const UAIR_HOME_FLY: i32 = 60;
/// 空上: 自分より上（この高さ以上、この横の範囲内）に敵がいたら、剣を出さない
const UAIR_BLOCK_HEIGHT: f32 = 15.0;
const UAIR_BLOCK_WIDTH: f32 = 60.0;

/// 弱連打の締めの斬撃（溜めなし横スマと同じ強さ）
const CRESCENT_DELAY: i32 = 3;
const CRESCENT_SPEED: f32 = 3.5;
const CRESCENT_LIFE: i32 = 35;
const CRESCENT_DAMAGE: f32 = 16.0;
const CRESCENT_KBG: i32 = 108;
const CRESCENT_BKB: i32 = 30;
const CRESCENT_RANGE: f32 = 13.0;
/// 斬撃の見た目の候補（見比べモード）。弱連打の締めのたびに次の候補へ。頭の上の光の数 = 番号
/// (エフェクトの名前, 向き x, 向き z, 何フレーム再生してから止めるか, 大きさ)
const CRESCENT_CANDIDATES: [(&str, f32, f32, i32, f32); 6] = [
    ("sys_attack_arc", -90.0, 110.0, 3, 1.4),      // 1: 共通の三日月の軌跡（ロール -90度、ピッチ 110度）
    ("sys_attack_arc", 90.0, 0.0, 3, 1.4),         // 2: 同じものを立てた向き
    ("sys_attack_arc_b", 0.0, 0.0, 3, 1.4),        // 3: 共通の三日月の軌跡（別の形）
    ("metaknight_smash_trace", 0.0, 0.0, 4, 1.2),  // 4: 横スマの軌跡
    ("metaknight_s3_trace", 0.0, 0.0, 4, 1.4),     // 5: 横強の軌跡
    ("metaknight_win1_trace", 0.0, 0.0, 4, 1.2),   // 6: 勝利ポーズの軌跡
];
const CRESCENT_COMPARE_MODE: bool = false;
const CRESCENT_PICK: usize = 0;

/// 横B（ドリルラッシュ）: 近くの敵を軽く吸いこむ（この距離の中の敵を、毎フレームこの量だけ引き寄せる）
const SIDEB_PULL_RANGE: f32 = 60.0;
const SIDEB_PULL: f32 = 0.6;

/// CPUが使うときだけの動き
/// 空中で何もしていないとき、近くの敵が攻撃を始めたら、この確率で空中回避する
const CPU_AIR_DODGE_CHANCE: f32 = 0.85;
/// 地上で何もしていないとき、近くの敵の攻撃判定が出たら、この確率でジャストシールドする
const CPU_PARRY_CHANCE: f32 = 0.85;
const CPU_THREAT_RANGE: f32 = 50.0; // この距離より近い敵の攻撃に反応する
const CPU_DODGE_COOLDOWN: i32 = 30; // 一度反応したら、しばらく次の反応をしない
/// だいたいこのフレームに1回、「上スマをする合図」を出す（1800 = 30秒）。合図の瞬間に地上で何もしていなければ上スマ（それ以外のときは合図を捨てる）
const CPU_USMASH_EVERY: f32 = 1800.0;

/// 上スマ: 光の柱（ビーム）
/// パターン1: 真上・右・左の3本（間隔 BEAM_GAP） / パターン2: メタナイトを中心に4本（間隔 BEAM_GAP）
/// 使うたびにパターンが切り替わる。合図（細い光）が出てから BEAM_WARN フレーム後にビームになる
const BEAM_GAP: f32 = 80.0;
const BEAM_WARN: i32 = 60;
const BEAM_GROW: i32 = 4; // 横にふくらむまで
const BEAM_SHOW: i32 = 18; // 太いまま見えている時間
const BEAM_SHRINK: i32 = 8; // 細くなって消えるまで
const BEAM_COOLDOWN: i32 = 90; // 1回使ったら1.5秒はビームが出ない（上スマそのものは出せる）
/// 柱の下の端・上の端（メタナイトの足元からの高さ）
const BEAM_BOTTOM: f32 = -15.0;
const BEAM_TOP: f32 = 110.0;
/// 見た目: 光の剣を縦にして、縦に BEAM_LEN_SCALE 倍、横は合図のとき BEAM_THIN、ビームのとき BEAM_WIDE
const BEAM_LEN_SCALE: f32 = 12.0;
const BEAM_THIN: f32 = 0.6;
const BEAM_WIDE: f32 = 10.5;
/// エフェクトの基準点を柱のどこに置くか（0 = 下の端、0.5 = 真ん中）
const BEAM_ANCHOR: f32 = 0.0;
/// 見た目の柱をさらに上下にずらす（マイナスで下へ）。剣の光は基準点から少し離れて光り始めるので、その分を下げる
const BEAM_EFFECT_SHIFT: f32 = -32.0;
/// 当たり判定（1発で大きくふっとばす、電気属性）
const BEAM_DAMAGE: f32 = 18.0;
const BEAM_ANGLE: u64 = 85;
const BEAM_KBG: i32 = 85;
const BEAM_BKB: i32 = 60;
const BEAM_HIT_SIZE: f32 = 9.0;

/// ふっとばされやすさ（0.5 = ふっとぶ強さが半分）
const KNOCKBACK_TAKEN_MUL: f32 = 0.5;
/// 空下の動きの速さ
const DAIR_RATE: f32 = 0.5;
/// 下Bの動きの速さ
const DOWNB_RATE: f32 = 2.0;
/// 空中で横に動く速さの倍率
const AIR_MOBILITY: f32 = 1.3;
/// NBの出るまでの動きの速さ（0.5 = すきが2倍）
const NB_START_RATE: f32 = 0.5;
/// NBの連続ヒット（何フレームごと・ダメージ・大きさ）
const NB_HIT_EVERY: i32 = 4;
const NB_HIT_DAMAGE: f32 = 1.0;
const NB_HIT_SIZE: f32 = 13.0;
/// NBの最後のふっとばし
const NB_FINISH_DAMAGE: f32 = 12.0;
const NB_FINISH_KBG: i32 = 44;
const NB_FINISH_BKB: i32 = 90;
const NB_FINISH_SIZE: f32 = 14.0;

/// 離れた場所に出す攻撃判定の番号（メタナイト本来の攻撃は若い番号を使うので、後ろの番号を使う）
const REMOTE_ATTACK_IDS: [u64; 4] = [4, 5, 6, 7];

// ===== 光の剣 =====
const MAX_SWORDS: usize = 48;
static mut SW_ON: [[bool; MAX_SWORDS]; 8] = [[false; MAX_SWORDS]; 8];
static mut SW_WAIT: [[i32; MAX_SWORDS]; 8] = [[0; MAX_SWORDS]; 8]; // 現れるまでの残りフレーム
static mut SW_X: [[f32; MAX_SWORDS]; 8] = [[0.0; MAX_SWORDS]; 8];
static mut SW_Y: [[f32; MAX_SWORDS]; 8] = [[0.0; MAX_SWORDS]; 8];
static mut SW_VX: [[f32; MAX_SWORDS]; 8] = [[0.0; MAX_SWORDS]; 8];
static mut SW_VY: [[f32; MAX_SWORDS]; 8] = [[0.0; MAX_SWORDS]; 8];
static mut SW_ANG: [[f32; MAX_SWORDS]; 8] = [[0.0; MAX_SWORDS]; 8]; // 世界での向き（度。0 = 右、反時計回り）
static mut SW_T: [[i32; MAX_SWORDS]; 8] = [[0; MAX_SWORDS]; 8];
static mut SW_BOUNCED: [[bool; MAX_SWORDS]; 8] = [[false; MAX_SWORDS]; 8];
static mut SW_EFF: [[u32; MAX_SWORDS]; 8] = [[0; MAX_SWORDS]; 8];
static mut SW_AGE: [[i32; MAX_SWORDS]; 8] = [[0; MAX_SWORDS]; 8]; // エフェクトを出してから何フレームたったか
static mut SW_CAND: [[usize; MAX_SWORDS]; 8] = [[0; MAX_SWORDS]; 8]; // その剣の見た目の候補
static mut CAND_NOW: [usize; 8] = [0; 8];
static mut SW_HOME: [[i32; MAX_SWORDS]; 8] = [[0; MAX_SWORDS]; 8]; // 0 = ふつう, 1 = あとで止まって狙う, 2 = 狙って飛んでいる
static mut SW_EXTRA: [[i32; MAX_SWORDS]; 8] = [[0; MAX_SWORDS]; 8]; // のびた寿命

// 上スマの光の柱
const MAX_BEAMS: usize = 4;
static mut BM_ON: [[bool; MAX_BEAMS]; 8] = [[false; MAX_BEAMS]; 8];
static mut BM_X: [[f32; MAX_BEAMS]; 8] = [[0.0; MAX_BEAMS]; 8];
static mut BM_BASE: [f32; 8] = [0.0; 8];
static mut BM_EFF: [[u32; MAX_BEAMS]; 8] = [[0; MAX_BEAMS]; 8];
static mut BM_AGE: [[i32; MAX_BEAMS]; 8] = [[0; MAX_BEAMS]; 8];
static mut BM_T: [i32; 8] = [0; 8];
static mut BM_PATTERN: [usize; 8] = [0; 8];
static mut BM_COOL: [i32; 8] = [0; 8];

// 弱連打の締めの斬撃
static mut CR_ON: [bool; 8] = [false; 8];
static mut CR_WAIT: [i32; 8] = [0; 8];
static mut CR_T: [i32; 8] = [0; 8];
static mut CR_X: [f32; 8] = [0.0; 8];
static mut CR_Y: [f32; 8] = [0.0; 8];
static mut CR_LR: [f32; 8] = [1.0; 8];
static mut CR_EFF: [u32; 8] = [0; 8];
static mut CR_AGE: [i32; 8] = [0; 8];
static mut CR_CAND: [usize; 8] = [0; 8];
static mut CR_STARTED: [bool; 8] = [false; 8];
static mut CAND_STARTED: [bool; 8] = [false; 8];

static mut PREV_ST: [i32; 8] = [-1; 8];
static mut STALL_Y: [f32; 8] = [0.0; 8];
static mut RAND_STATE: u32 = 0x1234_5678;
static mut CPU_THREAT_PREV: [bool; 8] = [false; 8];
static mut CPU_HITBOX_PREV: [bool; 8] = [false; 8];
static mut CPU_DODGE_COOL: [i32; 8] = [0; 8];
static mut NB_T: [i32; 8] = [0; 8];
static mut PREV_MOTION: [u64; 8] = [0; 8];
static mut PREV_FRAME: [f32; 8] = [0.0; 8];
static mut REMOTE_NEXT: [usize; 8] = [0; 8];
static mut REMOTE_CLEAR: [[i32; 4]; 8] = [[0; 4]; 8];


extern "C" {
    #[link_name = "\u{1}_ZN3lib9SingletonIN3app14FighterManagerEE9instance_E"]
    static FIGHTER_MANAGER: *mut app::FighterManager;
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

/// 敵か（自分でもチームメイトでもない、生きているファイター）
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

/// 「真上 = 0度、右回り、右向きのとき」の角度を、世界での向き（0 = 右、反時計回り）に直す
fn world_angle(user_deg: f32, lr: f32) -> f32 {
    let a = 90.0 - user_deg;
    if lr > 0.0 { a } else { 180.0 - a }
}

unsafe fn flash(boma: *mut app::BattleObjectModuleAccessor, x: f32, y: f32, scale: f32) {
    let pos = Vector3f { x, y, z: 0.0 };
    let rot = Vector3f { x: 0.0, y: 0.0, z: 0.0 };
    EffectModule::req(boma, Hash40::new("sys_smash_flash"), &pos, &rot, scale, 0, -1, false, 0);
}

unsafe fn sword_effect(boma: *mut app::BattleObjectModuleAccessor, x: f32, y: f32, ang: f32, cand: usize) -> u32 {
    let (name, rot_off, _, scale) = SWORD_CANDIDATES[cand];
    let pos = Vector3f { x, y, z: 0.0 };
    let rot = Vector3f { x: 0.0, y: 0.0, z: ang + rot_off };
    let h = EffectModule::req(boma, Hash40::new(name), &pos, &rot, scale, 0, -1, false, 0) as u32;
    if h != 0 {
        // エフェクトのもとの形は「上向き」なので、横 = x と z を太くする
        let w = scale * SWORD_WIDTH_MUL;
        EffectModule::set_scale(boma, h, &Vector3f { x: w, y: scale, z: w });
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

/// 光の剣を1本予約する（order 番目に現れる。ang = 世界での向き、度）
unsafe fn queue_sword(e: usize, x: f32, y: f32, ang: f32, order: i32) -> usize {
    // 空きがなければ、一番長く飛んでいる剣を消して入れかえる
    let k = match SW_ON[e].iter().position(|&on| !on) {
        Some(k) => k,
        None => {
            let mut oldest = 0;
            for i in 1..MAX_SWORDS {
                if SW_T[e][i] > SW_T[e][oldest] {
                    oldest = i;
                }
            }
            if let Some(me) = fighter_at(e as i32) {
                kill_sword(me, e, oldest);
            }
            oldest
        }
    };
    SW_ON[e][k] = true;
    SW_WAIT[e][k] = order * SWORD_GAP;
    SW_X[e][k] = x;
    SW_Y[e][k] = y;
    SW_ANG[e][k] = ang;
    let a = ang.to_radians();
    SW_VX[e][k] = a.cos() * SWORD_SPEED;
    SW_VY[e][k] = a.sin() * SWORD_SPEED;
    SW_T[e][k] = 0;
    SW_BOUNCED[e][k] = false;
    SW_EFF[e][k] = 0;
    SW_CAND[e][k] = if SWORD_COMPARE_MODE { CAND_NOW[e] } else { SWORD_PICK };
    SW_HOME[e][k] = 0;
    SW_EXTRA[e][k] = 0;
    k
}

unsafe fn kill_sword(boma: *mut app::BattleObjectModuleAccessor, e: usize, k: usize) {
    SW_ON[e][k] = false;
    let h = SW_EFF[e][k];
    if h != 0 {
        EffectModule::kill(boma, h, false, false);
        SW_EFF[e][k] = 0;
    }
}

unsafe fn wall_hit(boma: *mut app::BattleObjectModuleAccessor, x: f32, y: f32, dx: f32, dy: f32) -> bool {
    let from = Vector2f { x, y };
    let dir = Vector2f { x: dx, y: dy };
    (GroundModule::ray_check(boma, &from, &dir, true) as u64) != 0
}

unsafe fn update_swords(fighter: &mut L2CFighterCommon, e: usize) {
    let boma = fighter.module_accessor;
    for k in 0..MAX_SWORDS {
        if !SW_ON[e][k] {
            continue;
        }
        // まだ現れる順番が来ていない
        if SW_WAIT[e][k] > 0 {
            SW_WAIT[e][k] -= 1;
            if SW_WAIT[e][k] > 0 {
                continue;
            }
        }
        if SW_T[e][k] == 0 {
            SW_EFF[e][k] = sword_effect(boma, SW_X[e][k], SW_Y[e][k], SW_ANG[e][k], SW_CAND[e][k]);
            SW_AGE[e][k] = 0;
            flash(boma, SW_X[e][k], SW_Y[e][k], 0.4);
        }
        SW_T[e][k] += 1;
        let t = SW_T[e][k];

        // 空上の剣: しばらく飛んだら止まり、そのあと一番近い敵を狙って飛ぶ
        if SW_HOME[e][k] == 1 {
            if t == SWORD_HOLD + UAIR_FLY_BEFORE_STOP {
                SW_VX[e][k] = 0.0;
                SW_VY[e][k] = 0.0;
                SW_EXTRA[e][k] = UAIR_HOVER + UAIR_HOME_FLY;
                flash(boma, SW_X[e][k], SW_Y[e][k], 0.3);
            } else if t == SWORD_HOLD + UAIR_FLY_BEFORE_STOP + UAIR_HOVER {
                let (sx, sy) = (SW_X[e][k], SW_Y[e][k]);
                let ang = match nearest_enemy_pos(e, sx, sy) {
                    Some((tx, ty)) => (ty - sy).atan2(tx - sx).to_degrees(),
                    None => -90.0,
                };
                SW_ANG[e][k] = ang;
                SW_VX[e][k] = ang.to_radians().cos() * UAIR_HOME_SPEED;
                SW_VY[e][k] = ang.to_radians().sin() * UAIR_HOME_SPEED;
                SW_HOME[e][k] = 2;
                flash(boma, sx, sy, 0.4);
            }
        }

        if t > SWORD_HOLD {
            // 地形にぶつかったら、1回だけ跳ね返る
            let (x, y) = (SW_X[e][k], SW_Y[e][k]);
            let (vx, vy) = (SW_VX[e][k], SW_VY[e][k]);
            let hit_h = vx.abs() > 0.01 && wall_hit(boma, x, y, vx, 0.0);
            let hit_v = vy.abs() > 0.01 && wall_hit(boma, x, y, 0.0, vy);
            if hit_h || hit_v {
                if SW_BOUNCED[e][k] {
                    flash(boma, x, y, 0.4);
                    kill_sword(boma, e, k);
                    continue;
                }
                SW_BOUNCED[e][k] = true;
                if hit_h {
                    SW_VX[e][k] = -vx;
                }
                if hit_v {
                    SW_VY[e][k] = -vy;
                }
                SW_ANG[e][k] = SW_VY[e][k].atan2(SW_VX[e][k]).to_degrees();
                flash(boma, x, y, 0.3);
            }
            SW_X[e][k] += SW_VX[e][k];
            SW_Y[e][k] += SW_VY[e][k];

            // 敵に触れたら: シールド中なら何もせず消える。そうでなければ当てて消える
            let mut gone = false;
            for i in 0..fighter_count() {
                let tb = match fighter_at(i) {
                    Some(tb) => tb,
                    None => continue,
                };
                if !is_enemy(e, i, tb) {
                    continue;
                }
                let tx = PostureModule::pos_x(tb);
                let ty = PostureModule::pos_y(tb) + 8.0;
                let dx = tx - SW_X[e][k];
                let dy = ty - SW_Y[e][k];
                if dx * dx + dy * dy > SWORD_HIT_RANGE * SWORD_HIT_RANGE {
                    continue;
                }
                let ts = StatusModule::status_kind(tb);
                let guarding = ts == *FIGHTER_STATUS_KIND_GUARD_ON || ts == *FIGHTER_STATUS_KIND_GUARD || ts == *FIGHTER_STATUS_KIND_GUARD_DAMAGE;
                if !guarding {
                    remote_attack(fighter, e, tx, ty, SWORD_DAMAGE, 361, SWORD_KBG, SWORD_BKB, 8.0);
                }
                flash(boma, SW_X[e][k], SW_Y[e][k], 0.5);
                gone = true;
                break;
            }
            if gone {
                kill_sword(boma, e, k);
                continue;
            }
        }

        // 見た目を合わせる（消えていたら出し直す）
        let mut h = SW_EFF[e][k];
        if h == 0 || !EffectModule::is_exist_effect(boma, h) {
            h = sword_effect(boma, SW_X[e][k], SW_Y[e][k], SW_ANG[e][k], SW_CAND[e][k]);
            SW_EFF[e][k] = h;
            SW_AGE[e][k] = 0;
        }
        if h != 0 {
            EffectModule::set_pos(boma, h, &Vector3f { x: SW_X[e][k], y: SW_Y[e][k], z: 0.0 });
            EffectModule::set_rot(boma, h, &Vector3f { x: 0.0, y: 0.0, z: SW_ANG[e][k] + SWORD_CANDIDATES[SW_CAND[e][k]].1 });
            // 出し直したときも、最初から SWORD_FREEZE_AT フレーム分は再生させてから止める
            if SW_AGE[e][k] >= SWORD_CANDIDATES[SW_CAND[e][k]].2 {
                EffectModule::set_rate(boma, h, 0.0);
            } else {
                EffectModule::set_rate(boma, h, 1.0);
            }
            SW_AGE[e][k] += 1;
        }

        if t > SWORD_HOLD + SWORD_FLY + SW_EXTRA[e][k] {
            kill_sword(boma, e, k);
        }
    }
}

/// 近くの敵を、(cx, cy) の方へ少し引き寄せる
unsafe fn pull_enemies(e: usize, cx: f32, cy: f32) {
    for i in 0..fighter_count() {
        if let Some(tb) = fighter_at(i) {
            if !is_enemy(e, i, tb) {
                continue;
            }
            let dx = cx - PostureModule::pos_x(tb);
            let dy = cy - (PostureModule::pos_y(tb) + 8.0);
            let d = (dx * dx + dy * dy).sqrt();
            if d < 8.0 || d > SIDEB_PULL_RANGE {
                continue;
            }
            // 地上にいる相手は横だけ引き寄せる（地面にめりこまないように）
            let on_ground = StatusModule::situation_kind(tb) == *SITUATION_KIND_GROUND;
            let py = if on_ground { 0.0 } else { dy / d * SIDEB_PULL };
            PostureModule::add_pos(tb, &Vector3f { x: dx / d * SIDEB_PULL, y: py, z: 0.0 });
        }
    }
}

unsafe fn rand01() -> f32 {
    RAND_STATE = RAND_STATE.wrapping_mul(1103515245).wrapping_add(12345);
    ((RAND_STATE >> 16) & 0x7FFF) as f32 / 32767.0
}

/// コンピューターが操作しているか
unsafe fn is_cpu(e: usize) -> bool {
    if FIGHTER_MANAGER.is_null() {
        return false;
    }
    let info = FighterManager::get_fighter_information(FIGHTER_MANAGER, app::FighterEntryID(e as i32));
    !info.is_null() && FighterInformation::is_operation_cpu(info)
}

/// 敵が攻撃の動きを始めているか（攻撃判定が出る前から分かる。スマッシュの溜め中は除く）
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

/// 近くの敵の様子: (攻撃を始めている, 攻撃判定が出ている)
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

/// CPUが使うときだけの動き（空中回避の反応・ときどき上スマ）
unsafe fn cpu_brain(boma: *mut app::BattleObjectModuleAccessor, e: usize, st: i32, x: f32, y: f32) {
    if !is_cpu(e) {
        return;
    }
    let in_air = StatusModule::situation_kind(boma) == *SITUATION_KIND_AIR;

    // 空中で何もしていないとき、攻撃に反応して空中回避
    // （攻撃判定が出るのを待たず、敵が攻撃の動きを始めた時点で反応するので、回避が早く始まる）
    if CPU_DODGE_COOL[e] > 0 {
        CPU_DODGE_COOL[e] -= 1;
    }
    let (motion, hitbox) = threat_near(e, x, y);
    let threat = motion || hitbox;
    let air_idle = in_air
        && (st == *FIGHTER_STATUS_KIND_FALL
            || st == *FIGHTER_STATUS_KIND_FALL_AERIAL
            || st == *FIGHTER_STATUS_KIND_JUMP
            || st == *FIGHTER_STATUS_KIND_JUMP_AERIAL);
    // 攻撃が「始まった瞬間」に1回だけ、確率で決める（毎フレーム決めると、ほぼ100%になってしまうため）
    if threat && !CPU_THREAT_PREV[e] && air_idle && CPU_DODGE_COOL[e] <= 0 {
        if rand01() < CPU_AIR_DODGE_CHANCE {
            StatusModule::change_status_request_from_script(boma, *FIGHTER_STATUS_KIND_ESCAPE_AIR, true);
            CPU_DODGE_COOL[e] = CPU_DODGE_COOLDOWN;
        }
    }
    CPU_THREAT_PREV[e] = threat;

    // 地上で何もしていないとき、攻撃判定が出た瞬間にシールドを張る
    // （張り始めの数フレームがジャストシールドになるので、当たる直前に張るため「判定が出た瞬間」で反応する）
    let ground_idle_now = !in_air
        && (st == *FIGHTER_STATUS_KIND_WAIT
            || st == *FIGHTER_STATUS_KIND_WALK
            || st == *FIGHTER_STATUS_KIND_DASH
            || st == *FIGHTER_STATUS_KIND_RUN
            || st == *FIGHTER_STATUS_KIND_TURN
            || st == *FIGHTER_STATUS_KIND_TURN_DASH
            || st == *FIGHTER_STATUS_KIND_TURN_RUN
            || st == *FIGHTER_STATUS_KIND_SQUAT_WAIT
            || st == *FIGHTER_STATUS_KIND_LANDING);
    if hitbox && !CPU_HITBOX_PREV[e] && ground_idle_now && CPU_DODGE_COOL[e] <= 0 {
        if rand01() < CPU_PARRY_CHANCE {
            StatusModule::change_status_request_from_script(boma, *FIGHTER_STATUS_KIND_GUARD_ON, true);
            CPU_DODGE_COOL[e] = CPU_DODGE_COOLDOWN;
        }
    }
    CPU_HITBOX_PREV[e] = hitbox;

    // ときどき「上スマをする合図」。合図の瞬間に地上で何もしていなければ上スマ、そうでなければ合図はなかったことにする
    if rand01() < 1.0 / CPU_USMASH_EVERY && !in_air {
        let ground_idle = st == *FIGHTER_STATUS_KIND_WAIT
            || st == *FIGHTER_STATUS_KIND_WALK
            || st == *FIGHTER_STATUS_KIND_DASH
            || st == *FIGHTER_STATUS_KIND_RUN
            || st == *FIGHTER_STATUS_KIND_TURN
            || st == *FIGHTER_STATUS_KIND_TURN_DASH
            || st == *FIGHTER_STATUS_KIND_TURN_RUN
            || st == *FIGHTER_STATUS_KIND_SQUAT_WAIT;
        if ground_idle {
            StatusModule::change_status_request_from_script(boma, *FIGHTER_STATUS_KIND_ATTACK_HI4_START, true);
        }
    }
}

/// 自分より上（横の範囲内）に敵がいるか
unsafe fn enemy_above(e: usize, x: f32, y: f32) -> bool {
    for i in 0..fighter_count() {
        if let Some(tb) = fighter_at(i) {
            if !is_enemy(e, i, tb) {
                continue;
            }
            let tx = PostureModule::pos_x(tb);
            let ty = PostureModule::pos_y(tb);
            if ty > y + UAIR_BLOCK_HEIGHT && (tx - x).abs() < UAIR_BLOCK_WIDTH {
                return true;
            }
        }
    }
    false
}

unsafe fn crescent_effect(boma: *mut app::BattleObjectModuleAccessor, e: usize) -> u32 {
    let (name, rx, rz, _, scale) = CRESCENT_CANDIDATES[CR_CAND[e]];
    let pos = Vector3f { x: CR_X[e], y: CR_Y[e], z: 0.0 };
    let ry = if CR_LR[e] > 0.0 { 0.0 } else { 180.0 };
    let rot = Vector3f { x: rx, y: ry, z: rz };
    EffectModule::req(boma, Hash40::new(name), &pos, &rot, scale, 0, -1, false, 0) as u32
}

unsafe fn kill_crescent(boma: *mut app::BattleObjectModuleAccessor, e: usize) {
    CR_ON[e] = false;
    if CR_EFF[e] != 0 {
        EffectModule::kill(boma, CR_EFF[e], false, false);
        CR_EFF[e] = 0;
    }
}

/// 縦長のカプセルの攻撃判定（x の位置で、y1 から y2 まで）。電気属性で1発
unsafe fn beam_attack(fighter: &mut L2CFighterCommon, id: u64, x: f32, y1: f32, y2: f32) {
    let boma = fighter.module_accessor;
    let lr = PostureModule::lr(boma);
    let px = PostureModule::pos_x(boma);
    let py = PostureModule::pos_y(boma);
    let z = (x - px) * lr;
    macros::ATTACK(
        fighter, id, 1, Hash40::new("top"), BEAM_DAMAGE, BEAM_ANGLE, BEAM_KBG, 0, BEAM_BKB, BEAM_HIT_SIZE,
        0.0, y1 - py, z, Some(0.0), Some(y2 - py), Some(z),
        1.2, 1.0, *ATTACK_SETOFF_KIND_ON, *ATTACK_LR_CHECK_POS, false, 0, 0.0, 0,
        false, false, false, false, true,
        *COLLISION_SITUATION_MASK_GA, *COLLISION_CATEGORY_MASK_ALL, *COLLISION_PART_MASK_ALL, false,
        Hash40::new("collision_attr_elec"), *ATTACK_SOUND_LEVEL_L, *COLLISION_SOUND_ATTR_ELEC, *ATTACK_REGION_NONE,
    );
}

unsafe fn beam_effect(boma: *mut app::BattleObjectModuleAccessor, x: f32, base: f32) -> u32 {
    let (name, rot_off, _, scale) = SWORD_CANDIDATES[SWORD_PICK];
    let y = base + BEAM_BOTTOM + (BEAM_TOP - BEAM_BOTTOM) * BEAM_ANCHOR + BEAM_EFFECT_SHIFT;
    let pos = Vector3f { x, y, z: 0.0 };
    let rot = Vector3f { x: 0.0, y: 0.0, z: 90.0 + rot_off };
    EffectModule::req(boma, Hash40::new(name), &pos, &rot, scale, 0, -1, false, 0) as u32
}

unsafe fn kill_beams(boma: *mut app::BattleObjectModuleAccessor, e: usize) {
    for b in 0..MAX_BEAMS {
        if BM_EFF[e][b] != 0 {
            EffectModule::kill(boma, BM_EFF[e][b], false, false);
            BM_EFF[e][b] = 0;
        }
        BM_ON[e][b] = false;
    }
}

/// 上スマ: 光の柱を出す
unsafe fn start_beams(boma: *mut app::BattleObjectModuleAccessor, e: usize, x: f32, y: f32) {
    kill_beams(boma, e);
    let offs: &[f32] = if BM_PATTERN[e] == 0 {
        &[0.0, BEAM_GAP, -BEAM_GAP]
    } else {
        &[-BEAM_GAP * 1.5, -BEAM_GAP * 0.5, BEAM_GAP * 0.5, BEAM_GAP * 1.5]
    };
    BM_PATTERN[e] = (BM_PATTERN[e] + 1) % 2;
    BM_BASE[e] = y;
    BM_T[e] = 0;
    for (b, o) in offs.iter().enumerate() {
        BM_ON[e][b] = true;
        BM_X[e][b] = x + o;
        BM_EFF[e][b] = 0;
        BM_AGE[e][b] = 0;
        flash(boma, x + o, y + 2.0, 0.6);
    }
    BM_COOL[e] = BEAM_COOLDOWN;
}

unsafe fn update_beams(fighter: &mut L2CFighterCommon, e: usize) {
    let boma = fighter.module_accessor;
    if BM_COOL[e] > 0 {
        BM_COOL[e] -= 1;
    }
    if !BM_ON[e].iter().any(|&on| on) {
        return;
    }
    BM_T[e] += 1;
    let t = BM_T[e];
    let end = BEAM_WARN + BEAM_GROW + BEAM_SHOW + BEAM_SHRINK;
    if t > end {
        kill_beams(boma, e);
        return;
    }
    // 横幅: 合図の間は細く、そのあとふくらんで、最後に細くなる
    let width = if t <= BEAM_WARN {
        BEAM_THIN
    } else if t <= BEAM_WARN + BEAM_GROW {
        BEAM_THIN + (BEAM_WIDE - BEAM_THIN) * (t - BEAM_WARN) as f32 / BEAM_GROW as f32
    } else if t <= BEAM_WARN + BEAM_GROW + BEAM_SHOW {
        BEAM_WIDE
    } else {
        let r = (end - t) as f32 / BEAM_SHRINK as f32;
        BEAM_THIN + (BEAM_WIDE - BEAM_THIN) * r
    };
    let base = BM_BASE[e];
    let freeze_at = SWORD_CANDIDATES[SWORD_PICK].2;
    let scale = SWORD_CANDIDATES[SWORD_PICK].3;
    for b in 0..MAX_BEAMS {
        if !BM_ON[e][b] {
            continue;
        }
        let x = BM_X[e][b];
        // ビームが現れた瞬間に、1発の攻撃判定（2フレーム後に消える）
        if t == BEAM_WARN + 1 {
            let slot = b % REMOTE_ATTACK_IDS.len();
            beam_attack(fighter, REMOTE_ATTACK_IDS[slot], x, base + BEAM_BOTTOM, base + BEAM_TOP);
            REMOTE_CLEAR[e][slot] = 2;
            flash(boma, x, base + 10.0, 1.0);
        }
        let mut h = BM_EFF[e][b];
        if h == 0 || !EffectModule::is_exist_effect(boma, h) {
            h = beam_effect(boma, x, base);
            BM_EFF[e][b] = h;
            BM_AGE[e][b] = 0;
        }
        if h != 0 {
            // エフェクトのもとの形は上向きなので、縦 = y を長く、横 = x と z を幅に
            let w = scale * width;
            EffectModule::set_scale(boma, h, &Vector3f { x: w, y: scale * BEAM_LEN_SCALE, z: w });
            let rate = if BM_AGE[e][b] >= freeze_at { 0.0 } else { 1.0 };
            EffectModule::set_rate(boma, h, rate);
            BM_AGE[e][b] += 1;
        }
    }
}

/// 弱連打の締めの斬撃を動かす
unsafe fn update_crescent(fighter: &mut L2CFighterCommon, e: usize) {
    let boma = fighter.module_accessor;
    if !CR_ON[e] {
        return;
    }
    if CR_WAIT[e] > 0 {
        CR_WAIT[e] -= 1;
        if CR_WAIT[e] > 0 {
            return;
        }
        // 出す瞬間の位置（メタナイトの目の前）
        CR_LR[e] = PostureModule::lr(boma);
        CR_X[e] = PostureModule::pos_x(boma) + CR_LR[e] * 12.0;
        CR_Y[e] = PostureModule::pos_y(boma) + 8.0;
        CR_EFF[e] = crescent_effect(boma, e);
        CR_AGE[e] = 0;
    }
    CR_T[e] += 1;
    CR_X[e] += CR_LR[e] * CRESCENT_SPEED;
    // 壁に当たったら消える
    if wall_hit(boma, CR_X[e], CR_Y[e], CR_LR[e] * CRESCENT_SPEED, 0.0) || CR_T[e] > CRESCENT_LIFE {
        kill_crescent(boma, e);
        return;
    }
    // 敵に触れたら当てて消える（シールドには普通に当たる）
    for i in 0..fighter_count() {
        let tb = match fighter_at(i) {
            Some(tb) => tb,
            None => continue,
        };
        if !is_enemy(e, i, tb) {
            continue;
        }
        let tx = PostureModule::pos_x(tb);
        let ty = PostureModule::pos_y(tb) + 8.0;
        let (dx, dy) = (tx - CR_X[e], ty - CR_Y[e]);
        if dx * dx + dy * dy <= CRESCENT_RANGE * CRESCENT_RANGE {
            remote_attack(fighter, e, tx, ty, CRESCENT_DAMAGE, 361, CRESCENT_KBG, CRESCENT_BKB, 10.0);
            flash(boma, CR_X[e], CR_Y[e], 0.6);
            kill_crescent(boma, e);
            return;
        }
    }
    let mut h = CR_EFF[e];
    if h == 0 || !EffectModule::is_exist_effect(boma, h) {
        h = crescent_effect(boma, e);
        CR_EFF[e] = h;
        CR_AGE[e] = 0;
    }
    if h != 0 {
        EffectModule::set_pos(boma, h, &Vector3f { x: CR_X[e], y: CR_Y[e], z: 0.0 });
        let rate = if CR_AGE[e] >= CRESCENT_CANDIDATES[CR_CAND[e]].3 { 0.0 } else { 1.0 };
        EffectModule::set_rate(boma, h, rate);
        CR_AGE[e] += 1;
    }
}

/// 一番近い敵の体の位置
unsafe fn nearest_enemy_pos(e: usize, x: f32, y: f32) -> Option<(f32, f32)> {
    let mut best: Option<(f32, f32)> = None;
    let mut best_d = f32::MAX;
    for i in 0..fighter_count() {
        if let Some(tb) = fighter_at(i) {
            if !is_enemy(e, i, tb) {
                continue;
            }
            let tx = PostureModule::pos_x(tb);
            let ty = PostureModule::pos_y(tb) + 8.0;
            let d = (tx - x) * (tx - x) + (ty - y) * (ty - y);
            if d < best_d {
                best_d = d;
                best = Some((tx, ty));
            }
        }
    }
    best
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
    // ふっとばされやすさを下げる（毎フレームかけ直す）
    DamageModule::set_reaction_mul(boma, KNOCKBACK_TAKEN_MUL);
    let st = StatusModule::status_kind(boma);
    let m = MotionModule::motion_kind(boma);
    let prev = PREV_ST[e];
    let prev_m = PREV_MOTION[e];
    PREV_ST[e] = st;
    PREV_MOTION[e] = m;

    if st == *FIGHTER_STATUS_KIND_ENTRY {
        CAND_NOW[e] = 0;
        CAND_STARTED[e] = false;
        CR_CAND[e] = 0;
        CR_STARTED[e] = false;
    }
    if (st == *FIGHTER_STATUS_KIND_DEAD || st == *FIGHTER_STATUS_KIND_ENTRY) && CR_ON[e] {
        kill_crescent(boma, e);
    }
    if st == *FIGHTER_STATUS_KIND_DEAD || st == *FIGHTER_STATUS_KIND_ENTRY {
        kill_beams(boma, e);
        BM_COOL[e] = 0;
    }
    if st == *FIGHTER_STATUS_KIND_DEAD || st == *FIGHTER_STATUS_KIND_ENTRY {
        for k in 0..MAX_SWORDS {
            if SW_ON[e][k] {
                kill_sword(boma, e, k);
            }
        }
        return;
    }

    let lr = PostureModule::lr(boma);
    let x = PostureModule::pos_x(boma);
    let y = PostureModule::pos_y(boma);
    let started = st != prev;
    // 同じ技をもう一度出したとき（動きが最初からやり直された）も「新しく始まった」とみなす
    let mf = MotionModule::frame(boma);
    let restarted = mf + 1.0 < PREV_FRAME[e];
    PREV_FRAME[e] = mf;
    let new_motion = m != prev_m || restarted;

    // 横スマ: 3本（同じ場所から、真横・少し上・もう少し上）
    if st == *FIGHTER_STATUS_KIND_ATTACK_S4 && started {
        // 見比べモード: 横スマのたびに次の候補へ（試合の最初の横スマは1番目）
        if SWORD_COMPARE_MODE {
            if CAND_STARTED[e] {
                CAND_NOW[e] = (CAND_NOW[e] + 1) % SWORD_CANDIDATES.len();
            }
            CAND_STARTED[e] = true;
            for n in 0..=CAND_NOW[e] {
                flash(boma, x, y + 26.0 + n as f32 * 5.0, 0.3);
            }
        }
        for (n, up) in [0.0f32, 10.0, 20.0].iter().enumerate() {
            queue_sword(e, x + lr * 16.0, y + 4.0, world_angle(90.0 - up, lr), n as i32);
        }
    }
    // 下強: 1本（向いている方から少し下へ）
    if st == *FIGHTER_STATUS_KIND_ATTACK_LW3 && started {
        queue_sword(e, x + lr * 6.0, y + 8.0, world_angle(105.0, lr), 0);
    }
    // 上強: 真上に、空上と同じ「止まってから狙って飛ぶ」剣を1本（高さの条件なし）
    if st == *FIGHTER_STATUS_KIND_ATTACK_HI3 && started {
        let k = queue_sword(e, x, y + 20.0, world_angle(0.0, lr), 0);
        SW_HOME[e][k] = 1;
    }
    // 横B: 近くの敵を軽く吸いこむ
    const SIDEB_MOTIONS: [&str; 6] = [
        "special_s_start", "special_air_s_start", "special_s_drill",
        "special_air_s_drill", "special_s_end", "special_air_s_end",
    ];
    if SIDEB_MOTIONS.iter().any(|n| m == hash40(n)) {
        pull_enemies(e, x, y + 8.0);
    }
    // 下スマ: 4本（横スマの下2本を、前と後ろに）
    if st == *FIGHTER_STATUS_KIND_ATTACK_LW4 && started {
        queue_sword(e, x + lr * 16.0, y + 4.0, world_angle(90.0, lr), 0);
        queue_sword(e, x - lr * 16.0, y + 4.0, world_angle(90.0, -lr), 1);
        queue_sword(e, x + lr * 16.0, y + 4.0, world_angle(80.0, lr), 2);
        queue_sword(e, x - lr * 16.0, y + 4.0, world_angle(80.0, -lr), 3);
    }

    if st == *FIGHTER_STATUS_KIND_ATTACK_AIR && (started || new_motion) {
        let cy = y + 8.0;
        if m == hash40("attack_air_n") {
            // 空N: 一番近い敵へ1本、そこから15度下へ傾けた1本
            let aim = match nearest_enemy_pos(e, x, cy) {
                Some((tx, ty)) => (ty - cy).atan2(tx - x).to_degrees(),
                None => if lr > 0.0 { 0.0 } else { 180.0 },
            };
            // 「下へ傾ける」= 真下（-90度）に近づける向きに15度回す
            let down = if aim.to_radians().cos() >= 0.0 { aim - 15.0 } else { aim + 15.0 };
            queue_sword(e, x, cy, aim, 0);
            queue_sword(e, x, cy, down, 1);
        } else if m == hash40("attack_air_f") {
            // 空前: 目の前に3本（80度・100度・120度）
            for (n, d) in [80.0f32, 100.0, 120.0].iter().enumerate() {
                queue_sword(e, x + lr * 14.0, cy, world_angle(*d, lr), n as i32);
            }
        } else if m == hash40("attack_air_b") {
            // 空後: 後ろに2本（280度・260度）
            for (n, d) in [280.0f32, 260.0].iter().enumerate() {
                queue_sword(e, x - lr * 14.0, cy, world_angle(*d, lr), n as i32);
            }
        } else if m == hash40("attack_air_hi") {
            // 空上: 上スマと同じ形で4本。自分より上に敵がいるときは出さない
            if !enemy_above(e, x, y) {
                for (n, d) in [7.0f32, -7.0, 21.0, -21.0].iter().enumerate() {
                    let k = queue_sword(e, x, y + 20.0, world_angle(*d, lr), n as i32);
                    SW_HOME[e][k] = 1;
                }
            }
        } else if m == hash40("attack_air_lw") {
            // 空下: 斬撃に合わせて、下向きに4本並べる
            // 後ろ側に出す剣ほど後ろ下へ、前側ほど前下へ向けて、広がるように
            for (n, d) in [215.0f32, 195.0, 165.0, 145.0].iter().enumerate() {
                let ox = lr * (n as f32 - 1.5) * 6.0;
                queue_sword(e, x + ox, y + 6.0, world_angle(*d, lr), n as i32);
            }
        }
    }
    // 空下: 動き全体を0.5倍速に
    if st == *FIGHTER_STATUS_KIND_ATTACK_AIR && m == hash40("attack_air_lw") {
        MotionModule::set_rate(boma, DAIR_RATE);
    }

    let in_air = StatusModule::situation_kind(boma) == *SITUATION_KIND_AIR;

    // 空N・空前・空下・空上の間は落ちない
    let stall = st == *FIGHTER_STATUS_KIND_ATTACK_AIR
        && in_air
        && (m == hash40("attack_air_n") || m == hash40("attack_air_f") || m == hash40("attack_air_lw") || m == hash40("attack_air_hi"));
    if stall {
        if started || new_motion {
            STALL_Y[e] = y;
        }
        KineticModule::clear_speed_energy_id(boma, *FIGHTER_KINETIC_ENERGY_ID_GRAVITY);
        let dy = STALL_Y[e] - PostureModule::pos_y(boma);
        if dy.abs() > 0.001 {
            PostureModule::add_pos(boma, &Vector3f { x: 0.0, y: dy, z: 0.0 });
        }
    }

    // 空中で横に動く速さを1.3倍に（ジャンプ・落下・空中攻撃の間だけ。ふっとび中は変えない）
    if in_air
        && (st == *FIGHTER_STATUS_KIND_JUMP
            || st == *FIGHTER_STATUS_KIND_JUMP_AERIAL
            || st == *FIGHTER_STATUS_KIND_FALL
            || st == *FIGHTER_STATUS_KIND_FALL_AERIAL
            || st == *FIGHTER_STATUS_KIND_ATTACK_AIR)
    {
        let sx = KineticModule::get_sum_speed_x(boma, *KINETIC_ENERGY_RESERVE_ATTRIBUTE_MAIN);
        let add = sx * (AIR_MOBILITY - 1.0);
        if add.abs() > 0.001 {
            PostureModule::add_pos(boma, &Vector3f { x: add, y: 0.0, z: 0.0 });
        }
    }

    // 下B: 動き全体を2倍速に
    const DOWNB_MOTIONS: [&str; 14] = [
        "special_lw_start", "special_air_lw_start", "special_lw", "special_air_lw",
        "special_lw_end", "special_air_lw_end", "special_lw_f", "special_air_lw_f",
        "special_lw_b", "special_air_lw_b", "special_lw_sub_f", "special_lw_sub_b",
        "special_lw_sub_air_f", "special_lw_sub_air_b",
    ];
    if DOWNB_MOTIONS.iter().any(|n| m == hash40(n)) {
        MotionModule::set_rate(boma, DOWNB_RATE);
    }

    // NB（マッハトルネイド）
    if m == hash40("special_n_start") || m == hash40("special_air_n_start") {
        MotionModule::set_rate(boma, NB_START_RATE);
        NB_T[e] = 0;
    }
    if m == hash40("special_n_spin") || m == hash40("special_air_n_spin") {
        // 元の攻撃判定（0番）を消す。1番の「吸いこみ」はそのまま
        AttackModule::clear(boma, 0, false);
        if NB_T[e] % NB_HIT_EVERY == 0 {
            remote_attack(fighter, e, x, y + 8.0, NB_HIT_DAMAGE, 366, 100, 20, NB_HIT_SIZE);
        }
        NB_T[e] += 1;
    }
    if (m == hash40("special_n_end") || m == hash40("special_air_n_end")) && new_motion {
        // 終わる瞬間に、強い攻撃判定でふっとばす
        remote_attack(fighter, e, x, y + 8.0, NB_FINISH_DAMAGE, 361, NB_FINISH_KBG, NB_FINISH_BKB, NB_FINISH_SIZE);
        flash(boma, x, y + 8.0, 0.8);
    }

    // シールドを張る・解除する動きを速く
    if st == *FIGHTER_STATUS_KIND_GUARD_ON || st == *FIGHTER_STATUS_KIND_GUARD_OFF {
        MotionModule::set_rate(boma, GUARD_RATE);
    }
    // 回避の後隙を少し減らす
    let dodge_cancel = if st == *FIGHTER_STATUS_KIND_ESCAPE {
        DODGE_CANCEL_SPOT
    } else if st == *FIGHTER_STATUS_KIND_ESCAPE_F || st == *FIGHTER_STATUS_KIND_ESCAPE_B {
        DODGE_CANCEL_ROLL
    } else if st == *FIGHTER_STATUS_KIND_ESCAPE_AIR {
        DODGE_CANCEL_AIR
    } else {
        -1.0
    };
    if dodge_cancel > 0.0 && MotionModule::frame(boma) >= dodge_cancel {
        CancelModule::enable_cancel(boma);
    }
    // 弱連打の締め: 三日月の斬撃を飛ばす
    if m == hash40("attack_100_end") && new_motion {
        if CR_ON[e] {
            kill_crescent(boma, e);
        }
        if CRESCENT_COMPARE_MODE {
            if CR_STARTED[e] {
                CR_CAND[e] = (CR_CAND[e] + 1) % CRESCENT_CANDIDATES.len();
            }
            CR_STARTED[e] = true;
            for n in 0..=CR_CAND[e] {
                flash(boma, x, y + 26.0 + n as f32 * 5.0, 0.3);
            }
        } else {
            CR_CAND[e] = CRESCENT_PICK;
        }
        CR_ON[e] = true;
        CR_WAIT[e] = CRESCENT_DELAY;
        CR_T[e] = 0;
        CR_EFF[e] = 0;
    }

    update_swords(fighter, e);
    update_crescent(fighter, e);

    // 上スマ: 光の柱（ビームが休み中でなければ）
    if st == *FIGHTER_STATUS_KIND_ATTACK_HI4 && started && BM_COOL[e] <= 0 {
        start_beams(boma, e, x, y);
    }
    update_beams(fighter, e);
    cpu_brain(boma, e, st, x, y);
}

/// つかみ攻撃。7番目のカラーだけ、ヒットの見た目を魔法属性にする（ダメージなどは同じ）
unsafe extern "C" fn metaknight_catchattack(agent: &mut L2CAgentBase) {
    let boma = sv_system::battle_object_module_accessor(agent.lua_state_agent);
    let galacta = WorkModule::get_int(boma, *FIGHTER_INSTANCE_WORK_ID_INT_COLOR) == GALACTA_COLOR;
    let attr = if galacta { Hash40::new("collision_attr_magic") } else { Hash40::new("collision_attr_cutup") };
    let sound = if galacta { *COLLISION_SOUND_ATTR_MAGIC } else { *COLLISION_SOUND_ATTR_CUTUP };
    frame(agent.lua_state_agent, 1.0);
    if macros::is_excute(agent) {
        macros::ATTACK(agent, 0, 0, Hash40::new("top"), 1.0, 361, 100, 30, 0, 5.5, 0.0, 11.0, 9.0, None, None, None, 1.7, 1.0, *ATTACK_SETOFF_KIND_OFF, *ATTACK_LR_CHECK_F, false, 0, 0.0, 0, false, false, false, false, true, *COLLISION_SITUATION_MASK_GA, *COLLISION_CATEGORY_MASK_ALL, *COLLISION_PART_MASK_ALL, false, attr, *ATTACK_SOUND_LEVEL_S, sound, *ATTACK_REGION_BODY);
        AttackModule::set_catch_only_all(boma, true, false);
    }
    wait(agent.lua_state_agent, 1.0);
    if macros::is_excute(agent) {
        AttackModule::clear_all(boma);
    }
}

#[skyline::main(name = "galacta_knight")]
pub fn main() {
    Agent::new("metaknight")
        .on_line(Main, metaknight_frame)
        .game_acmd("game_catchattack", metaknight_catchattack, Priority::Low)
        .install();
}
