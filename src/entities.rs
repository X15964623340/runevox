//! 敌人：漂浮的“噬魔灵”，围绕魔晶游荡并追击玩家。
use macroquad::prelude::*;

use crate::player::Player;
use crate::world::World;

pub struct Enemy {
    pub pos: Vec3,
    pub vel: Vec3,
    pub hp: f32,
    pub max_hp: f32,
    pub hurt: f32,
    pub phase: f32,
    pub atk_cd: f32,
    pub slow: f32,
    pub home: Vec3,
    /// 接触伤害。和血量一样按层数涨，浅处的魔灵咬一口不疼，深处的能两口带走人
    pub dmg: f32,
    /// 层数：守着的魔晶埋得越深，这只就越硬
    pub tier: u32,
}

pub struct Enemies {
    pub list: Vec<Enemy>,
    pub kills: u32,
}

impl Enemies {
    pub fn new() -> Enemies {
        Enemies {
            list: Vec::new(),
            kills: 0,
        }
    }

    pub fn len(&self) -> usize {
        self.list.len()
    }

    /// 地表附近的普通魔灵
    pub fn spawn(&mut self, pos: Vec3) {
        self.spawn_tier(pos, 0);
    }

    /// 按层数刷怪：层数从"这块魔晶埋得多深"算出来，再乘上玩家的炼化次数
    /// （不乘也行，但那样深处很快就不够看，挖穿的人会一路无阻）
    pub fn spawn_tier(&mut self, pos: Vec3, tier: u32) {
        let tier = tier.min(6);
        let hp = 30.0 + 12.0 * tier as f32;
        self.list.push(Enemy {
            pos,
            vel: Vec3::ZERO,
            hp,
            max_hp: hp,
            hurt: 0.0,
            phase: macroquad::rand::gen_range(0.0, 6.28),
            atk_cd: 1.0,
            slow: 0.0,
            home: pos,
            dmg: 9.0 + 2.2 * tier as f32,
            tier,
        });
    }

    pub fn update(&mut self, dt: f32, player: &mut Player, world: &World) {
        for e in self.list.iter_mut() {
            e.phase += dt * 2.2;
            e.hurt = (e.hurt - dt).max(0.0);
            e.atk_cd = (e.atk_cd - dt).max(0.0);
            e.slow = (e.slow - dt).max(0.0);

            let target = player.pos + vec3(0.0, 0.9, 0.0);
            let to = target - e.pos;
            let dist = to.length().max(0.001);
            let speed = if e.slow > 0.0 { 1.5 } else { 3.4 };

            let mut acc = Vec3::ZERO;
            if dist < 26.0 {
                acc += to / dist * speed;
            } else {
                // 回到巢穴附近游荡
                let back = e.home - e.pos;
                acc += back.normalize_or_zero() * speed * 0.5;
                acc.x += (e.phase * 0.7).sin() * 0.6;
                acc.z += (e.phase * 0.5).cos() * 0.6;
            }
            e.vel.x += (acc.x - e.vel.x) * dt * 2.4;
            e.vel.z += (acc.z - e.vel.z) * dt * 2.4;
            // 悬浮：向玩家胸口高度渐变
            let target_y = target.y + (e.phase).sin() * 0.7;
            e.vel.y += ((target_y - e.pos.y) * 2.2 - e.vel.y * 2.4) * dt;

            let next = e.pos + e.vel * dt;
            if world.is_solid(
                next.x.floor() as i32,
                next.y.floor() as i32,
                next.z.floor() as i32,
            ) {
                e.vel.y = 3.0;
            } else {
                e.pos = next;
            }

            if e.pos.distance(target) < 1.35 && e.atk_cd <= 0.0 {
                player.damage(e.dmg);
                e.atk_cd = 1.15;
                let push = (player.pos - e.pos).normalize_or_zero() * 4.0;
                player.vel += vec3(push.x, 2.5, push.z);
            }
        }

        let before = self.list.len();
        self.list.retain(|e| e.hp > 0.0);
        self.kills += (before - self.list.len()) as u32;
    }

    pub fn nearest(&self, pos: Vec3) -> Option<Vec3> {
        let mut best: Option<(f32, Vec3)> = None;
        for e in self.list.iter() {
            let d = e.pos.distance_squared(pos);
            if d < 70.0 * 70.0 {
                match best {
                    Some((bd, _)) if bd <= d => {}
                    _ => best = Some((d, e.pos)),
                }
            }
        }
        best.map(|(_, p)| p)
    }

    pub fn hit_index(&self, pos: Vec3, radius: f32) -> Option<usize> {
        let mut best: Option<(f32, usize)> = None;
        for (i, e) in self.list.iter().enumerate() {
            let d = e.pos.distance_squared(pos);
            if d <= radius * radius {
                match best {
                    Some((bd, _)) if bd <= d => {}
                    _ => best = Some((d, i)),
                }
            }
        }
        best.map(|(_, i)| i)
    }

    pub fn hit_enemy(&mut self, idx: usize, dmg: f32) {
        if let Some(e) = self.list.get_mut(idx) {
            e.hp -= dmg;
            e.hurt = 0.25;
            e.slow = 2.0;
        }
    }

    pub fn damage_at(&mut self, pos: Vec3, radius: f32, dmg: f32) -> u32 {
        let mut killed = 0;
        for e in self.list.iter_mut() {
            if e.pos.distance(pos) <= radius {
                e.hp -= dmg;
                e.hurt = 0.3;
                if e.hp <= 0.0 {
                    killed += 1;
                }
            }
        }
        self.list.retain(|e| e.hp > 0.0);
        killed
    }

    pub fn draw(&self) {
        for e in self.list.iter() {
            let pulse = 0.85 + (e.phase * 1.7).sin() * 0.12;
            let grow = 1.0 + e.tier as f32 * 0.06;
            let s = pulse * 0.55 * grow;
            let base = if e.hurt > 0.0 {
                Color::new(1.0, 0.85, 0.85, 1.0)
            } else {
                // 深处的魔灵往猩红偏一档，远远看一眼就知道值不值得打
                let t = e.tier as f32 / 6.0;
                Color::new(0.62 + t * 0.24, 0.30 - t * 0.08, 0.86 - t * 0.30, 1.0)
            };
            draw_sphere(e.pos, s, None, base);
            draw_sphere_wires(e.pos, s * 1.35, None, Color::new(0.90, 0.70, 1.0, 0.35));
            // 血条（迷你）
            let ratio = (e.hp / e.max_hp).clamp(0.0, 1.0);
            let w = 0.9;
            let y = e.pos.y + 0.75;
            draw_cube(
                vec3(e.pos.x, y, e.pos.z),
                vec3(w, 0.08, 0.04),
                None,
                Color::new(0.15, 0.05, 0.1, 1.0),
            );
            draw_cube(
                vec3(e.pos.x - w * 0.5 + w * ratio * 0.5, y, e.pos.z - 0.01),
                vec3(w * ratio, 0.08, 0.04),
                None,
                Color::new(0.9, 0.25, 0.35, 1.0),
            );
        }
    }
}

impl Default for Enemies {
    fn default() -> Enemies {
        Enemies::new()
    }
}
