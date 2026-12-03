//! 体素世界：区块存储、程序化地形、贪心面剔除网格化、射线拾取。
use macroquad::prelude::*;
use std::collections::HashMap;

pub const CS: i32 = 16; // 区块水平边长
pub const CH: i32 = 80; // 世界高度
pub const VIEW: f32 = 104.0; // 视距（世界单位）

pub const ATLAS_COLS: u32 = 4;
pub const TILE_PX: u32 = 16;

// ---------------------------------------------------------------- 方块

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Block {
    Air,
    Grass,
    Dirt,
    Stone,
    Sand,
    Log,
    Leaves,
    Crystal,
    Bedrock,
}

impl Block {
    pub fn from_u8(v: u8) -> Block {
        match v {
            1 => Block::Grass,
            2 => Block::Dirt,
            3 => Block::Stone,
            4 => Block::Sand,
            5 => Block::Log,
            6 => Block::Leaves,
            7 => Block::Crystal,
            8 => Block::Bedrock,
            _ => Block::Air,
        }
    }

    pub fn to_u8(self) -> u8 {
        match self {
            Block::Air => 0,
            Block::Grass => 1,
            Block::Dirt => 2,
            Block::Stone => 3,
            Block::Sand => 4,
            Block::Log => 5,
            Block::Leaves => 6,
            Block::Crystal => 7,
            Block::Bedrock => 8,
        }
    }

    pub fn solid(self) -> bool {
        self != Block::Air
    }

    /// 返回 (顶面, 侧面, 底面) 的图集编号
    pub fn tiles(self) -> (usize, usize, usize) {
        match self {
            Block::Grass => (0, 1, 2),
            Block::Dirt => (2, 2, 2),
            Block::Stone => (3, 3, 3),
            Block::Sand => (4, 4, 4),
            Block::Log => (6, 5, 6),
            Block::Leaves => (7, 7, 7),
            Block::Crystal => (8, 8, 8),
            Block::Bedrock => (9, 9, 9),
            Block::Air => (0, 0, 0),
        }
    }

    #[allow(dead_code)]
    pub fn name(self) -> &'static str {
        match self {
            Block::Air => "空气",
            Block::Grass => "草方块",
            Block::Dirt => "泥土",
            Block::Stone => "石头",
            Block::Sand => "沙子",
            Block::Log => "原木",
            Block::Leaves => "树叶",
            Block::Crystal => "魔晶",
            Block::Bedrock => "基岩",
        }
    }
}

// ---------------------------------------------------------------- 贴图图集

const TILES: u32 = 10;

fn hash_u32(x: u32, y: u32, salt: u32) -> f32 {
    let mut h =
        x.wrapping_mul(0x9e37_79b1) ^ y.wrapping_mul(0x85eb_ca6b) ^ salt.wrapping_mul(0xc2b2_ae35);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2c1b_3c6d);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297a_2d39);
    h ^= h >> 15;
    (h & 0xffff) as f32 / 65535.0
}

fn rgb(r: f32, g: f32, b: f32) -> Color {
    Color::new(r, g, b, 1.0)
}

