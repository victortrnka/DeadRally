//! The HUD at the race's left (`drawLeftRaceBar_414220`, spec M4 §3): the boards of the four
//! drivers, the player's speed gauge, turbo and weapons bars, damage and lap, the others'
//! laps and damage, everyone's place and name. DreeRally `race/leftBar.c`.

use deadrally_gamedata::bpa::Archive;
use deadrally_gamedata::bpk;
use deadrally_gamedata::race::RaceError;

use super::buffer::Buffer;

/// The speed gauge's 162 marks (`sub_4022A0` 0x4022A0: degrees 11 to 172 on a circle of 26
/// across and 25 high, rounded as it rounds them in doubles).
const GAUGE_X: [i32; 162] = [
    5, 5, 5, 5, 5, 5, 5, 5, 6, 6, 6, 6, 6, 6, 7, 7, 7, 7, 7, 7, 8, 8, 8, 8, 9, 9, 9, 9, 10, 10, 10,
    11, 11, 11, 11, 12, 12, 12, 13, 13, 13, 14, 14, 14, 15, 15, 16, 16, 16, 17, 17, 17, 18, 18, 19,
    19, 19, 20, 20, 21, 21, 22, 22, 22, 23, 23, 24, 24, 25, 25, 25, 26, 26, 27, 27, 28, 28, 29, 29,
    30, 30, 30, 30, 31, 31, 32, 32, 33, 33, 34, 34, 34, 35, 35, 36, 36, 37, 37, 38, 38, 38, 39, 39,
    40, 40, 40, 41, 41, 42, 42, 43, 43, 43, 44, 44, 44, 45, 45, 46, 46, 46, 47, 47, 47, 48, 48, 48,
    49, 49, 49, 50, 50, 50, 50, 51, 51, 51, 52, 52, 52, 52, 52, 53, 53, 53, 53, 54, 54, 54, 54, 54,
    54, 55, 55, 55, 55, 55, 55, 55, 55, 56, 56,
];
const GAUGE_Y: [i32; 162] = [
    23, 22, 22, 21, 21, 21, 20, 20, 19, 19, 19, 18, 18, 17, 17, 17, 16, 16, 15, 15, 15, 14, 14, 14,
    13, 13, 12, 12, 12, 11, 11, 11, 10, 10, 10, 10, 9, 9, 9, 8, 8, 8, 8, 7, 7, 7, 7, 6, 6, 6, 6, 5,
    5, 5, 5, 5, 4, 4, 4, 4, 4, 4, 4, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 2, 3, 3, 3, 3,
    3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 4, 4, 4, 4, 4, 4, 4, 5, 5, 5, 5, 5, 6, 6, 6, 6, 7, 7, 7, 7,
    8, 8, 8, 8, 9, 9, 9, 10, 10, 10, 10, 11, 11, 11, 12, 12, 12, 13, 13, 14, 14, 14, 15, 15, 15,
    16, 16, 17, 17, 17, 18, 18, 19, 19, 19, 20, 20, 21, 21, 21, 22, 22, 23, 23, 24, 24,
];
/// The boards: the player's 64 x 104 (with weapons, else the timer's), the others' 64 x 32.
const PLAYER_BOARD: usize = 6656;
const OTHER_BOARD: usize = 2048;
const BOARD_STRIDE: usize = 8704;
const NO_WEAPONS_BOARDS: usize = 34816;
/// The damage pictures: 6 of 64 x 21 a car, cars 8064 bytes apart.
const DAMAGE_PICTURES: usize = 8064;
/// The small boards (64 x 32) by the player's place on the grid, those without weapons four
/// places on (0x402C9F).
const SMALL_BOARD: usize = 2048;
/// The other drivers' boards: 64 across, 32 rows each from the address of their first
/// (row 104 of the HUD, 0xD020), the last ending 96 rows on.
const BOARD_WIDTH: usize = 64;
const BOARD_ROWS: usize = 32;
const EMPTY_BOARDS: i64 = 0xD020;
const EMPTY_BOARDS_END: usize = 96;

