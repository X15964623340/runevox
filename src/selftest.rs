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
        casts[0].cast.rune == Rune::Ember && casts[0].cast.mods.split == 1
    );
    check!(
        fails,
        "穿透修饰绑定到霜锥",
        casts[1].cast.rune == Rune::Frost
            && casts[1].cast.mods.pierce == 1
            && casts[1].cast.mods.split == 0
    );
    check!(fails, "魔力消耗累加正确", (cost - 31.0).abs() < 0.01);

    // ---- 控制流符文：编译出时间轴与条件
    let (steps, cost) = spell::compile(&[Rune::Delay, Rune::Ember]);
    check!(
        fails,
        "迟滞把炎爆排到 0.8s",
        steps.len() == 1 && (steps[0].at - spell::DELAY_STEP).abs() < 0.01
    );
    check!(fails, "迟滞单独计费", (cost - 19.0).abs() < 0.01);

    let (steps, cost) = spell::compile(&[Rune::Echo, Rune::Frost]);
    check!(
        fails,
        "回响把霜锥展开成 3 条",
        steps.len() == 3 && (steps[2].at - spell::ECHO_GAP * 2.0).abs() < 0.01
    );
    check!(fails, "回响按 3 条计费", (cost - 33.0).abs() < 0.01);

    let (steps, _) = spell::compile(&[Rune::Delay, Rune::Echo, Rune::Guard, Rune::Ember]);
    check!(
        fails,
        "控制符文组合保留条件与时间",
        steps.len() == 3
            && steps
                .iter()
                .all(|s| s.guards == vec![spell::Guard::FoeInSight])
            && (steps[0].at - spell::DELAY_STEP).abs() < 0.01
    );

    // ---- 段结构：启 / 合 把控制符文的作用范围扩到一整段
    let (steps, cost) = spell::compile(&[Rune::Open, Rune::Ember, Rune::Frost, Rune::Close]);
    check!(
        fails,
        "段里两条效果各自成步",
        steps.len() == 2
            && steps.iter().all(|s| s.at.abs() < 0.001)
            && (cost - 14.0 - 9.0 - 4.0).abs() < 0.01
    );

    let (steps, _) = spell::compile(&[
        Rune::Guard,
        Rune::Open,
        Rune::Ember,
        Rune::Frost,
        Rune::Close,
    ]);
    check!(
        fails,
        "伺机罩住整段：两条都带条件",
        steps.len() == 2
            && steps
                .iter()
                .all(|s| s.guards == vec![spell::Guard::FoeInSight])
    );

    let (steps, cost) = spell::compile(&[
        Rune::Echo,
        Rune::Open,
        Rune::Ember,
        Rune::Frost,
        Rune::Close,
    ]);
    // 段内没有延迟，整段按 BLOCK_MIN 计长，重复三遍各错开 BLOCK_MIN + ECHO_GAP
    let wave = spell::BLOCK_MIN + spell::ECHO_GAP;
    check!(
        fails,
        "回响罩住整段：两段效果各放三遍",
        steps.len() == 6 && (steps[4].at - wave * 2.0).abs() < 0.01
    );
    check!(
        fails,
        "段重复按展开后的条数计费",
        (cost - 79.0).abs() < 0.01
    );

    let (steps, _) = spell::compile(&[
        Rune::Guard,
        Rune::Open,
        Rune::Urgent,
        Rune::Open,
        Rune::Ember,
        Rune::Close,
        Rune::Close,
    ]);
    check!(
        fails,
        "嵌套段的条件层层叠加",
        steps.len() == 1
            && steps[0].guards == vec![spell::Guard::FoeInSight, spell::Guard::NearDeath]
    );

    let (steps, _) = spell::compile(&[
        Rune::Open,
        Rune::Delay,
        Rune::Ember,
        Rune::Close,
        Rune::Frost,
    ]);
    check!(
        fails,
        "段结束后外层时间轴接着排",
        steps.len() == 2
            && (steps[0].at - spell::DELAY_STEP).abs() < 0.01
            && (steps[1].at - spell::DELAY_STEP).abs() < 0.01
    );

    let (steps, _) = spell::compile(&[Rune::Close, Rune::Ember]);
    check!(
        fails,
        "多余的合拢被忽略",
        steps.len() == 1 && steps[0].cast.rune == Rune::Ember
    );

    let (steps, cost) = spell::compile(&[Rune::Open, Rune::Ember]);
    check!(
        fails,
        "未合拢的段自动收口",
        steps.len() == 1 && (cost - 16.0).abs() < 0.01
    );

    // 修饰也按层走：开段时整份带进去，合拢时没等到效果的作废，不会漏到段外
    let (steps, _) = spell::compile(&[Rune::Split, Rune::Open, Rune::Ember, Rune::Close]);
    check!(
        fails,
        "开段前的修饰带进段里",
        steps.len() == 1 && steps[0].cast.mods.split == 1
    );
    let (steps, _) = spell::compile(&[Rune::Open, Rune::Split, Rune::Close, Rune::Ember]);
    check!(
        fails,
        "段内没等到效果的修饰不漏到段外",
        steps.len() == 1 && steps[0].cast.mods.split == 0
    );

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

    // ---- 条件与延迟：运行时行为
    let mut guarded = SpellSystem::new();
    guarded.program = vec![Rune::Guard, Rune::Ember];
    let mut pg = Player::new(vec3(4.5, sy as f32 + 2.0, 4.5));
    pg.mana = pg.max_mana;
    let mut eg = Enemies::new();
    let mana_g = pg.mana;
    let fired = guarded.try_cast(&mut pg, vec3(0.0, 0.0, 1.0), &mut world, &mut eg);
    check!(
        fails,
        "视野内无魔物时伺机不发射",
        fired && guarded.projectiles.is_empty()
    );
    check!(
        fails,
        "伺机跳过后只收条件本身的魔力",
        (mana_g - pg.mana - 6.0).abs() < 0.01
    );

    eg.spawn(vec3(4.5, sy as f32 + 1.2, 10.5));
    guarded.cooldown = 0.0;
    pg.mana = pg.max_mana;
    let fired = guarded.try_cast(&mut pg, vec3(0.0, 0.0, 1.0), &mut world, &mut eg);
    check!(
        fails,
        "视野内有魔物时伺机放行",
        fired && guarded.projectiles.len() == 1
    );
    guarded.projectiles.clear();

    // 整段被条件挡下：两条一起跳过，只留下控制与结构符文的钱
    let mut gblock = SpellSystem::new();
    gblock.program = vec![
        Rune::Guard,
        Rune::Open,
        Rune::Ember,
        Rune::Frost,
        Rune::Close,
    ];
    let mut pgb = Player::new(vec3(4.5, sy as f32 + 2.0, 4.5));
    pgb.mana = pgb.max_mana;
    let mut egb = Enemies::new();
    let fired = gblock.try_cast(&mut pgb, vec3(0.0, 0.0, 1.0), &mut world, &mut egb);
    check!(
        fails,
        "视野内无魔物时整段都不发射",
        fired && gblock.projectiles.is_empty()
    );
    check!(
        fails,
        "整段跳过只收控制与结构的魔力",
        (pgb.max_mana - pgb.mana - 10.0).abs() < 0.01
    );

    egb.spawn(vec3(4.5, sy as f32 + 1.2, 10.5));
    gblock.cooldown = 0.0;
    pgb.mana = pgb.max_mana;
    let fired = gblock.try_cast(&mut pgb, vec3(0.0, 0.0, 1.0), &mut world, &mut egb);
    check!(
        fails,
        "视野内有魔物时整段放行",
        fired && gblock.projectiles.len() == 2
    );

    // 整段重复：一波一波按段的长度错开
    let mut rblock = SpellSystem::new();
    rblock.program = vec![Rune::Echo, Rune::Open, Rune::Ember, Rune::Close];
    let mut prb = Player::new(vec3(4.5, sy as f32 + 2.0, 4.5));
    prb.mana = prb.max_mana;
    let mut erb = Enemies::new();
    let fired = rblock.try_cast(&mut prb, vec3(0.0, 0.0, 1.0), &mut world, &mut erb);
    check!(
        fails,
        "整段重复第一波当帧落地",
        fired
            && rblock
                .progress()
                .map(|(done, total, _)| done == 1 && total == 3)
                .unwrap_or(false)
    );
    rblock.update(
        spell::BLOCK_MIN + spell::ECHO_GAP + 0.02,
        &mut world,
        &mut prb,
        &mut erb,
    );
    check!(
        fails,
        "整段重复第二波按段的长度错开",
        rblock
            .progress()
            .map(|(done, total, _)| done == 2 && total == 3)
            .unwrap_or(false)
    );

    let mut delayed = SpellSystem::new();
    delayed.program = vec![Rune::Delay, Rune::Mend];
    let mut pd = Player::new(vec3(4.5, sy as f32 + 3.0, 4.5));
    pd.mana = pd.max_mana;
    pd.hp = 50.0;
    let mut ed = Enemies::new();
    let fired = delayed.try_cast(&mut pd, vec3(0.0, 0.0, 1.0), &mut world, &mut ed);
    check!(
        fails,
        "延迟治疗当帧不生效",
        fired && (pd.hp - 50.0).abs() < 0.01
    );
    check!(
        fails,
        "执行中的程序能报出进度",
        delayed
            .progress()
            .map(|(done, total, _)| done == 0 && total == 1)
            .unwrap_or(false)
    );
    delayed.update(spell::DELAY_STEP + 0.05, &mut world, &mut pd, &mut ed);
    check!(fails, "到时后延迟治疗生效", pd.hp > 50.0);

    let mut urgent = SpellSystem::new();
    urgent.program = vec![Rune::Urgent, Rune::Mend];
    let mut pu = Player::new(vec3(4.5, sy as f32 + 3.0, 4.5));
    pu.mana = pu.max_mana;
    pu.hp = 100.0;
    let mut eu = Enemies::new();
    urgent.try_cast(&mut pu, vec3(0.0, 0.0, 1.0), &mut world, &mut eu);
    check!(
        fails,
        "伤势不足时危急不治疗",
        (pu.hp - 100.0).abs() < 0.01 && (pu.max_mana - pu.mana - 5.0).abs() < 0.01
    );
    urgent.cooldown = 0.0;
    pu.hp = 30.0;
    pu.mana = pu.max_mana;
    urgent.try_cast(&mut pu, vec3(0.0, 0.0, 1.0), &mut world, &mut eu);
    check!(fails, "生命不足四成时危急治疗", pu.hp > 30.0);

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

    // ---- 魔晶经济：挖到算数、炼化变强、深处的魔灵更硬
    world.crystals_mined = 0;
    let crystal_block = world
        .chunks
        .values()
        .find_map(|c| c.crystals.first().copied());
    let mined_ok = match crystal_block {
        Some((wx, wy, wz)) => {
            world.set_block(wx, wy, wz, Block::Air);
            world.crystals_mined == 1 && !world.block_at(wx, wy, wz).solid()
        }
        None => false,
    };
    check!(fails, "挖掉魔晶块会计数", mined_ok);

    check!(
        fails,
        "魔晶密度：浅处不加成",
        crate::world::crystal_bias(4) == 0.0
    );
    check!(
        fails,
        "魔晶密度：越深越密，封顶 +9%",
        crate::world::crystal_bias(28) > 0.03
            && (crate::world::crystal_bias(80) - 0.09).abs() < 1e-6
    );

    let mut pr = Player::new(vec3(0.0, 10.0, 0.0));
    pr.crystals = 3;
    let first_cost = pr.refine_cost();
    let refined = pr.refine();
    check!(
        fails,
        "炼化：扣 3 块魔晶、魔力上限 +18、伤害 +7%",
        refined
            && first_cost == 3
            && pr.crystals == 0
            && (pr.max_mana - 118.0).abs() < 0.01
            && (pr.power - 1.07).abs() < 0.001
    );
    let max_before = pr.max_mana;
    check!(
        fails,
        "魔晶不够时炼化不生效",
        !pr.refine() && pr.refines == 1 && (pr.max_mana - max_before).abs() < 0.01
    );

    let mut et = Enemies::new();
    et.spawn_tier(vec3(0.0, 5.0, 0.0), 3);
    check!(
        fails,
        "深层魔灵血量与咬伤都更高",
        et.list[0].max_hp > 60.0 && et.list[0].dmg > 14.0
    );

    let mut sp = SpellSystem::new();
    sp.program = vec![Rune::Ember];
    let mut pp = Player::new(vec3(4.5, sy as f32 + 3.0, 4.5));
    pp.power = 1.5;
    pp.mana = pp.max_mana;
    let mut ep = Enemies::new();
    sp.try_cast(&mut pp, vec3(0.0, 0.0, 1.0), &mut world, &mut ep);
    check!(
        fails,
        "炼化加成落到弹体伤害上",
        sp.projectiles
            .first()
            .map(|p| (p.dmg - 24.0).abs() < 0.01)
            .unwrap_or(false)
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