fn tile_color(tile: u32, px: u32, py: u32) -> Color {
    let n = hash_u32(px + tile * 97, py + 11, 7);
    let n2 = hash_u32(px + 5, py + tile * 31, 19);
    match tile {
        // 草顶
        0 => {
            let k = 0.88 + n * 0.20;
            rgb(0.33 * k, 0.58 * k, 0.27 * k)
        }
        // 草侧
        1 => {
            let edge = 3 + (n2 * 3.0) as u32;
            if py < edge {
                let k = 0.78 + n * 0.32;
                rgb(0.32 * k, 0.58 * k, 0.26 * k)
            } else {
                let k = 0.82 + n * 0.30;
                rgb(0.46 * k, 0.34 * k, 0.23 * k)
            }
        }
        // 泥土
        2 => {
            let k = 0.82 + n * 0.30;
            let dark = if n2 < 0.16 { 0.78 } else { 1.0 };
            rgb(0.46 * k * dark, 0.34 * k * dark, 0.23 * k * dark)
        }
        // 石头
        3 => {
            let k = 0.86 + n * 0.24;
            let crack = if n2 < 0.10 { 0.80 } else { 1.0 };
            rgb(0.53 * k * crack, 0.53 * k * crack, 0.56 * k * crack)
        }
        // 沙子
        4 => {
            let k = 0.88 + n * 0.20;
            rgb(0.84 * k, 0.78 * k, 0.58 * k)
        }
        // 原木侧
        5 => {
            let band = if px % 5 == 0 { 0.78 } else { 1.0 };
            let k = (0.84 + n * 0.22) * band;
            rgb(0.41 * k, 0.30 * k, 0.18 * k)
        }
        // 原木顶（年轮）
        6 => {
            let cx = 7.5;
            let cy = 7.5;
            let d = (((px as f32 - cx).powi(2) + (py as f32 - cy).powi(2)).sqrt() * 1.6) as u32;
            let ring = if d % 2 == 0 { 1.0 } else { 0.84 };
            let k = (0.86 + n * 0.18) * ring;
            rgb(0.55 * k, 0.42 * k, 0.26 * k)
        }
        // 树叶
        7 => {
            let k = 0.82 + n * 0.22;
            if n2 < 0.18 {
                rgb(0.22 * k, 0.38 * k, 0.18 * k)
            } else {
                rgb(0.27 * k, 0.50 * k, 0.22 * k)
            }
        }
        // 魔晶
        8 => {
            let cx = 7.5;
            let cy = 7.5;
            let d = (((px as f32 - cx).powi(2) + (py as f32 - cy).powi(2)).sqrt()) / 8.0;
            let core = (1.0 - d).clamp(0.0, 1.0);
            let k = 0.65 + core * 0.55 + n * 0.12;
            rgb(0.36 * k, 0.74 * k, 0.95 * k)
        }
        // 基岩
        _ => {
            let k = 0.72 + n * 0.36;
            rgb(0.24 * k, 0.24 * k, 0.27 * k)
        }
    }
}

pub fn make_atlas() -> Texture2D {
    let size = ATLAS_COLS * TILE_PX;
    let mut img = Image::gen_image_color(size as u16, size as u16, rgb(1.0, 0.0, 1.0));
    for tile in 0..TILES {
        let col = tile % ATLAS_COLS;
        let row = tile / ATLAS_COLS;
        for py in 0..TILE_PX {
            for px in 0..TILE_PX {
                let c = tile_color(tile, px, py);
                img.set_pixel(col * TILE_PX + px, row * TILE_PX + py, c);
            }
        }
    }
    let tex = Texture2D::from_image(&img);
    tex.set_filter(FilterMode::Nearest);
    tex
}

// ---------------------------------------------------------------- 噪声

fn hash2i(x: i32, z: i32, seed: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x27d4_eb2d)
        ^ (z as u32).wrapping_mul(0x1656_67b1)
        ^ seed.wrapping_mul(0x9e37_79b9);
    h ^= h >> 15;
    h = h.wrapping_mul(0x85eb_ca6b);
    h ^= h >> 13;
    h = h.wrapping_mul(0xc2b2_ae35);
    h ^= h >> 16;
    (h & 0x00ff_ffff) as f32 / 16_777_215.0
}

fn hash3i(x: i32, y: i32, z: i32, seed: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x27d4_eb2d)
        ^ (y as u32).wrapping_mul(0x1656_67b1)
        ^ (z as u32).wrapping_mul(0x9e37_79b9)
        ^ seed.wrapping_mul(0x85eb_ca6b);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2c1b_3c6d);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297a_2d39);
    h ^= h >> 15;
    (h & 0x00ff_ffff) as f32 / 16_777_215.0
}