/// The HUD's pictures (`loadRaceImagesHUD`, `IBFILES.BPA`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct HudImages {
    /// The four boards one after the other, as the original keeps them.
    boards: Vec<u8>,
    damage: Vec<u8>,
    big_digits: Vec<u8>,
    pub(super) small_font: Vec<u8>,
    own_place: Vec<u8>,
    other_place: Vec<u8>,
    flag: Vec<u8>,
    mine: Vec<u8>,
    slider: Vec<u8>,
    wreck: Vec<u8>,
    /// The small board shown while the status bar is away (`SMALLBAR.BPK`, 0x50E720).
    small_board: Vec<u8>,
}

pub(super) fn decoded(archive: &Archive, name: &str) -> Result<Vec<u8>, RaceError> {
    bpk::decode(archive.read(name)?).map_err(|error| RaceError::Track {
        name: name.into(),
        error: deadrally_gamedata::track::TrackError::Bpk(error),
    })
}

fn slice(bytes: &[u8], start: usize, len: usize) -> Vec<u8> {
    let mut out = bytes.get(start..).unwrap_or(&[]).to_vec();
    out.resize(len, 0);
    out.truncate(len);
    out
}

impl HudImages {
    /// The pictures for the player in place `player` with car `car`, `weapons` on or off.
    pub(crate) fn load(
        ib_files: &Archive,
        player: usize,
        car: usize,
        weapons: bool,
    ) -> Result<HudImages, RaceError> {
        let boards = decoded(ib_files, "BOARDS.BPK")?;
        let first = if weapons {
            BOARD_STRIDE * player
        } else {
            PLAYER_BOARD * player + NO_WEAPONS_BOARDS
        };
        let mut all = slice(&boards, first, PLAYER_BOARD);
        let mut other = usize::from(player == 0);
        for _ in 0..3 {
            all.extend(slice(
                &boards,
                BOARD_STRIDE * other + PLAYER_BOARD,
                OTHER_BOARD,
            ));
            other += 1;
            if other == player {
                other += 1;
            }
        }
        const DAMAGE: [&str; 6] = [
            "DAM-KUP.BPK",
            "DAM-PIC.BPK",
            "DAM-SED.BPK",
            "DAM-CAM.BPK",
            "DAM-POR.BPK",
            "DAM-LOT.BPK",
        ];
        let damage = slice(
            &decoded(ib_files, DAMAGE[car.min(5)])?,
            DAMAGE_PICTURES * player,
            DAMAGE_PICTURES,
        );
        Ok(HudImages {
            boards: all,
            damage,
            big_digits: decoded(ib_files, "BIGNUM6.BPK")?,
            small_font: decoded(ib_files, "SMALFO4A.BPK")?,
            own_place: decoded(ib_files, "OWN-NUM1.BPK")?,
            other_place: decoded(ib_files, "OTH-NUM1.BPK")?,
            flag: decoded(ib_files, "GOALNUM2.BPK")?,
            mine: decoded(ib_files, "SIDEBOM1.BPK")?,
            slider: decoded(ib_files, "DAMSLID.BPK")?,
            wreck: decoded(ib_files, "RASTI1.BPK")?,
            small_board: slice(
                &decoded(ib_files, "SMALLBAR.BPK")?,
                SMALL_BOARD * (player + if weapons { 0 } else { 4 }),
                SMALL_BOARD,
            ),
        })
    }
}

/// What the HUD shows of a driver, the player first, then the others in their order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Board {
    pub(crate) name: Vec<u8>,
    pub(crate) lap: i32,
    /// The picture of its place's medal, rolling from place to place ([`Medals`]).
    pub(crate) medal: usize,
    pub(crate) damage_bar: i32,
    pub(crate) finished: bool,
}

/// The player's bars and gauge.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Player {
    pub(crate) speed: f32,
    pub(crate) engine: f32,
    pub(crate) weapons: bool,
    pub(crate) weapons_bar: i32,
    pub(crate) turbo_bar: i32,
    pub(crate) mines: i32,
    /// In a race without weapons, the ticks of the time shown: the last lap's for a while
    /// after each lap, else the lap's clock.
    pub(crate) time: i32,
}

