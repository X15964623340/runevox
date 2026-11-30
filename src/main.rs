//! RuneVox —— 体素世界 + 符文编程法术的冒险游戏骨架。
//!
//! 运行：cargo run
//! 自检：cargo run -- --selftest
//! 截图：cargo run -- --shot preview.png
mod entities;
mod hud;
mod player;
mod selftest;
mod spell;
mod world;

use macroquad::prelude::*;
use std::collections::HashSet;

use entities::Enemies;
use hud::Hud;
use player::{MoveInput, Player, HALF_W, HEIGHT};
use spell::{Rune, SpellSystem};
use world::{Block, World, CS};

fn window_conf() -> macroquad::conf::Conf {
    let base = Conf {
        window_title: "RuneVox · 符文体素".to_owned(),
        window_width: 1280,
        window_height: 720,
        high_dpi: true,
        sample_count: 4,
        ..Default::default()
    };
    let mut cfg = macroquad::conf::Conf::from(base);
    // 默认只有 10000 顶点 / 5000 索引，体素区块网格会超限被截断
    cfg.draw_call_vertex_capacity = 65535;
    cfg.draw_call_index_capacity = 98304;
    cfg
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--selftest") {
        selftest::run();
        return;
    }
    let shot = args
        .iter()
        .position(|a| a == "--shot")
        .map(|i| args.get(i + 1).cloned().unwrap_or_else(|| "shot.png".to_owned()));

    macroquad::Window::from_config(window_conf(), run(shot));
}

async fn load_cjk_font() -> Option<Font> {
    let candidates = [
        "C:/Windows/Fonts/simhei.ttf",
        "C:/Windows/Fonts/Deng.ttf",
        "C:/Windows/Fonts/simkai.ttf",
        "C:/Windows/Fonts/msyh.ttc",
    ];
    for path in candidates {
        if let Ok(font) = load_ttf_font(path).await {
            return Some(font);
        }
    }
    None
}

#[cfg(windows)]
fn warp_cursor_center() {
    #[repr(C)]
    struct Rect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }
    #[link(name = "user32")]
    extern "system" {
        fn GetActiveWindow() -> isize;
        fn GetWindowRect(hwnd: isize, rect: *mut Rect) -> i32;
        fn SetCursorPos(x: i32, y: i32) -> i32;
    }
    unsafe {
        let hwnd = GetActiveWindow();
        if hwnd == 0 {
            return;
        }
        let mut rect = Rect {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        if GetWindowRect(hwnd, &mut rect) != 0 {
            SetCursorPos((rect.left + rect.right) / 2, (rect.top + rect.bottom) / 2);
        }
    }
}

#[cfg(not(windows))]
fn warp_cursor_center() {}

fn player_blocks_cell(p: &Player, x: i32, y: i32, z: i32) -> bool {
    let min_x = p.pos.x - HALF_W;
    let max_x = p.pos.x + HALF_W;
    let min_y = p.pos.y;
    let max_y = p.pos.y + HEIGHT;
    let min_z = p.pos.z - HALF_W;
    let max_z = p.pos.z + HALF_W;
    (x as f32 + 1.0) > min_x
        && (x as f32) < max_x
        && (y as f32 + 1.0) > min_y
        && (y as f32) < max_y
        && (z as f32 + 1.0) > min_z
        && (z as f32) < max_z
}

