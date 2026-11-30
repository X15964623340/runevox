//! 符文编程法术系统：符文序列 -> 编译为施法指令 -> 弹道/爆炸/光束。
use macroquad::prelude::*;

use crate::entities::Enemies;
use crate::player::Player;
use crate::world::{Block, World};

// ---------------------------------------------------------------- 符文

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Rune {
    Ember,
    Frost,
    Stone,
    Bore,
    Mend,
    Split,
    Seek,
    Pierce,
    Haste,
    Blast,
    Giant,
    Endure,
    Delay,
    Echo,
    Guard,
    Urgent,
}

/// 迟滞每条增加的等待秒数
pub const DELAY_STEP: f32 = 0.8;
/// 回响重复之间的间隔秒数
pub const ECHO_GAP: f32 = 0.18;

impl Rune {
    pub const ALL: [Rune; 16] = [
        Rune::Ember,
        Rune::Frost,
        Rune::Stone,
        Rune::Bore,
        Rune::Mend,
        Rune::Split,
        Rune::Seek,
        Rune::Pierce,
        Rune::Haste,
        Rune::Blast,
        Rune::Giant,
        Rune::Endure,
        Rune::Delay,
        Rune::Echo,
        Rune::Guard,
        Rune::Urgent,
    ];

    pub fn is_effect(self) -> bool {
        matches!(
            self,
            Rune::Ember | Rune::Frost | Rune::Stone | Rune::Bore | Rune::Mend
        )
    }

    /// 控制类符文不改效果本身，只改它什么时候放、放几次、要不要放
    pub fn is_control(self) -> bool {
        matches!(self, Rune::Delay | Rune::Echo | Rune::Guard | Rune::Urgent)
    }

    pub fn glyph(self) -> &'static str {
        match self {
            Rune::Ember => "火",
            Rune::Frost => "冰",
            Rune::Stone => "岩",
            Rune::Bore => "掘",
            Rune::Mend => "愈",
            Rune::Split => "分",
            Rune::Seek => "追",
            Rune::Pierce => "穿",
            Rune::Haste => "速",
            Rune::Blast => "爆",
            Rune::Giant => "巨",
            Rune::Endure => "续",
            Rune::Delay => "迟",
            Rune::Echo => "环",
            Rune::Guard => "若",
            Rune::Urgent => "急",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Rune::Ember => "炎爆",
            Rune::Frost => "霜锥",
            Rune::Stone => "石弹",
            Rune::Bore => "掘进",
            Rune::Mend => "愈合",
            Rune::Split => "分裂",
            Rune::Seek => "追猎",
            Rune::Pierce => "穿透",
            Rune::Haste => "疾速",
            Rune::Blast => "爆裂",
            Rune::Giant => "巨化",
            Rune::Endure => "延音",
            Rune::Delay => "迟滞",
            Rune::Echo => "回响",
            Rune::Guard => "伺机",
            Rune::Urgent => "危急",
        }
    }

    pub fn desc(self) -> &'static str {
        match self {
            Rune::Ember => "投射火球，命中产生小型爆炸",
            Rune::Frost => "快速冰锥，命中减速目标",
            Rune::Stone => "沉重石弹，受重力，可碎岩",
            Rune::Bore => "瞬发，沿视线凿开一条隧道",
            Rune::Mend => "立刻恢复生命",
            Rune::Split => "使下一发法术分裂出额外弹体",
            Rune::Seek => "使下一发法术追踪最近的敌人",
            Rune::Pierce => "使下一发法术可多穿一个目标",
            Rune::Haste => "使下一发法术速度提升 60%",
            Rune::Blast => "使下一发法术爆炸范围扩大",
            Rune::Giant => "使下一发法术弹体增大",
            Rune::Endure => "使下一发法术存在时间翻倍",
            Rune::Delay => "下一发法术延后 0.8 秒发射，可叠加",
            Rune::Echo => "下一发法术重复 3 次，间隔 0.18 秒",
            Rune::Guard => "视野内有魔物才发射，否则跳过并退魔",
            Rune::Urgent => "生命低于 40% 才生效，否则跳过并退魔",
        }
    }

    pub fn mana(self) -> f32 {
        match self {
            Rune::Ember => 14.0,
            Rune::Frost => 9.0,
            Rune::Stone => 11.0,
            Rune::Bore => 7.0,
            Rune::Mend => 18.0,
            Rune::Delay => 5.0,
            Rune::Echo => 6.0,
            Rune::Guard => 6.0,
            Rune::Urgent => 5.0,
            _ => 4.0,
        }
    }

    pub fn color(self) -> Color {
        match self {
            Rune::Ember => Color::new(1.0, 0.46, 0.16, 1.0),
            Rune::Frost => Color::new(0.55, 0.86, 1.0, 1.0),
            Rune::Stone => Color::new(0.66, 0.62, 0.52, 1.0),
            Rune::Bore => Color::new(1.0, 0.88, 0.42, 1.0),
            Rune::Mend => Color::new(0.48, 1.0, 0.62, 1.0),
            Rune::Delay | Rune::Echo | Rune::Guard | Rune::Urgent => {
                Color::new(0.50, 0.94, 0.88, 1.0)
            }
            _ => Color::new(0.78, 0.70, 1.0, 1.0),
        }
    }
}

