//! 玩家：第一人称相机、AABB 体素碰撞、飞行/行走。
use crate::world::{World, CH};
use macroquad::prelude::*;

pub const HALF_W: f32 = 0.3;
pub const HEIGHT: f32 = 1.8;
pub const EYE: f32 = 1.62;

#[derive(Default)]
pub struct MoveInput {
    pub forward: bool,
    pub back: bool,
    pub left: bool,
    pub right: bool,
    pub up: bool,
    pub down: bool,
    pub sprint: bool,
}

pub struct Player {
    pub pos: Vec3, // 脚底中心
    pub vel: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub on_ground: bool,
    pub fly: bool,
    pub hp: f32,
    pub max_hp: f32,
    pub mana: f32,
    pub max_mana: f32,
    pub spawn: Vec3,
    pub hurt_flash: f32,
    /// 手里还没花掉的魔晶
    pub crystals: u32,
    /// 炼化过几次：每次都换来更高的魔力上限和更狠的法术
    pub refines: u32,
    /// 法术伤害倍率，炼化一次涨一点，不炼就一直是 1.0
    pub power: f32,
}

impl Player {
    pub fn new(pos: Vec3) -> Player {
        Player {
            pos,
            vel: Vec3::ZERO,
            yaw: 0.6,
            pitch: -0.1,
            on_ground: false,
            fly: false,
            hp: 100.0,
            max_hp: 100.0,
            mana: 100.0,
            max_mana: 100.0,
            spawn: pos,
            hurt_flash: 0.0,
            crystals: 0,
            refines: 0,
            power: 1.0,
        }
    }

    pub fn eye(&self) -> Vec3 {
        self.pos + vec3(0.0, EYE, 0.0)
    }

    pub fn forward(&self) -> Vec3 {
        let cp = self.pitch.cos();
        vec3(self.yaw.sin() * cp, self.pitch.sin(), self.yaw.cos() * cp)
    }

    pub fn flat_forward(&self) -> Vec3 {
        let f = self.forward();
        let v = vec3(f.x, 0.0, f.z);
        if v.length_squared() < 1e-4 {
            vec3(0.0, 0.0, 1.0)
        } else {
            v.normalize()
        }
    }

    pub fn right(&self) -> Vec3 {
        let f = self.flat_forward();
        vec3(-f.z, 0.0, f.x)
    }

    pub fn camera(&self) -> Camera3D {
        let eye = self.eye();
        Camera3D {
            position: eye,
            target: eye + self.forward(),
            up: vec3(0.0, 1.0, 0.0),
            fovy: 72.0_f32.to_radians(),
            projection: Projection::Perspective,
            ..Default::default()
        }
    }

    pub fn look(&mut self, dx: f32, dy: f32, sens: f32) {
        self.yaw -= dx * sens;
        self.pitch -= dy * sens;
        let lim = 89.0_f32.to_radians();
        self.pitch = self.pitch.clamp(-lim, lim);
        if self.yaw > std::f32::consts::TAU {
            self.yaw -= std::f32::consts::TAU;
        }
        if self.yaw < 0.0 {
            self.yaw += std::f32::consts::TAU;
        }
    }

    pub fn collides(world: &World, p: Vec3) -> bool {
        let minx = (p.x - HALF_W).floor() as i32;
        let maxx = (p.x + HALF_W).floor() as i32;
        let miny = p.y.floor() as i32;
        let maxy = (p.y + HEIGHT).floor() as i32;
        let minz = (p.z - HALF_W).floor() as i32;
        let maxz = (p.z + HALF_W).floor() as i32;
        for y in miny..=maxy {
            for z in minz..=maxz {
                for x in minx..=maxx {
                    if world.is_solid(x, y, z) {
                        return true;
                    }
                }
            }
        }
        false
    }

    pub fn update(&mut self, world: &World, dt: f32, input: &MoveInput) {
        self.hurt_flash = (self.hurt_flash - dt).max(0.0);

        let base_speed = if self.fly { 16.0 } else { 5.4 };
        let speed = if input.sprint {
            base_speed * 1.75
        } else {
            base_speed
        };

        let mut wish = Vec3::ZERO;
        let f = self.flat_forward();
        let r = self.right();
        if input.forward {
            wish += f;
        }
        if input.back {
            wish -= f;
        }
        if input.right {
            wish += r;
        }
        if input.left {
            wish -= r;
        }
        if wish.length_squared() > 1e-4 {
            wish = wish.normalize();
        }

        self.vel.x = wish.x * speed;
        self.vel.z = wish.z * speed;

        if self.fly {
            let mut vy = 0.0;
            if input.up {
                vy += speed;
            }
            if input.down {
                vy -= speed;
            }
            self.vel.y = vy;
        } else {
            self.vel.y -= 27.0 * dt;
            if input.up && self.on_ground {
                self.vel.y = 8.8;
                self.on_ground = false;
            }
            self.vel.y = self.vel.y.max(-55.0);
        }

        let steps = ((self.vel.length() * dt) / 0.22).ceil().max(1.0) as i32;
        let sdt = dt / steps as f32;
        self.on_ground = false;
        for _ in 0..steps {
            self.step_axis(world, 0, sdt);
        }
        for _ in 0..steps {
            self.step_axis(world, 1, sdt);
        }
        for _ in 0..steps {
            self.step_axis(world, 2, sdt);
        }

        // 站在地面判定
        if !self.fly && Self::collides(world, self.pos - vec3(0.0, 0.06, 0.0)) {
            self.on_ground = true;
        }
        if self.pos.y < -20.0 {
            self.pos = self.spawn;
            self.vel = Vec3::ZERO;
            self.hp = self.max_hp;
        }
        if self.pos.y > CH as f32 + 40.0 {
            self.pos.y = CH as f32 + 40.0;
            self.vel.y = 0.0;
        }
    }

    fn step_axis(&mut self, world: &World, axis: usize, dt: f32) {
        match axis {
            0 => {
                self.pos.x += self.vel.x * dt;
                if Self::collides(world, self.pos) {
                    self.pos.x -= self.vel.x * dt;
                    self.vel.x = 0.0;
                }
            }
            1 => {
                self.pos.y += self.vel.y * dt;
                if Self::collides(world, self.pos) {
                    self.pos.y -= self.vel.y * dt;
                    if self.vel.y < 0.0 {
                        self.on_ground = true;
                    }
                    self.vel.y = 0.0;
                }
            }
            _ => {
                self.pos.z += self.vel.z * dt;
                if Self::collides(world, self.pos) {
                    self.pos.z -= self.vel.z * dt;
                    self.vel.z = 0.0;
                }
            }
        }
    }

    pub fn damage(&mut self, amount: f32) {
        self.hp -= amount;
        self.hurt_flash = 0.35;
    }

    pub fn respawn(&mut self) {
        self.pos = self.spawn;
        self.vel = Vec3::ZERO;
        self.hp = self.max_hp;
        self.mana = self.max_mana;
    }

    /// 炼化的价码：每炼两次就贵一块，逼着人往更深处找魔晶
    pub fn refine_cost(&self) -> u32 {
        3 + self.refines / 2
    }

    /// 把魔晶炼进法杖：魔力上限 +18、法术伤害 +7%，炼完顺便回满蓝
    ///
    /// 不够钱就什么都不做并返回 false，调用方拿它去提示"还差几块"。
    pub fn refine(&mut self) -> bool {
        let cost = self.refine_cost();
        if self.crystals < cost {
            return false;
        }
        self.crystals -= cost;
        self.refines += 1;
        self.max_mana += 18.0;
        self.mana = self.max_mana;
        self.power += 0.07;
        true
    }
}