/// The boards' medals rolling from place to place (`drawLeftRaceBar_414220` from 0x4147B0):
/// each board's place at the last frame (0x46E8D0), the picture its medal stops at
/// (0x4AA3F0), where it is (16.16 pictures, 0x4A8A90) and how far it rolls a tick (16.16
/// places, 0x4A7CC0). A place's medal is picture 7 times the place less 7.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Medals {
    last: Vec<i32>,
    end: Vec<i32>,
    at: Vec<i32>,
    step: Vec<i32>,
}

/// The first picture of a place's medal.
fn medal(place: i32) -> i32 {
    place.wrapping_mul(7).wrapping_sub(7)
}

/// The original's 16.16 rounding to whole pictures.
fn whole(at: i32) -> i32 {
    at.wrapping_add(0x8000) >> 16
}

impl Medals {
    /// Each medal standing at its board's place (`sub_4023C0` at the race's start).
    pub(crate) fn new(places: &[i32]) -> Medals {
        Medals {
            last: places.to_vec(),
            end: places.iter().map(|&place| medal(place)).collect(),
            at: places.iter().map(|&place| medal(place) << 16).collect(),
            step: vec![0; places.len()],
        }
    }

    /// A frame `between` ticks after the last: a board whose place changed starts rolling
    /// from its last place's medal; each rolls by its step for half of each tick
    /// (0x4AA500), not past its place's medal. The pictures to show.
    pub(crate) fn roll(&mut self, places: &[i32], between: i32) -> Vec<usize> {
        let speed = i64::from(between) << 15;
        let mut shown = Vec::with_capacity(places.len());
        for (index, &place) in places.iter().enumerate() {
            let last = self.last[index];
            if place != last {
                self.at[index] = medal(last) << 16;
                self.end[index] = medal(place);
                self.step[index] = (place - last) << 16;
            }
            let step = self.step[index];
            let at = self.at[index].wrapping_add(((i64::from(step) * speed) >> 16) as i32);
            let past = if step.wrapping_add(0x8000) & !0xFFFF > 0 {
                whole(at) > self.end[index]
            } else {
                whole(at) < self.end[index]
            };
            self.at[index] = if past { medal(place) << 16 } else { at };
            shown.push(usize::try_from(whole(self.at[index])).unwrap_or(0));
            self.last[index] = place;
        }
        shown
    }
}

/// The calls on the player's car that the HUD and the small board make after its damage
/// (0x414E28 and 0x414028): effect 1 once a race when the damage bar is first under a fifth
/// (0x5000, flag 0x456ADC) and once when first under a tenth (0x2800, 0x456AE0), and
/// effect 32 once when the tough driver (the name at 0x441250) is wrecked (0x456AE8); the
/// race's set-up clears the flags (`initRaceValues` 0x409B77).
pub(crate) const DAMAGE_CALL: u8 = 1;
pub(crate) const TOUGH_WRECKED: u8 = 32;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct DamageCalls {
    fifth: bool,
    tenth: bool,
    wrecked: bool,
}

impl DamageCalls {
    /// The calls for the player's `damage_bar` this frame, in their order; `tough` when the
    /// player is the tough driver.
    pub(crate) fn check(&mut self, damage_bar: i32, tough: bool) -> Vec<u8> {
        let mut calls = Vec::new();
        let mut once = |flag: &mut bool, effect: u8| {
            if !*flag {
                calls.push(effect);
            }
            *flag = true;
        };
        if damage_bar < 0x5000 {
            once(&mut self.fifth, DAMAGE_CALL);
        }
        if damage_bar < 0x2800 {
            once(&mut self.tenth, DAMAGE_CALL);
        }
        if damage_bar == 0 && tough {
            once(&mut self.wrecked, TOUGH_WRECKED);
        }
        calls
    }
}