fn fade(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

pub fn noise2(x: f32, z: f32, seed: u32) -> f32 {
    let fx0 = x.floor();
    let fz0 = z.floor();
    let tx = fade(x - fx0);
    let tz = fade(z - fz0);
    let (xi, zi) = (fx0 as i32, fz0 as i32);
    let a = hash2i(xi, zi, seed);
    let b = hash2i(xi + 1, zi, seed);
    let c = hash2i(xi, zi + 1, seed);
    let d = hash2i(xi + 1, zi + 1, seed);
    let ab = a + (b - a) * tx;
    let cd = c + (d - c) * tx;
    ab + (cd - ab) * tz
}

pub fn fbm2(x: f32, z: f32, seed: u32, oct: u32) -> f32 {
    let mut amp = 0.5;
    let mut freq = 1.0;
    let mut sum = 0.0;
    let mut norm = 0.0;
    for i in 0..oct {
        sum += amp * noise2(x * freq, z * freq, seed.wrapping_add(i.wrapping_mul(1013)));
        norm += amp;
        amp *= 0.5;
        freq *= 2.0;
    }
    if norm <= 0.0 {
        0.0
    } else {
        sum / norm
    }
}

pub fn noise3(x: f32, y: f32, z: f32, seed: u32) -> f32 {
    let fx0 = x.floor();
    let fy0 = y.floor();
    let fz0 = z.floor();
    let tx = fade(x - fx0);
    let ty = fade(y - fy0);
    let tz = fade(z - fz0);
    let (xi, yi, zi) = (fx0 as i32, fy0 as i32, fz0 as i32);

    let c000 = hash3i(xi, yi, zi, seed);
    let c100 = hash3i(xi + 1, yi, zi, seed);
    let c010 = hash3i(xi, yi + 1, zi, seed);
    let c110 = hash3i(xi + 1, yi + 1, zi, seed);
    let c001 = hash3i(xi, yi, zi + 1, seed);
    let c101 = hash3i(xi + 1, yi, zi + 1, seed);
    let c011 = hash3i(xi, yi + 1, zi + 1, seed);
    let c111 = hash3i(xi + 1, yi + 1, zi + 1, seed);

    let x00 = c000 + (c100 - c000) * tx;
    let x10 = c010 + (c110 - c010) * tx;
    let x01 = c001 + (c101 - c001) * tx;
    let x11 = c011 + (c111 - c011) * tx;

    let y0 = x00 + (x10 - x00) * ty;
    let y1 = x01 + (x11 - x01) * ty;

    y0 + (y1 - y0) * tz
}

// ---------------------------------------------------------------- 魔晶密度

/// 深度换来的魔晶密度加成：前 8 格不算，之后每深 10 格多约 1.8% 的出现率，
/// 到 58 格封顶 +9%。它单独摆出来是为了能测、能调，不用去猜噪声里发生了什么。
pub fn crystal_bias(depth: i32) -> f32 {
    ((depth.max(0) as f32 - 8.0) * 0.0018).clamp(0.0, 0.09)
}

// ---------------------------------------------------------------- 区块

#[allow(dead_code)]
pub struct Chunk {
    pub cx: i32,
    pub cz: i32,
    pub blocks: Vec<u8>,
    pub meshes: Vec<Mesh>,
    pub built: bool,
    pub dirty: bool,
    pub crystals: Vec<(i32, i32, i32)>,
}

impl Chunk {
    #[inline]
    fn idx(x: i32, y: i32, z: i32) -> usize {
        ((y * CS + z) * CS + x) as usize
    }

    #[inline]
    pub fn get(&self, x: i32, y: i32, z: i32) -> Block {
        if x < 0 || y < 0 || z < 0 || x >= CS || y >= CH || z >= CS {
            return Block::Air;
        }
        Block::from_u8(self.blocks[Chunk::idx(x, y, z)])
    }

    #[inline]
    pub fn set(&mut self, x: i32, y: i32, z: i32, b: Block) {
        if x < 0 || y < 0 || z < 0 || x >= CS || y >= CH || z >= CS {
            return;
        }
        self.blocks[Chunk::idx(x, y, z)] = b.to_u8();
        self.dirty = true;
    }
}

#[allow(dead_code)]
pub struct RayHit {
    pub block: (i32, i32, i32),
    pub prev: (i32, i32, i32),
    pub normal: Vec3,
    pub dist: f32,
}

pub struct World {
    pub seed: u32,
    /// 区块环半径：视距 = ring × CS + 8 格。半径越大顶点越多，帧率掉得很快
    pub view_ring: i32,
    pub chunks: HashMap<(i32, i32), Chunk>,
    pub atlas: Option<Texture2D>,
    /// 自上次被主循环取走以来，被挖掉（镐、爆炸、塌方都算）的魔晶块数
    pub crystals_mined: u32,
}

impl World {
    pub fn new(seed: u32) -> World {
        World {
            seed,
            view_ring: 4,
            chunks: HashMap::new(),
            atlas: None,
            crystals_mined: 0,
        }
    }

    pub fn set_atlas(&mut self, tex: Texture2D) {
        self.atlas = Some(tex);
    }

    // ---------------------------------------------------------- 生成

    pub fn height_at(&self, x: f32, z: f32) -> f32 {
        let cont = fbm2(x * 0.0062, z * 0.0062, self.seed, 4);
        let hills = fbm2(x * 0.031, z * 0.031, self.seed ^ 0xa5a5_1234, 3);
        let ridge_raw = noise2(x * 0.0125, z * 0.0125, self.seed ^ 0x1234_5678) * 2.0 - 1.0;
        let ridge = 1.0 - ridge_raw.abs();
        17.0 + cont * 30.0 + hills * 8.0 + ridge * 7.0
    }

    fn cave_at(&self, x: i32, y: i32, z: i32) -> bool {
        noise3(
            x as f32 * 0.072,
            y as f32 * 0.095,
            z as f32 * 0.072,
            self.seed ^ 0x5bd1_e995,
        ) > 0.655
    }

    /// 魔晶的密度跟着深度走：地表往下十几格几乎见不到，
    /// 越深阈值越低，五十格以下才成脉——这条曲线就是"往下走"的全部奖励。
    fn crystal_at(&self, x: i32, y: i32, z: i32, depth: i32) -> bool {
        noise3(
            x as f32 * 0.17,
            y as f32 * 0.17,
            z as f32 * 0.17,
            self.seed ^ 0x7f2c_1a3b,
        ) > 0.938 - crystal_bias(depth)
    }

    fn tree_at(&self, x: i32, z: i32) -> bool {
        // 出生点附近留出空地
        if x.abs() <= 4 && z.abs() <= 4 {
            return false;
        }
        hash2i(x, z, self.seed ^ 0x51ed_270b) > 0.982
    }

    pub fn generate(&self, cx: i32, cz: i32) -> Chunk {
        let mut blocks = vec![0u8; (CS * CH * CS) as usize];
        let mut crystals = Vec::new();

        for lx in 0..CS {
            for lz in 0..CS {
                let wx = cx * CS + lx;
                let wz = cz * CS + lz;
                let h = (self.height_at(wx as f32, wz as f32) as i32).clamp(3, CH - 14);
                let beach = h < 25;

                for y in 0..=h {
                    let b = if y == 0 {
                        Block::Bedrock
                    } else if y == h {
                        if beach {
                            Block::Sand
                        } else {
                            Block::Grass
                        }
                    } else if y >= h - 3 {
                        if beach {
                            Block::Sand
                        } else {
                            Block::Dirt
                        }
                    } else {
                        Block::Stone
                    };
                    blocks[Chunk::idx(lx, y, lz)] = b.to_u8();
                }

                for y in 2..h.saturating_sub(1) {
                    let i = Chunk::idx(lx, y, lz);
                    if blocks[i] != Block::Stone.to_u8() {
                        continue;
                    }
                    if self.cave_at(wx, y, wz) {
                        blocks[i] = 0;
                    } else if y < h - 5 && self.crystal_at(wx, y, wz, h - y) {
                        blocks[i] = Block::Crystal.to_u8();
                        crystals.push((wx, y, wz));
                    }
                }
            }
        }

        // 树
        for lx in 0..CS {
            for lz in 0..CS {
                let wx = cx * CS + lx;
                let wz = cz * CS + lz;
                if self.tree_at(wx, wz) {
                    self.place_tree(&mut blocks, lx, lz, wx, wz);
                }
            }
        }

        Chunk {
            cx,
            cz,
            blocks,
            meshes: Vec::new(),
            built: false,
            dirty: true,
            crystals,
        }
    }

    fn place_tree(&self, blocks: &mut [u8], lx: i32, lz: i32, wx: i32, wz: i32) {
        let h = (self.height_at(wx as f32, wz as f32) as i32).clamp(3, CH - 14);
        if blocks[Chunk::idx(lx, h, lz)] != Block::Grass.to_u8() {
            return;
        }
        let trunk = 4 + (hash2i(wx, wz, self.seed ^ 0xbeef_1234) * 3.0) as i32;
        for i in 1..=trunk {
            if h + i < CH {
                blocks[Chunk::idx(lx, h + i, lz)] = Block::Log.to_u8();
            }
        }
        let top = h + trunk;
        for dy in -2..=2i32 {
            for dx in -2..=2i32 {
                for dz in -2..=2i32 {
                    let d2 = dx * dx + dz * dz + dy * dy * 2;
                    if d2 > 6 {
                        continue;
                    }
                    if dy == -2 && d2 > 2 {
                        continue;
                    }
                    let (x, y, z) = (lx + dx, top + dy, lz + dz);
                    if x < 0 || z < 0 || x >= CS || z >= CS || y < 0 || y >= CH {
                        continue;
                    }
                    let i = Chunk::idx(x, y, z);
                    if blocks[i] == 0 {
                        blocks[i] = Block::Leaves.to_u8();
                    }
                }
            }
        }
    }

    /// 同步生成以 (cx,cz) 为中心、半径 r 的所有区块
    pub fn ensure_region(&mut self, cx: i32, cz: i32, r: i32) {
        for dz in -r..=r {
            for dx in -r..=r {
                let key = (cx + dx, cz + dz);
                if !self.chunks.contains_key(&key) {
                    let c = self.generate(key.0, key.1);
                    self.chunks.insert(key, c);
                }
            }
        }
    }

    // ---------------------------------------------------------- 访问

    pub fn block_at(&self, x: i32, y: i32, z: i32) -> Block {
        if y < 0 {
            return Block::Bedrock;
        }
        if y >= CH {
            return Block::Air;
        }
        let cx = x.div_euclid(CS);
        let cz = z.div_euclid(CS);
        let (lx, lz) = (x.rem_euclid(CS), z.rem_euclid(CS));
        match self.chunks.get(&(cx, cz)) {
            Some(c) => c.get(lx, y, lz),
            None => Block::Air,
        }
    }

    pub fn is_solid(&self, x: i32, y: i32, z: i32) -> bool {
        self.block_at(x, y, z).solid()
    }

    #[allow(dead_code)]
    pub fn chunk_loaded(&self, x: i32, z: i32) -> bool {
        self.chunks
            .contains_key(&(x.div_euclid(CS), z.div_euclid(CS)))
    }

    pub fn set_block(&mut self, x: i32, y: i32, z: i32, b: Block) {
        if y < 1 || y >= CH {
            return;
        }
        let (cx, cz) = (x.div_euclid(CS), z.div_euclid(CS));
        let (lx, lz) = (x.rem_euclid(CS), z.rem_euclid(CS));
        // 魔晶是在"被拿走"的那一刻结算的：镐挖、爆炸炸、方块塌都一样，
        // 主循环每帧取走 crystals_mined 加到玩家身上，世界本身不认识玩家。
        let before = self.block_at(x, y, z);
        if before == Block::Crystal && b != Block::Crystal {
            self.crystals_mined += 1;
        }
        if let Some(c) = self.chunks.get_mut(&(cx, cz)) {
            c.set(lx, y, lz, b);
            c.dirty = true;
        }
        // 边界方块影响邻居网格
        let mark = |kx: i32, kz: i32, this: &mut World| {
            if let Some(c) = this.chunks.get_mut(&(kx, kz)) {
                c.dirty = true;
            }
        };
        if lx == 0 {
            mark(cx - 1, cz, self);
        }
        if lx == CS - 1 {
            mark(cx + 1, cz, self);
        }
        if lz == 0 {
            mark(cx, cz - 1, self);
        }
        if lz == CS - 1 {
            mark(cx, cz + 1, self);
        }
    }

    pub fn surface_y(&self, wx: i32, wz: i32) -> i32 {
        for y in (0..CH).rev() {
            if self.block_at(wx, y, wz).solid() {
                return y + 1;
            }
        }
        1
    }

    // ---------------------------------------------------------- 射线

    pub fn raycast(&self, origin: Vec3, dir: Vec3, max_dist: f32) -> Option<RayHit> {
        let d = dir.normalize_or_zero();
        if d.length_squared() < 0.5 {
            return None;
        }
        let mut cx = origin.x.floor() as i32;
        let mut cy = origin.y.floor() as i32;
        let mut cz = origin.z.floor() as i32;

        let step_x = if d.x > 0.0 {
            1
        } else if d.x < 0.0 {
            -1
        } else {
            0
        };
        let step_y = if d.y > 0.0 {
            1
        } else if d.y < 0.0 {
            -1
        } else {
            0
        };
        let step_z = if d.z > 0.0 {
            1
        } else if d.z < 0.0 {
            -1
        } else {
            0
        };

        let ddx = if d.x.abs() < 1e-6 {
            f32::INFINITY
        } else {
            (1.0 / d.x).abs()
        };
        let ddy = if d.y.abs() < 1e-6 {
            f32::INFINITY
        } else {
            (1.0 / d.y).abs()
        };
        let ddz = if d.z.abs() < 1e-6 {
            f32::INFINITY
        } else {
            (1.0 / d.z).abs()
        };

        let mut tmx = if step_x == 0 {
            f32::INFINITY
        } else if step_x > 0 {
            ((cx as f32 + 1.0) - origin.x) * ddx
        } else {
            (origin.x - cx as f32) * ddx
        };
        let mut tmy = if step_y == 0 {
            f32::INFINITY
        } else if step_y > 0 {
            ((cy as f32 + 1.0) - origin.y) * ddy
        } else {
            (origin.y - cy as f32) * ddy
        };
        let mut tmz = if step_z == 0 {
            f32::INFINITY
        } else if step_z > 0 {
            ((cz as f32 + 1.0) - origin.z) * ddz
        } else {
            (origin.z - cz as f32) * ddz
        };

        let mut t = 0.0;
        let mut normal = vec3(0.0, 0.0, 0.0);
        let mut prev = (cx, cy, cz);

        while t <= max_dist {
            if self.block_at(cx, cy, cz).solid() {
                return Some(RayHit {
                    block: (cx, cy, cz),
                    prev,
                    normal,
                    dist: t,
                });
            }
            prev = (cx, cy, cz);
            if tmx <= tmy && tmx <= tmz {
                cx += step_x;
                t = tmx;
                tmx += ddx;
                normal = vec3(-step_x as f32, 0.0, 0.0);
            } else if tmy <= tmz {
                cy += step_y;
                t = tmy;
                tmy += ddy;
                normal = vec3(0.0, -step_y as f32, 0.0);
            } else {
                cz += step_z;
                t = tmz;
                tmz += ddz;
                normal = vec3(0.0, 0.0, -step_z as f32);
            }
            if cy < -1 || cy > CH {
                return None;
            }
        }
        None
    }

    // ---------------------------------------------------------- 流式加载

    pub fn update(&mut self, focus: Vec3, gen_budget: usize, mesh_budget: usize) {
        let pcx = (focus.x / CS as f32).floor() as i32;
        let pcz = (focus.z / CS as f32).floor() as i32;
        let r: i32 = self.view_ring;

        let mut added = 0;
        'gen: for ring in 0..=r {
            for dz in -ring..=ring {
                for dx in -ring..=ring {
                    if dx.abs() != ring && dz.abs() != ring {
                        continue;
                    }
                    let key = (pcx + dx, pcz + dz);
                    if self.chunks.contains_key(&key) {
                        continue;
                    }
                    let c = self.generate(key.0, key.1);
                    self.chunks.insert(key, c);
                    added += 1;
                    if added >= gen_budget {
                        break 'gen;
                    }
                }
            }
        }

        let mut keys: Vec<(i32, i32)> = self
            .chunks
            .iter()
            .filter(|(_, c)| c.dirty || !c.built)
            .map(|(k, _)| *k)
            .collect();
        keys.sort_by_key(|k| (k.0 - pcx) * (k.0 - pcx) + (k.1 - pcz) * (k.1 - pcz));

        let mut built = 0;
        for key in keys {
            if built >= mesh_budget {
                break;
            }
            if !self.neighbors_ready(key.0, key.1) {
                continue;
            }
            let meshes = self.build_chunk_meshes(key.0, key.1);
            if let Some(c) = self.chunks.get_mut(&key) {
                c.meshes = meshes;
                c.built = true;
                c.dirty = false;
            }
            built += 1;
        }
    }

    fn neighbors_ready(&self, cx: i32, cz: i32) -> bool {
        self.chunks.contains_key(&(cx - 1, cz))
            && self.chunks.contains_key(&(cx + 1, cz))
            && self.chunks.contains_key(&(cx, cz - 1))
            && self.chunks.contains_key(&(cx, cz + 1))
    }

    // ---------------------------------------------------------- 网格化

    pub fn build_chunk_meshes(&self, cx: i32, cz: i32) -> Vec<Mesh> {
        let mut builder = MeshBuilder::new(self.atlas.clone());
        let chunk = match self.chunks.get(&(cx, cz)) {
            Some(c) => c,
            None => return Vec::new(),
        };
        let ox = (cx * CS) as f32;
        let oz = (cz * CS) as f32;

        for y in 0..CH {
            for z in 0..CS {
                for x in 0..CS {
                    let b = chunk.get(x, y, z);
                    if b == Block::Air {
                        continue;
                    }
                    let (top, side, bottom) = b.tiles();
                    let wx = cx * CS + x;
                    let wz = cz * CS + z;
                    for f in 0..6usize {
                        let d = FACE_DIR[f];
                        if self.block_at(wx + d.0, y + d.1, wz + d.2).solid() {
                            continue;
                        }
                        let tile = match f {
                            2 => top,
                            3 => bottom,
                            _ => side,
                        };
                        builder.add_quad(
                            vec3(ox + x as f32, y as f32, oz + z as f32),
                            f,
                            tile,
                            FACE_SHADE[f],
                        );
                    }
                }
            }
        }
        builder.finish()
    }

    // ---------------------------------------------------------- 绘制

    pub fn draw(&self, eye: Vec3, forward: Vec3) {
        let max2 = (VIEW + 24.0) * (VIEW + 24.0);
        for ((cx, cz), chunk) in self.chunks.iter() {
            if chunk.meshes.is_empty() {
                continue;
            }
            let center = vec3(
                *cx as f32 * CS as f32 + 8.0,
                40.0,
                *cz as f32 * CS as f32 + 8.0,
            );
            let to = center - eye;
            if to.length_squared() > max2 {
                continue;
            }
            if to.dot(forward) < -24.0 {
                continue;
            }
            for m in chunk.meshes.iter() {
                draw_mesh(m);
            }
        }
    }
}