async fn run(shot: Option<String>) {
    let font = load_cjk_font().await;

    let mut world = World::new(20_261_130);
    world.set_atlas(world::make_atlas());
    world.ensure_region(0, 0, 2);

    // 找一个头顶是空的草地作为出生点
    let mut spawn = (0i32, world.surface_y(0, 0), 0i32);
    'search: for r in 0..10 {
        for dz in -r..=r {
            for dx in -r..=r {
                let (x, z) = (dx, dz);
                let y = world.surface_y(x, z);
                if world.block_at(x, y, z) == Block::Air
                    && world.block_at(x, y + 1, z) == Block::Air
                    && world.block_at(x, y - 1, z) == Block::Grass
                {
                    spawn = (x, y, z);
                    break 'search;
                }
            }
        }
    }

    let mut player = Player::new(vec3(
        spawn.0 as f32 + 0.5,
        spawn.1 as f32 + 0.15,
        spawn.2 as f32 + 0.5,
    ));
    player.spawn = player.pos;
    player.yaw = 0.9;
    player.pitch = -0.18;
    let cast_demo = std::env::args().any(|a| a == "--cast");
    if shot.is_some() {
        player.pitch = -0.34;
    }

    let mut spells = SpellSystem::new();
    let mut enemies = Enemies::new();
    let mut h = Hud::new(font);
    h.say("欢迎来到 RuneVox —— 按 Tab 编写你的法术序列");
    if std::env::args().any(|a| a == "--editor") {
        h.editing = true;
    }

    let mut visited: HashSet<(i32, i32)> = HashSet::new();
    let mut prev_mouse = mouse_position_local();
    let mut action_cd = 0.0f32;
    let mut frames: u32 = 0;
    let mut fps_smooth = 60.0f32;

    show_mouse(false);

    loop {
        let dt = get_frame_time().min(0.05);
        action_cd = (action_cd - dt).max(0.0);
        h.tick(dt);
        fps_smooth = fps_smooth * 0.92 + get_fps() as f32 * 0.08;

        if is_key_pressed(KeyCode::Escape) {
            std::process::exit(0);
        }

        // ---------------------------------------------------------- 输入
        if is_key_pressed(KeyCode::Tab) {
            h.editing = !h.editing;
            show_mouse(h.editing);
            if !h.editing {
                warp_cursor_center();
                prev_mouse = vec2(screen_width() * 0.5, screen_height() * 0.5);
            }
        }

        let mut input = MoveInput::default();

        if h.editing {
            let n = Rune::ALL.len();
            if is_key_pressed(KeyCode::Down) {
                h.sel = (h.sel + 1) % n;
            }
            if is_key_pressed(KeyCode::Up) {
                h.sel = (h.sel + n - 1) % n;
            }
            if is_key_pressed(KeyCode::Enter) {
                let r = Rune::ALL[h.sel];
                if spells.push_rune(r) {
                    h.say(format!("追加符文：{}", r.name()));
                } else {
                    h.say("序列已满（上限 8），先撤销一个");
                }
            }
            if is_key_pressed(KeyCode::Backspace) {
                spells.pop_rune();
                h.say("撤销最后一个符文");
            }
            if is_key_pressed(KeyCode::Delete) {
                spells.program.clear();
                h.say("已清空法术序列");
            }
        } else {
            // 鼠标视角
            let cur = mouse_position_local();
            let d = cur - prev_mouse;
            // 光标回中或窗口切换会产生巨大跳变，直接丢弃
            if d.length() < 90.0 && frames > 2 {
                player.look(d.x, d.y, 0.0024);
            }
            warp_cursor_center();
            prev_mouse = vec2(screen_width() * 0.5, screen_height() * 0.5);

            input.forward = is_key_down(KeyCode::W);
            input.back = is_key_down(KeyCode::S);
            input.left = is_key_down(KeyCode::A);
            input.right = is_key_down(KeyCode::D);
            input.up = is_key_down(KeyCode::Space);
            input.down = is_key_down(KeyCode::LeftControl);
            input.sprint = is_key_down(KeyCode::LeftShift);

            if is_key_pressed(KeyCode::F) {
                player.fly = !player.fly;
                h.say(if player.fly {
                    "飞行模式：空格上升 / Ctrl 下降"
                } else {
                    "步行模式"
                });
            }
            if is_key_pressed(KeyCode::Key1) {
                h.tool = 0;
            }
            if is_key_pressed(KeyCode::Key2) {
                h.tool = 1;
            }
            if is_key_pressed(KeyCode::Key3) {
                h.tool = 2;
            }

            // 右键：快捷施法
            if is_mouse_button_pressed(MouseButton::Right) {
                let dir = player.forward();
                let ok = spells.try_cast(&mut player, dir, &mut world, &mut enemies);
                if !ok {
                    if !spells.program.iter().any(|r| r.is_effect()) {
                        h.say("序列里还没有「效果」符文，按 Tab 添加");
                    } else if player.mana < spells.cost() {
                        h.say("魔力不足");
                    }
                }
            }

            // 左键：使用当前工具
            if is_mouse_button_down(MouseButton::Left) && action_cd <= 0.0 {
                match h.tool {
                    0 => {
                        let dir = player.forward();
                        let ok = spells.try_cast(&mut player, dir, &mut world, &mut enemies);
                        if !ok && player.mana < spells.cost() {
                            h.say("魔力不足");
                        }
                    }
                    1 => {
                        if let Some(hit) = world.raycast(player.eye(), player.forward(), 6.0) {
                            let b = world.block_at(hit.block.0, hit.block.1, hit.block.2);
                            if b == Block::Bedrock {
                                h.say("基岩无法破坏");
                                action_cd = 0.25;
                            } else if b.solid() {
                                world.set_block(hit.block.0, hit.block.1, hit.block.2, Block::Air);
                                action_cd = 0.14;
                            }
                        }
                    }
                    _ => {
                        if let Some(hit) = world.raycast(player.eye(), player.forward(), 6.0) {
                            let (x, y, z) = hit.prev;
                            if !world.block_at(x, y, z).solid()
                                && !player_blocks_cell(&player, x, y, z)
                            {
                                world.set_block(x, y, z, Block::Dirt);
                                action_cd = 0.18;
                            }
                        }
                    }
                }
            }
        }

        // ---------------------------------------------------------- 更新
        player.update(&world, dt, &input);
        world.update(player.pos, 3, 2);
        spells.update(dt, &mut world, &mut player, &mut enemies);
        enemies.update(dt, &mut player, &world);
        player.mana = (player.mana + 9.5 * dt).min(player.max_mana);

        // 新进入的区块：魔晶附近刷出魔物
        let pcx = (player.pos.x / CS as f32).floor() as i32;
        let pcz = (player.pos.z / CS as f32).floor() as i32;
        let mut spawns: Vec<Vec3> = Vec::new();
        for (key, chunk) in world.chunks.iter() {
            if visited.contains(key) {
                continue;
            }
            if (key.0 - pcx).abs() > 3 || (key.1 - pcz).abs() > 3 {
                continue;
            }
            visited.insert(*key);
            for c in chunk.crystals.iter().take(1) {
                if enemies.len() + spawns.len() >= 10 {
                    break;
                }
                // 魔晶在地底，魔物放到对应地表，才看得见也打得到
                let top = world.surface_y(c.0, c.2);
                let p = vec3(c.0 as f32 + 0.5, top as f32 + 1.4, c.2 as f32 + 0.5);
                if p.distance(player.pos) < 48.0 {
                    spawns.push(p);
                }
            }
        }
        for p in spawns {
            enemies.spawn(p);
        }

        if player.hp <= 0.0 {
            player.respawn();
            h.say("你被噬魔灵击倒了……已在出生点重生");
        }

        // ---------------------------------------------------------- 渲染
        clear_background(Color::new(0.52, 0.71, 0.92, 1.0));
        set_camera(&player.camera());

        world.draw(player.eye(), player.forward());

        if let Some(hit) = world.raycast(player.eye(), player.forward(), 6.0) {
            let center = vec3(
                hit.block.0 as f32 + 0.5,
                hit.block.1 as f32 + 0.5,
                hit.block.2 as f32 + 0.5,
            );
            draw_cube_wires(
                center,
                vec3(1.02, 1.02, 1.02),
                Color::new(0.05, 0.05, 0.06, 0.85),
            );
        }

        spells.draw();
        enemies.draw();

        set_default_camera();
        h.draw(&player, &spells, &enemies, fps_smooth);

        frames += 1;

        // 截图模式：可选用 --cast 演示一次施法
        if shot.is_some() && cast_demo && frames == 16 {
            let side = player.right();
            enemies.spawn(
                player.eye() + player.forward() * 15.0 - side * 4.5 - vec3(0.0, 0.6, 0.0),
            );
            let aim = (player.forward() - side * 0.05).normalize_or_zero();
            spells.try_cast(&mut player, aim, &mut world, &mut enemies);
        }

        if shot.is_some() && frames == 23 {
            let img = get_screen_data();
            img.export_png(shot.as_ref().unwrap());
            println!("已保存截图 {}", shot.as_ref().unwrap());
            std::process::exit(0);
        }

        next_frame().await;
    }
}