/// `drawLeftRaceBar_414220` at `left` (`leftMenuInRaceWidth` 0x456AA0, 64 once slid in).
pub(crate) fn draw(
    buffer: &mut Buffer,
    images: &HudImages,
    left: i64,
    boards: &[Board],
    player: &Player,
    laps: i32,
) {
    // The original's plain offsets, `left` further right.
    let layout = buffer.layout();
    let stride = layout.stride as i64;
    let at = |offset: i64| left + layout.original(offset);
    let board_at = |offset: i64, index: usize| at(offset + 0x4000 * index as i64);
    for (row, line) in images.boards.chunks(64).take(201).enumerate() {
        buffer.copy(at(32) + row as i64 * stride, line);
    }
    let digit = |n: i32| {
        let start = 80 * n.clamp(0, 10) as usize;
        images.big_digits.get(start..start + 80).unwrap_or(&[])
    };
    for (index, board) in boards.iter().enumerate() {
        if board.finished {
            buffer.draw(&images.flag, 22, 28, board_at(39972, index));
        }
    }
    // 0x4143AE: the boards of the places without a car (the Arena's two) hatched black, every
    // other pixel, a pixel on in every other row.
    let empty = (boards.len().max(1) - 1) * BOARD_ROWS..EMPTY_BOARDS_END;
    for row in empty {
        let line = at(EMPTY_BOARDS) + row as i64 * stride;
        for column in (row % 2..BOARD_WIDTH).step_by(2) {
            buffer.put(line + column as i64, 0);
        }
    }
    buffer.draw(digit(laps), 8, 10, at(46133));
    for index in 1..boards.len() {
        buffer.draw(digit(laps), 8, 10, board_at(46138, index));
    }
    buffer.draw(digit(boards[0].lap), 8, 10, at(46114));
    for (index, board) in boards.iter().enumerate().skip(1) {
        buffer.draw(digit(board.lap), 8, 10, board_at(46116, index));
    }
    for (index, board) in boards.iter().enumerate().skip(1) {
        let full = 64.0 - (f64::from(board.damage_bar) * 0.0009765625).ceil() * 0.6369426751592356;
        let width = full as u8 as i64;
        let end = at([53344i64, 69728, 86112][index - 1]);
        for row in 0..9 {
            // Past full damage (only from a damaged save) the slider starts before its
            // picture, which the original reads garbage from; that part is left out here.
            let from = 64 - width + 64 * row;
            let line = usize::try_from(from)
                .ok()
                .and_then(|from| images.slider.get(from..from + width as usize))
                .unwrap_or(&[]);
            buffer.copy(end - width + stride * row, line);
        }
    }
    let text = |buffer: &mut Buffer, at: i64, name: &[u8]| {
        for (index, &c) in name.iter().enumerate() {
            let start = 36 * usize::from(c.saturating_sub(32));
            let glyph = images.small_font.get(start..start + 36).unwrap_or(&[]);
            buffer.draw(glyph, 6, 6, at + 6 * index as i64);
        }
    };
    text(buffer, at(1059), &boards[0].name);
    for (index, board) in boards.iter().enumerate().skip(1) {
        text(buffer, board_at(37923, index), &board.name);
    }
    let own = boards[0].medal * 1024;
    buffer.draw_opaque(
        images.own_place.get(own..own + 1024).unwrap_or(&[]),
        32,
        32,
        at(36928),
    );
    for (index, board) in boards.iter().enumerate().skip(1) {
        let start = board.medal * 576;
        buffer.draw_opaque(
            images.other_place.get(start..start + 576).unwrap_or(&[]),
            24,
            24,
            board_at(41032, index),
        );
    }
    // `_ftol` gives 0x80000000 for a speed over no engine, and 1 less it wraps as an int.
    let needle = super::raster::ftol(f64::from(player.speed) / f64::from(player.engine) * -162.0);
    let first = if 1i32.wrapping_sub(needle) < 1 {
        1
    } else {
        1 - needle
    };
    for mark in first.max(0) as usize..162 {
        let (x, y) = (GAUGE_X[mark], GAUGE_Y[mark]);
        buffer.slant(
            at(32) + i64::from(y) * stride + i64::from(x),
            x,
            32,
            33 - y,
            0,
        );
    }
    if player.weapons {
        weapons_bar(buffer, images, player, (at(24100), at(21024)));
    } else {
        time(buffer, &images.small_font, player.time, at(0x583B));
    }
    turbo_bar(buffer, player.turbo_bar, at(17444));
    damage_number(buffer, images, boards[0].damage_bar, at(36398));
    let level = ((f64::from(boards[0].damage_bar) * 0.000048828125).ceil() as i64).max(0);
    let start = (6720 - 1344 * level).max(0) as usize;
    buffer.draw_opaque(
        images.damage.get(start..start + 1344).unwrap_or(&[]),
        64,
        21,
        at(25632),
    );
    for (index, board) in boards.iter().enumerate() {
        if board.damage_bar <= 0 {
            buffer.draw(&images.wreck, 64, 32, board_at(36896, index));
        }
    }
}