// ---------------------------------------------------------------- 面数据

const FACE_DIR: [(i32, i32, i32); 6] = [
    (1, 0, 0),
    (-1, 0, 0),
    (0, 1, 0),
    (0, -1, 0),
    (0, 0, 1),
    (0, 0, -1),
];

// 每个面的 4 个角（相对方块原点），逆时针朝外
const FACE_CORNERS: [[[f32; 3]; 4]; 6] = [
    [
        [1.0, 0.0, 0.0],
        [1.0, 1.0, 0.0],
        [1.0, 1.0, 1.0],
        [1.0, 0.0, 1.0],
    ],
    [
        [0.0, 0.0, 1.0],
        [0.0, 1.0, 1.0],
        [0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0],
    ],
    [
        [0.0, 1.0, 0.0],
        [0.0, 1.0, 1.0],
        [1.0, 1.0, 1.0],
        [1.0, 1.0, 0.0],
    ],
    [
        [0.0, 0.0, 1.0],
        [0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [1.0, 0.0, 1.0],
    ],
    [
        [1.0, 0.0, 1.0],
        [1.0, 1.0, 1.0],
        [0.0, 1.0, 1.0],
        [0.0, 0.0, 1.0],
    ],
    [
        [0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [1.0, 1.0, 0.0],
        [1.0, 0.0, 0.0],
    ],
];

const FACE_UV: [[[f32; 2]; 4]; 6] = [
    [[0.0, 1.0], [0.0, 0.0], [1.0, 0.0], [1.0, 1.0]],
    [[0.0, 1.0], [0.0, 0.0], [1.0, 0.0], [1.0, 1.0]],
    [[0.0, 0.0], [0.0, 1.0], [1.0, 1.0], [1.0, 0.0]],
    [[0.0, 1.0], [0.0, 0.0], [1.0, 0.0], [1.0, 1.0]],
    [[0.0, 1.0], [0.0, 0.0], [1.0, 0.0], [1.0, 1.0]],
    [[0.0, 1.0], [0.0, 0.0], [1.0, 0.0], [1.0, 1.0]],
];

const FACE_SHADE: [f32; 6] = [0.76, 0.62, 1.0, 0.44, 0.88, 0.56];

fn tile_uv(tile: usize, uv: Vec2) -> Vec2 {
    let cols = ATLAS_COLS as f32;
    let inset = 0.35 / (ATLAS_COLS * TILE_PX) as f32;
    let col = (tile % ATLAS_COLS as usize) as f32;
    let row = (tile / ATLAS_COLS as usize) as f32;
    let u0 = col / cols + inset;
    let u1 = (col + 1.0) / cols - inset;
    let v0 = row / cols + inset;
    let v1 = (row + 1.0) / cols - inset;
    vec2(u0 + (u1 - u0) * uv.x, v0 + (v1 - v0) * uv.y)
}

struct MeshBuilder {
    verts: Vec<Vertex>,
    idxs: Vec<u16>,
    out: Vec<Mesh>,
    tex: Option<Texture2D>,
}

impl MeshBuilder {
    fn new(tex: Option<Texture2D>) -> MeshBuilder {
        MeshBuilder {
            verts: Vec::with_capacity(8192),
            idxs: Vec::with_capacity(12288),
            out: Vec::new(),
            tex,
        }
    }

    fn flush(&mut self) {
        if self.verts.is_empty() {
            return;
        }
        self.out.push(Mesh {
            vertices: std::mem::take(&mut self.verts),
            indices: std::mem::take(&mut self.idxs),
            texture: self.tex.clone(),
        });
    }

    fn add_quad(&mut self, base: Vec3, f: usize, tile: usize, shade: f32) {
        if self.verts.len() + 4 > 60000 {
            self.flush();
        }
        let start = self.verts.len() as u16;
        for k in 0..4 {
            let c = FACE_CORNERS[f][k];
            let uv = FACE_UV[f][k];
            let p = base + vec3(c[0], c[1], c[2]);
            let tuv = tile_uv(tile, vec2(uv[0], uv[1]));
            let color = Color::new(shade, shade, shade, 1.0);
            self.verts
                .push(Vertex::new(p.x, p.y, p.z, tuv.x, tuv.y, color));
        }
        self.idxs
            .extend_from_slice(&[start, start + 1, start + 2, start, start + 2, start + 3]);
    }

    fn finish(mut self) -> Vec<Mesh> {
        self.flush();
        self.out
    }
}