// ---------------------------------------------------------------- 修饰符

#[derive(Clone, Copy, Debug)]
pub struct Mods {
    pub split: u32,
    pub seek: bool,
    pub pierce: u32,
    pub speed: f32,
    pub blast: f32,
    pub size: f32,
    pub life: f32,
}

impl Default for Mods {
    fn default() -> Mods {
        Mods {
            split: 0,
            seek: false,
            pierce: 0,
            speed: 1.0,
            blast: 0.0,
            size: 1.0,
            life: 1.0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Cast {
    pub rune: Rune,
    pub mods: Mods,
}

/// 程序里的一步：什么时刻、放什么、要不要先过条件
#[derive(Clone, Copy, Debug)]
pub struct Step {
    pub cast: Cast,
    pub at: f32,
    pub cost: f32,
    pub guard: Option<Guard>,
}

/// 条件在"要放的那一刻"才算，所以法术会等、会跳过
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Guard {
    /// 前方视野里有活着的魔物
    FoeInSight,
    /// 生命低于四成
    NearDeath,
}

/// 把符文序列编译成带时间轴的程序，同时返回总魔力消耗。
///
/// 修饰只作用于紧随其后的效果；控制符文改写那条效果的时刻、次数和前提：
/// 迟滞把时刻往后推，回响把一条展开成三条，伺机/危急挂一个运行时条件。
pub fn compile(program: &[Rune]) -> (Vec<Step>, f32) {
    let mut steps = Vec::new();
    let mut mods = Mods::default();
    let mut delay = 0.0f32;
    let mut repeat = 1u32;
    let mut guard: Option<Guard> = None;
    let mut cost = 0.0;
    let mut clock = 0.0f32;

    for r in program {
        match r {
            Rune::Split => mods.split += 1,
            Rune::Seek => mods.seek = true,
            Rune::Pierce => mods.pierce += 1,
            Rune::Haste => mods.speed *= 1.6,
            Rune::Blast => mods.blast += 1.7,
            Rune::Giant => mods.size *= 1.75,
            Rune::Endure => mods.life *= 2.0,
            Rune::Delay => delay += DELAY_STEP,
            Rune::Echo => repeat += 2,
            Rune::Guard => guard = Some(Guard::FoeInSight),
            Rune::Urgent => guard = Some(Guard::NearDeath),
            _ => {
                // 效果：按当前时间轴排位置，回响在这里展开成多条
                for k in 0..repeat {
                    steps.push(Step {
                        cast: Cast { rune: *r, mods },
                        at: clock + delay + k as f32 * ECHO_GAP,
                        cost: r.mana(),
                        guard,
                    });
                }
                cost += r.mana() * repeat as f32;
                clock += delay + (repeat - 1) as f32 * ECHO_GAP;
                mods = Mods::default();
                delay = 0.0;
                repeat = 1;
                guard = None;
            }
        }
        if !r.is_effect() {
            cost += r.mana();
        }
    }
    (steps, cost)
}

// ---------------------------------------------------------------- 弹体与特效

pub struct Projectile {
    pub pos: Vec3,
    pub vel: Vec3,
    pub age: f32,
    pub life: f32,
    pub rune: Rune,
    pub mods: Mods,
    pub pierce: u32,
    pub color: Color,
    pub size: f32,
    pub gravity: f32,
    pub dmg: f32,
    pub blast: f32,
}

impl Projectile {
    pub fn blast_radius(&self) -> f32 {
        self.blast + self.mods.blast
    }
}

pub struct Beam {
    pub a: Vec3,
    pub b: Vec3,
    pub t: f32,
    pub color: Color,
}

pub struct Boom {
    pub pos: Vec3,
    pub t: f32,
    pub dur: f32,
    pub r: f32,
    pub color: Color,
}

/// 正在执行中的一条程序：时间轴走到哪、朝哪儿放
pub struct Run {
    pub steps: Vec<Step>,
    pub cursor: usize,
    pub clock: f32,
    pub aim: Vec3,
}

pub struct SpellSystem {
    pub program: Vec<Rune>,
    pub projectiles: Vec<Projectile>,
    pub beams: Vec<Beam>,
    pub booms: Vec<Boom>,
    pub cooldown: f32,
    pub cap: usize,
    pub run: Option<Run>,
    /// 运行时需要告诉玩家的事（条件跳过、魔力不够），由主循环转成提示
    pub note: Option<String>,
}

impl SpellSystem {
    pub fn new() -> SpellSystem {
        SpellSystem {
            program: vec![Rune::Split, Rune::Ember, Rune::Pierce, Rune::Frost],
            projectiles: Vec::new(),
            beams: Vec::new(),
            booms: Vec::new(),
            cooldown: 0.0,
            cap: 8,
            run: None,
            note: None,
        }
    }

    /// 真实预算：回响展开后每条都要付魔力，面板上显示这个数
    pub fn budget(&self) -> f32 {
        compile(&self.program).1
    }

    /// 程序执行进度：(已完成步数, 总步数, 下一条还要等几秒)
    pub fn progress(&self) -> Option<(usize, usize, f32)> {
        let run = self.run.as_ref()?;
        let wait = run
            .steps
            .get(run.cursor)
            .map(|s| (s.at - run.clock).max(0.0))
            .unwrap_or(0.0);
        Some((run.cursor, run.steps.len(), wait))
    }

    pub fn push_rune(&mut self, r: Rune) -> bool {
        if self.program.len() >= self.cap {
            return false;
        }
        self.program.push(r);
        true
    }

    pub fn pop_rune(&mut self) {
        self.program.pop();
    }

    pub fn try_cast(
        &mut self,
        player: &mut Player,
        dir: Vec3,
        world: &mut World,
        enemies: &mut Enemies,
    ) -> bool {
        if self.cooldown > 0.0 || self.run.is_some() {
            return false;
        }
        let (steps, cost) = compile(&self.program);
        if steps.is_empty() || player.mana < cost {
            return false;
        }
        player.mana -= cost;
        self.cooldown = 0.18 + steps.len() as f32 * 0.06;
        self.run = Some(Run {
            steps,
            cursor: 0,
            clock: 0.0,
            aim: dir,
        });
        // 没有被迟滞推迟的步骤，在同一帧内就该落地
        self.pump(0.0, player, world, enemies);
        true
    }

    /// 沿着时间轴把到点的步骤依次执行；条件不成立就跳过并退还这一条的魔力
    fn pump(&mut self, dt: f32, player: &mut Player, world: &mut World, enemies: &mut Enemies) {
        let Some(mut run) = self.run.take() else {
            return;
        };
        run.clock += dt;
        while run.cursor < run.steps.len() {
            let step = run.steps[run.cursor];
            if step.at > run.clock {
                break;
            }
            if let Some(g) = step.guard {
                if !guard_holds(g, player.eye(), run.aim, player, enemies) {
                    player.mana = (player.mana + step.cost).min(player.max_mana);
                    self.note = Some(match g {
                        Guard::FoeInSight => "伺机：视野里没有魔物，跳过一条".to_owned(),
                        Guard::NearDeath => "危急：伤势还不够重，跳过一条".to_owned(),
                    });
                    run.cursor += 1;
                    continue;
                }
            }
            self.fire(step.cast, run.aim, player, world, enemies);
            run.cursor += 1;
        }
        if run.cursor < run.steps.len() {
            self.run = Some(run);
        }
    }

    fn fire(
        &mut self,
        c: Cast,
        dir: Vec3,
        player: &mut Player,
        world: &mut World,
        enemies: &mut Enemies,
    ) {
        let eye = player.eye();
        match c.rune {
            Rune::Mend => {
                player.hp = (player.hp + 20.0).min(player.max_hp);
                self.booms.push(Boom {
                    pos: eye + dir * 1.2,
                    t: 0.0,
                    dur: 0.5,
                    r: 2.2,
                    color: Rune::Mend.color(),
                });
            }
            Rune::Bore => {
                self.beams.push(Beam {
                    a: eye,
                    b: eye + dir * 8.0,
                    t: 0.0,
                    color: Rune::Bore.color(),
                });
                let hit = world.raycast(eye, dir, 8.0);
                let center = match hit {
                    Some(h) => vec3(
                        h.block.0 as f32 + 0.5,
                        h.block.1 as f32 + 0.5,
                        h.block.2 as f32 + 0.5,
                    ),
                    None => eye + dir * 8.0,
                };
                carve(world, center, 1.25);
                enemies.damage_at(center, 2.2, 12.0);
            }
            _ => self.spawn_projectiles(&c, eye + dir * 0.8, dir),
        }
    }

    fn spawn_projectiles(&mut self, c: &Cast, origin: Vec3, dir: Vec3) {
        let (speed, gravity, life, size, blast, dmg) = match c.rune {
            Rune::Ember => (34.0, 5.0, 3.0, 0.36, 2.1, 16.0),
            Rune::Frost => (46.0, 0.0, 2.4, 0.26, 0.9, 9.0),
            Rune::Stone => (26.0, 24.0, 3.2, 0.46, 1.9, 14.0),
            _ => (30.0, 0.0, 2.5, 0.3, 1.0, 10.0),
        };
        let n = 1 + c.mods.split * 2;
        let base = dir.normalize_or_zero();
        let up = vec3(0.0, 1.0, 0.0);
        let side = if base.cross(up).length_squared() < 1e-4 {
            vec3(1.0, 0.0, 0.0)
        } else {
            base.cross(up).normalize()
        };
        let vert = side.cross(base).normalize();

        for k in 0..n {
            let offset = if n == 1 {
                0.0
            } else {
                (k as f32 / (n - 1) as f32 - 0.5) * 0.36
            };
            let d = (base + side * offset + vert * offset * 0.5).normalize_or_zero();
            self.projectiles.push(Projectile {
                pos: origin,
                vel: d * speed * c.mods.speed,
                age: 0.0,
                life: life * c.mods.life,
                rune: c.rune,
                mods: c.mods,
                pierce: c.mods.pierce,
                color: c.rune.color(),
                size: size * c.mods.size,
                gravity,
                dmg,
                blast: blast * (0.55 + 0.45 * c.mods.size),
            });
        }
    }

    pub fn update(
        &mut self,
        dt: f32,
        world: &mut World,
        player: &mut Player,
        enemies: &mut Enemies,
    ) {
        self.cooldown = (self.cooldown - dt).max(0.0);
        self.pump(dt, player, world, enemies);

        let mut i = 0;
        while i < self.projectiles.len() {
            let mut p = self.projectiles.remove(i);
            let alive = self.step_projectile(&mut p, dt, world, player, enemies);
            if alive {
                self.projectiles.insert(i, p);
                i += 1;
            }
        }

        for b in self.beams.iter_mut() {
            b.t += dt;
        }
        self.beams.retain(|b| b.t < 0.18);

        for b in self.booms.iter_mut() {
            b.t += dt;
        }
        self.booms.retain(|b| b.t < b.dur);
    }

    fn step_projectile(
        &mut self,
        p: &mut Projectile,
        dt: f32,
        world: &mut World,
        player: &mut Player,
        enemies: &mut Enemies,
    ) -> bool {
        p.age += dt;

        if p.mods.seek {
            if let Some(target) = enemies.nearest(p.pos) {
                let want = (target - p.pos).normalize_or_zero();
                let cur = p.vel.normalize_or_zero();
                let mut blended = cur + (want - cur) * (dt * 6.0).min(1.0);
                if blended.length_squared() < 1e-4 {
                    blended = want;
                }
                p.vel = blended.normalize() * p.vel.length();
            }
        }

        p.vel.y -= p.gravity * dt;
        let next = p.pos + p.vel * dt;

        // 命中敌人
        if let Some(idx) = enemies.hit_index(next, p.size + 0.5) {
            let slow = if p.rune == Rune::Frost { 2.5 } else { 1.0 };
            enemies.hit_enemy(idx, p.dmg * slow);
            if p.pierce > 0 {
                p.pierce -= 1;
            } else {
                self.explode(
                    p.pos,
                    p.blast_radius(),
                    p.dmg,
                    world,
                    player,
                    enemies,
                    p.color,
                );
                return false;
            }
        }

        // 命中地形
        let bx = next.x.floor() as i32;
        let by = next.y.floor() as i32;
        let bz = next.z.floor() as i32;
        if world.block_at(bx, by, bz).solid() {
            self.explode(
                next,
                p.blast_radius(),
                p.dmg,
                world,
                player,
                enemies,
                p.color,
            );
            return false;
        }

        p.pos = next;

        if p.age >= p.life {
            self.explode(
                p.pos,
                p.blast_radius() * 0.8,
                p.dmg * 0.7,
                world,
                player,
                enemies,
                p.color,
            );
            return false;
        }
        true
    }

    fn explode(
        &mut self,
        pos: Vec3,
        radius: f32,
        dmg: f32,
        world: &mut World,
        player: &mut Player,
        enemies: &mut Enemies,
        color: Color,
    ) {
        if radius > 0.35 {
            carve(world, pos, radius);
        }
        enemies.damage_at(pos, radius + 0.9, dmg);
        self.booms.push(Boom {
            pos,
            t: 0.0,
            dur: 0.30,
            r: radius * 0.9 + 0.35,
            color,
        });
        let d = player.pos + vec3(0.0, 0.9, 0.0) - pos;
        if d.length() < radius * 0.8 {
            player.damage(6.0);
        }
    }

    pub fn draw(&self) {
        for p in self.projectiles.iter() {
            let s = p.size * 1.5;
            draw_sphere(p.pos, s, None, p.color);
            draw_sphere_wires(p.pos, s * 1.5, None, Color::new(1.0, 1.0, 1.0, 0.30));
        }
        for b in self.beams.iter() {
            let a = (1.0 - b.t / 0.18).clamp(0.0, 1.0);
            let c = Color::new(b.color.r, b.color.g, b.color.b, a);
            draw_line_3d(b.a, b.b, c);
            draw_line_3d(b.a + vec3(0.0, 0.08, 0.0), b.b + vec3(0.0, 0.08, 0.0), c);
            draw_line_3d(b.a - vec3(0.0, 0.08, 0.0), b.b - vec3(0.0, 0.08, 0.0), c);
        }
        for b in self.booms.iter() {
            let k = (b.t / b.dur).clamp(0.0, 1.0);
            let fade = (1.0 - k).powf(1.6);
            // 尺寸收着点、亮度给足：读起来是"炸了一下"，而不是一团半透明球
            // 外圈用弹体颜色掺白，霜爆偏冷、火球偏暖
            let r = b.r * (0.45 + k * 0.45);
            let warm = Color::new(
                0.55 + 0.45 * b.color.r,
                0.55 + 0.45 * b.color.g,
                0.55 + 0.45 * b.color.b,
                fade * 0.55,
            );
            draw_sphere(b.pos, r, None, warm);
            draw_sphere(
                b.pos,
                r * 0.6,
                None,
                Color::new(1.0, 0.96, 0.86, fade * 0.90),
            );
            draw_sphere_wires(b.pos, r, None, Color::new(1.0, 0.90, 0.70, fade * 0.50));
        }
    }
}

impl Default for SpellSystem {
    fn default() -> SpellSystem {
        SpellSystem::new()
    }
}

// ---------------------------------------------------------------- 条件

/// 控制符文的条件，在执行那一刻用当时的场面判断：
/// 伺机看前方 14 米、约 63° 的扇区里有没有魔物；危急看自己的血够不够少。
fn guard_holds(g: Guard, eye: Vec3, aim: Vec3, player: &Player, enemies: &Enemies) -> bool {
    match g {
        Guard::FoeInSight => {
            let f = aim.normalize_or_zero();
            enemies.list.iter().any(|e| {
                let to = e.pos - eye;
                let d = to.length();
                d > 0.4 && d < 14.0 && to.normalize_or_zero().dot(f) > 0.45
            })
        }
        Guard::NearDeath => player.hp < player.max_hp * 0.4,
    }
}

// ---------------------------------------------------------------- 破坏地形

/// 球形挖除方块（基岩保留）
pub fn carve(world: &mut World, center: Vec3, radius: f32) {
    let r = radius.ceil() as i32;
    let cx = center.x.floor() as i32;
    let cy = center.y.floor() as i32;
    let cz = center.z.floor() as i32;
    for dy in -r..=r {
        for dz in -r..=r {
            for dx in -r..=r {
                let p = vec3(
                    cx as f32 + dx as f32 + 0.5,
                    cy as f32 + dy as f32 + 0.5,
                    cz as f32 + dz as f32 + 0.5,
                );
                if p.distance(center) > radius {
                    continue;
                }
                let b = world.block_at(cx + dx, cy + dy, cz + dz);
                if b.solid() && b != Block::Bedrock {
                    world.set_block(cx + dx, cy + dy, cz + dz, Block::Air);
                }
            }
        }
    }
}