/// The small board at the view's top left while the status bar is away (0x413C90), over the
/// track: its picture, the turbo bar, the weapons bar and the mines or, in a race without
/// weapons, the time, and the damage.
pub(crate) fn draw_small(
    buffer: &mut Buffer,
    images: &HudImages,
    player: &Player,
    damage_bar: i32,
) {
    let layout = buffer.layout();
    let at = |offset: i64| layout.original(offset);
    buffer.draw(&images.small_board, 64, 32, layout.at(0, 0));
    turbo_bar(buffer, player.turbo_bar, at(0xE64));
    if player.weapons {
        weapons_bar(buffer, images, player, (at(0x2664), at(0x1A60)));
    } else {
        time(buffer, &images.small_font, player.time, at(0x207B));
    }
    damage_number(buffer, images, damage_bar, at(0x2C90));
}

/// `drawTurboBar_43B3A0` over the turbo bar from `at`: its used part, 58 pixels long full,
/// painted dark.
fn turbo_bar(buffer: &mut Buffer, turbo: i32, at: i64) {
    let turbo = (f64::from(turbo) * 0.000556640625) as i64;
    let turbo = if turbo < 0 { 0 } else { turbo as u8 as i64 };
    buffer.paint_lit(at + turbo, 58 - turbo, 7, 0);
}

/// The weapons bar from `at` (its used part, 55 pixels long full, cleared) and the mines from
/// `mines`.
fn weapons_bar(buffer: &mut Buffer, images: &HudImages, player: &Player, (at, mines): (i64, i64)) {
    let used = (f64::from(player.weapons_bar) * 0.000537109375) as i64;
    let used = if used < 0 { 0 } else { used as u8 as i64 };
    buffer.fill(at + used, 55 - used, 3, 0);
    for mine in 0..player.mines.max(0) as i64 {
        buffer.draw(&images.mine, 8, 6, mines + 8 * mine);
    }
}

/// The damage in per cent with its sign, in the big digits right of `at`.
fn damage_number(buffer: &mut Buffer, images: &HudImages, damage_bar: i32, at: i64) {
    let damage = (100.0 - (f64::from(damage_bar) * 0.0009765625).ceil()) as i32;
    let big = Digits {
        font: &images.big_digits,
        width: 8,
        height: 10,
        zero: 0,
    };
    let end = number(buffer, &big, damage, at, (-8, -16));
    buffer.draw(
        images.big_digits.get(0x320..0x320 + 80).unwrap_or(&[]),
        8,
        10,
        end,
    );
}

/// A font's digits as `drawSprite_402590` draws them: glyphs `width` x `height`, the digit 0
/// at glyph `zero`.
struct Digits<'a> {
    font: &'a [u8],
    width: usize,
    height: usize,
    zero: i32,
}

