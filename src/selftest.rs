//! 无窗口自检：世界生成、网格、射线、破坏、法术编译、重力落地。
use macroquad::prelude::*;

use crate::entities::Enemies;
use crate::player::{MoveInput, Player};
use crate::spell::{self, Rune, SpellSystem};
use crate::world::{Block, World, CH, CS};

macro_rules! check {
    ($fails:ident, $name:expr, $cond:expr) => {{
        let ok = $cond;
        if ok {
            println!("[ok]   {}", $name);
        } else {
            println!("[FAIL] {}", $name);
            $fails += 1;
        }
        ok
    }};
}

pub fn run() {
    let mut fails = 0;

    // ---- 世界生成
    let mut world = World::new(12_345);
    world.ensure_region(0, 0, 1);
    check!(fails, "生成 9 个区块", world.chunks.len() == 9);

    let sy = world.surface_y(4, 4);
    check!(fails, "地表高度合理", sy > 3 && sy < CH - 8);
    check!(
        fails,
        "地表下方为固体",
        world.block_at(4, sy - 1, 4).solid()
    );
    check!(
        fails,
        "地表上方为空气",
        !world.block_at(4, sy + 1, 4).solid()
    );
    check!(
        fails,
        "y=0 为基岩",
        world.block_at(4, 0, 4) == Block::Bedrock
    );

    // ---- 射线
    let origin = vec3(4.5, sy as f32 + 6.0, 4.5);
    let hit = world.raycast(origin, vec3(0.0, -1.0, 0.0), 32.0);
    let hit_ok = match &hit {
        Some(h) => h.dist < 8.0 && h.block.1 == sy - 1,
        None => false,
    };
    check!(fails, "向下射线命中地表", hit_ok);

    // ---- 网格
    world.update(vec3(4.0, 40.0, 4.0), 0, 64);
    let meshes = world
        .chunks
        .get(&(0, 0))
        .map(|c| c.meshes.len())
        .unwrap_or(0);
    check!(fails, "中心区块生成网格", meshes > 0);

    let mut verts = 0usize;
    let mut geometry_ok = true;
    if let Some(c) = world.chunks.get(&(0, 0)) {
        for m in c.meshes.iter() {
            verts += m.vertices.len();
            for v in m.vertices.iter() {
                if v.position.x < -1.0
                    || v.position.x > CS as f32 + 1.0
                    || v.position.z < -1.0
                    || v.position.z > CS as f32 + 1.0
                    || v.position.y < -1.0
                    || v.position.y > CH as f32 + 2.0
                {
                    geometry_ok = false;
                }
                if v.uv.x < 0.0 || v.uv.x > 1.0 || v.uv.y < 0.0 || v.uv.y > 1.0 {
                    geometry_ok = false;
                }
            }
            for i in m.indices.iter() {
                if *i as usize >= m.vertices.len() {
                    geometry_ok = false;
                }
            }
            if m.indices.len() % 3 != 0 {
                geometry_ok = false;
            }
        }
    }
    check!(fails, "网格顶点数量正常", verts > 1000);
    check!(fails, "顶点/索引/UV 在合法范围", geometry_ok);

    // ---- 方块编辑
    let old = world.block_at(4, sy - 1, 4);
    world.set_block(4, sy - 1, 4, Block::Air);
    check!(
        fails,
        "破坏方块生效",
        world.block_at(4, sy - 1, 4) == Block::Air
    );
    world.set_block(4, sy - 1, 4, old);
    check!(fails, "回填方块生效", world.block_at(4, sy - 1, 4) == old);

    // ---- 法术编译
    let (casts, cost) = spell::compile(&[Rune::Split, Rune::Ember, Rune::Pierce, Rune::Frost]);
    check!(fails, "编译出 2 条施法指令", casts.len() == 2);
    check!(
        fails,
        "分裂修饰绑定到炎爆",
        casts[0].rune == Rune::Ember && casts[0].mods.split == 1
    );
    check!(
        fails,
        "穿透修饰绑定到霜锥",
        casts[1].rune == Rune::Frost && casts[1].mods.pierce == 1 && casts[1].mods.split == 0
    );
    check!(fails, "魔力消耗累加正确", (cost - 31.0).abs() < 0.01);

    // ---- 施法
    let mut spells = SpellSystem::new();
    let mut player = Player::new(vec3(4.5, sy as f32 + 2.0, 4.5));
    let mut enemies = Enemies::new();
    spells.cooldown = 0.0;
    let mana_before = player.mana;
    let cast_ok = spells.try_cast(&mut player, vec3(0.0, 0.0, 1.0), &mut world, &mut enemies);
    check!(
        fails,
        "施法生成 4 枚弹体（炎爆分裂 3 + 霜锥 1）",
        cast_ok && spells.projectiles.len() == 4
    );
    check!(fails, "施法扣除魔力", player.mana < mana_before);

    // ---- 敌人与爆炸
    enemies.spawn(vec3(6.5, sy as f32 + 1.0, 8.5));
    let killed = enemies.damage_at(vec3(6.5, sy as f32 + 1.0, 8.5), 2.0, 50.0);
    check!(
        fails,
        "爆炸伤害可击杀魔物",
        killed >= 1 && enemies.len() == 0
    );

    spell::carve(&mut world, vec3(4.5, (sy - 1) as f32 + 0.5, 4.5), 1.6);
    check!(
        fails,
        "球形挖除清除方块",
        world.block_at(4, sy - 1, 4) == Block::Air
    );

    // ---- 物理（用一块未被破坏的独立世界）
    let mut pw = World::new(999);
    pw.ensure_region(0, 0, 1);
    let sy3 = pw.surface_y(20, 20);
    let mut p2 = Player::new(vec3(20.5, sy3 as f32 + 8.0, 20.5));
    let input = MoveInput::default();
    for _ in 0..300 {
        p2.update(&pw, 1.0 / 60.0, &input);
    }
    let landed = (p2.pos.y - sy3 as f32).abs() < 1.2;
    check!(fails, "重力下落并站在地表", landed);
    check!(fails, "不会穿透地形", p2.pos.y > 2.0);

    println!();
    if fails == 0 {
        println!("全部自检通过。");
    } else {
        println!("{} 项自检失败。", fails);
        std::process::exit(1);
    }
}