/// `drawSprite_402590`: `n` (0 below 0, nothing past 999) at `at`, its digits left to right:
/// one at `at`, after a 0 a glyph before it when `step` is positive; two from `at` plus
/// `step`, less a glyph more when `step` is positive; three from `at` plus `hundreds`. Where
/// the next picture goes.
fn number(
    buffer: &mut Buffer,
    digits: &Digits,
    n: i32,
    at: i64,
    (step, hundreds): (i64, i64),
) -> i64 {
    let area = digits.width * digits.height;
    let put = |buffer: &mut Buffer, d: i32, x: i64| {
        let start = usize::try_from(d + digits.zero).unwrap_or(0) * area;
        let glyph = digits.font.get(start..start + area).unwrap_or(&[]);
        buffer.draw(glyph, digits.width, digits.height, x);
    };
    let width = digits.width as i64;
    let n = n.max(0);
    let mut x = at;
    if n < 10 {
        if step > 0 {
            x -= step;
            put(buffer, 0, x);
            x += width;
        }
        put(buffer, n, x);
        x += width;
    }
    if (10..100).contains(&n) {
        if step > 0 {
            x -= 2 * step;
        }
        x += step;
        put(buffer, n / 10, x);
        x += width;
        put(buffer, n % 10, x);
        x += width;
    }
    if (100..1000).contains(&n) {
        x += hundreds;
        put(buffer, n / 100, x);
        x += width;
        put(buffer, n % 100 / 10, x);
        x += width;
        put(buffer, n % 10, x);
        x += width;
    }
    x
}

/// A time of `ticks` in the small font (0x414B82, 0x413E0C): the minutes right of `at`, the
/// seconds and the hundredths as two digits each 14 and 28 pixels on.
fn time(buffer: &mut Buffer, font: &[u8], ticks: i32, at: i64) {
    let digits = Digits {
        font,
        width: 6,
        height: 6,
        zero: 16,
    };
    let [minutes, seconds, hundredths] = super::laps::time(ticks);
    number(buffer, &digits, minutes, at, (-6, 0));
    number(buffer, &digits, seconds, at + 14, (6, 0));
    number(buffer, &digits, hundredths, at + 28, (6, 0));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The full bars (`initParticipantValues`, 102400).
    const FULL_BAR: i32 = 102_400;

    fn images() -> HudImages {
        let some = |len: usize| vec![1; len];
        HudImages {
            boards: some(64 * 201),
            damage: some(8064),
            big_digits: some(4000),
            small_font: some(36 * 96),
            own_place: some(4000),
            other_place: some(4000),
            flag: some(4000),
            mine: some(4000),
            slider: some(64 * 9),
            wreck: some(4000),
            small_board: some(2048),
        }
    }

    fn board(damage: i32) -> Board {
        Board {
            name: b"A".to_vec(),
            lap: 1,
            medal: 7,
            damage_bar: (100 - damage) << 10,
            finished: false,
        }
    }

    /// An opponent recorded past 100 % damage (a damaged or edited save; the original never
    /// writes one) must not stop the race: its slider is longer than the HUD's, and the part
    /// before the slider's picture is left out.
    #[test]
    fn an_opponent_past_full_damage_does_not_stop_the_race() {
        let player = Player {
            speed: 0.0,
            engine: 1.0,
            weapons: true,
            weapons_bar: FULL_BAR,
            turbo_bar: FULL_BAR,
            mines: 0,
            time: 0,
        };
        let boards = [board(0), board(110), board(255), board(40)];
        draw(&mut Buffer::default(), &images(), 64, &boards, &player, 4);
    }

    /// A car with no engine left still moving (a finished or wrecked car whose engine the
    /// balance does not give back, as in the Adversary's race) must not stop the race: the
    /// speed gauge's needle lies at its end.
    #[test]
    fn a_moving_car_without_an_engine_does_not_stop_the_race() {
        let player = Player {
            speed: 3.0,
            engine: 0.0,
            weapons: true,
            weapons_bar: FULL_BAR,
            turbo_bar: FULL_BAR,
            mines: 0,
            time: 0,
        };
        let boards = [board(0), board(0), board(0), board(0)];
        draw(&mut Buffer::default(), &images(), 64, &boards, &player, 4);
    }

    /// In a race of two cars (the Arena) the boards of the two places without a car are
    /// hatched, every other pixel black (0x4143AE), as the preview hatches their places; a
    /// race of four hatches none.
    #[test]
    fn the_boards_of_places_without_a_car_are_hatched() {
        let player = Player {
            speed: 0.0,
            engine: 1.0,
            weapons: true,
            weapons_bar: FULL_BAR,
            turbo_bar: FULL_BAR,
            mines: 0,
            time: 0,
        };
        let mut buffer = Buffer::default();
        draw(
            &mut buffer,
            &images(),
            64,
            &[board(0), board(0)],
            &player,
            9,
        );
        assert_eq!(glyph_at(&buffer, 0, 136), 0, "the third place's board");
        assert_eq!(glyph_at(&buffer, 1, 136), 1, "every other pixel");
        assert_eq!(glyph_at(&buffer, 1, 137), 0, "a pixel on in the next row");
        assert_eq!(glyph_at(&buffer, 63, 199), 0, "to the fourth's last");
        assert_eq!(glyph_at(&buffer, 0, 134), 1, "not the Adversary's board");
        let mut buffer = Buffer::default();
        let boards = [board(0), board(0), board(0), board(0)];
        draw(&mut buffer, &images(), 64, &boards, &player, 9);
        assert_eq!(glyph_at(&buffer, 0, 136), 1, "four cars, no hatching");
    }

    /// A font whose glyph `g` is 36 pixels of colour `g`, so the buffer tells which glyph
    /// was drawn where.
    fn numbered_font() -> Vec<u8> {
        (0..96u8).flat_map(|glyph| [glyph; 36]).collect()
    }

    /// The glyph drawn at the HUD's column `x` (shown, from the screen's left) of row `y`.
    fn glyph_at(buffer: &Buffer, x: usize, y: usize) -> u8 {
        buffer.pixel(x, y)
    }

    /// In a race without weapons the player's board shows a clock where the weapons bar
    /// would be: minutes, then seconds and hundredths of two digits each, in the small font.
    /// A clock in the wrong place or with a missing leading zero reads as a different time.
    #[test]
    fn a_race_without_weapons_shows_the_time_as_minutes_seconds_and_hundredths() {
        let mut images = images();
        images.small_font = numbered_font();
        let player = Player {
            speed: 0.0,
            engine: 1.0,
            weapons: false,
            weapons_bar: FULL_BAR,
            turbo_bar: FULL_BAR,
            mines: 0,
            // 1 minute, 5 seconds and 35 ticks: 49 hundredths.
            time: (65 * 70) + 35,
        };
        let boards = [board(0), board(0), board(0), board(0)];
        let mut buffer = Buffer::default();
        draw(&mut buffer, &images, 64, &boards, &player, 4);
        let digit = |d: u8| 16 + d;
        assert_eq!(glyph_at(&buffer, 27, 44), digit(1));
        assert_eq!(glyph_at(&buffer, 35, 44), digit(0));
        assert_eq!(glyph_at(&buffer, 41, 44), digit(5));
        assert_eq!(glyph_at(&buffer, 49, 49), digit(4));
        assert_eq!(glyph_at(&buffer, 60, 49), digit(9));
        // Ten minutes and more push the minutes' first digit a glyph left.
        let player = Player {
            time: 12 * 60 * 70,
            ..player
        };
        draw(&mut buffer, &images, 64, &boards, &player, 4);
        assert_eq!(glyph_at(&buffer, 21, 44), digit(1));
        assert_eq!(glyph_at(&buffer, 27, 44), digit(2));
    }

    /// With the status bar slid away the small board at the view's top left keeps the race
    /// readable: its picture, the time in a race without weapons (here 1:05:49) and the
    /// damage (37 % with its sign). Missing it, the player would race blind to both.
    #[test]
    fn the_small_board_shows_the_time_and_the_damage() {
        let mut images = images();
        images.small_font = numbered_font();
        images.big_digits = (0..11u8).flat_map(|digit| [100 + digit; 80]).collect();
        images.small_board = vec![0; 2048];
        images.small_board[64 * 30 + 2] = 99;
        let player = Player {
            speed: 0.0,
            engine: 1.0,
            weapons: false,
            weapons_bar: FULL_BAR,
            turbo_bar: FULL_BAR,
            mines: 0,
            time: (65 * 70) + 35,
        };
        let mut buffer = Buffer::default();
        draw_small(&mut buffer, &images, &player, (100 - 37) << 10);
        let digit = |d: u8| 16 + d;
        assert_eq!(glyph_at(&buffer, 2, 30), 99, "the board's picture");
        assert_eq!(glyph_at(&buffer, 27, 16), digit(1));
        assert_eq!(glyph_at(&buffer, 35, 16), digit(0));
        assert_eq!(glyph_at(&buffer, 41, 16), digit(5));
        assert_eq!(glyph_at(&buffer, 49, 16), digit(4));
        assert_eq!(glyph_at(&buffer, 55, 16), digit(9));
        assert_eq!(glyph_at(&buffer, 40, 22), 103);
        assert_eq!(glyph_at(&buffer, 48, 22), 107);
        assert_eq!(glyph_at(&buffer, 56, 22), 110, "the per cent sign");
    }

    /// A place changed rolls the board's medal through the pictures between the old place
    /// and the new (7 a place), half a picture a tick for each place it moves, and stops at
    /// the new place's: a wrecked leader's medal rolls down to 4th over 14 frames while the
    /// others roll up one place over 14 frames too.
    #[test]
    fn a_changed_place_rolls_the_medal_to_the_new_one() {
        let mut medals = Medals::new(&[1, 2, 3, 4]);
        assert_eq!(medals.roll(&[1, 2, 3, 4], 1), [0, 7, 14, 21]);
        assert_eq!(medals.roll(&[4, 1, 2, 3], 1), [2, 7, 14, 21]);
        assert_eq!(medals.roll(&[4, 1, 2, 3], 1), [3, 6, 13, 20]);
        let mut last = Vec::new();
        for _ in 0..20 {
            last = medals.roll(&[4, 1, 2, 3], 1);
        }
        assert_eq!(last, [21, 0, 7, 14]);
        // Two ticks between frames roll twice as far.
        let mut medals = Medals::new(&[1, 2]);
        assert_eq!(medals.roll(&[2, 1], 2), [1, 6]);
    }

    /// The HUD warns the player once a race as the car's damage bar falls under a fifth and
    /// again under a tenth, and the tough driver wrecked has a call of his own. A warning
    /// sounding every frame under the line, or not at all, is what the player would hear go
    /// wrong; a car starting the race nearly wrecked hears both warnings at once.
    #[test]
    fn the_damage_calls_sound_once_a_race_each() {
        let mut calls = DamageCalls::default();
        assert!(
            calls.check(0x5000, false).is_empty(),
            "a fifth left is not under it"
        );
        assert_eq!(calls.check(0x4FFF, false), [DAMAGE_CALL]);
        assert!(calls.check(0x3000, false).is_empty(), "once a race");
        assert!(
            calls.check(0x2800, false).is_empty(),
            "a tenth left is not under it"
        );
        assert_eq!(calls.check(0x27FF, false), [DAMAGE_CALL]);
        assert!(calls.check(0x1000, false).is_empty(), "once a race");
        assert!(
            calls.check(0, false).is_empty(),
            "only the tough driver's wreck has a call"
        );
        let mut calls = DamageCalls::default();
        assert_eq!(
            calls.check(0, true),
            [DAMAGE_CALL, DAMAGE_CALL, TOUGH_WRECKED]
        );
        assert!(calls.check(0, true).is_empty(), "once a race");
        let mut calls = DamageCalls::default();
        assert_eq!(calls.check(1, true), [DAMAGE_CALL, DAMAGE_CALL]);
        assert_eq!(
            calls.check(0, true),
            [TOUGH_WRECKED],
            "the tough driver's call comes with the wreck itself"
        );
    }
}
