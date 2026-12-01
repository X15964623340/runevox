//! RuneVox —— 体素世界 + 符文编程法术的冒险游戏骨架。
//!
//! 运行：cargo run
//! 自检：cargo run -- --selftest
//! 截图：cargo run -- --shot preview.png
//! 录动图：cargo run -- --gif demo.gif
mod entities;
mod hud;
#[cfg(target_os = "linux")]
mod linux_focus;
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

fn window_conf(width: i32, height: i32) -> macroquad::conf::Conf {
    let base = Conf {
        window_title: "RuneVox · 符文体素".to_owned(),
        window_width: width,
        window_height: height,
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
    let arg_value = |name: &str, default: &str| -> String {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1))
            .cloned()
            .unwrap_or_else(|| default.to_owned())
    };
    let shot = args
        .iter()
        .any(|a| a == "--shot")
        .then(|| arg_value("--shot", "shot.png"));
    let gif = args
        .iter()
        .any(|a| a == "--gif")
        .then(|| arg_value("--gif", "demo.gif"));

    // 录动图时用 960×540：一是不用缩放掉画质，二是体积小得多
    let (w, h) = if gif.is_some() {
        (960, 540)
    } else {
        (1280, 720)
    };

    macroquad::Window::from_config(window_conf(w, h), run(shot, gif));
}

async fn load_cjk_font() -> Option<Font> {
    // 先把各平台常见的中文字体列出来，找不到再问 fontconfig 要一个
    let mut candidates: Vec<String> = vec![
        "C:/Windows/Fonts/simhei.ttf".to_owned(),
        "C:/Windows/Fonts/Deng.ttf".to_owned(),
        "C:/Windows/Fonts/simkai.ttf".to_owned(),
        "C:/Windows/Fonts/msyh.ttc".to_owned(),
        "/System/Library/Fonts/PingFang.ttc".to_owned(),
        "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc".to_owned(),
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc".to_owned(),
        "/usr/share/fonts/noto-cjk/NotoSansSC-Regular.otf".to_owned(),
        "/usr/share/fonts/TTF/wqy-microhei.ttc".to_owned(),
        "/usr/share/fonts/truetype/wqy/wqy-microhei.ttc".to_owned(),
        "/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc".to_owned(),
    ];
    // 发行版把字体装在哪儿都不一定，问一下 fontconfig 最省事
    if let Ok(out) = std::process::Command::new("fc-match")
        .args(["-f", "%{file}", "sans-serif:lang=zh-cn"])
        .output()
    {
        let path = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if !path.is_empty() {
            candidates.push(path);
        }
    }
    for path in candidates {
        if let Ok(font) = load_ttf_font(&path).await {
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

/// 鼠标抓取状态：想不想抓（在玩时才抓），窗口有没有焦点。
///
/// 失焦就放开鼠标，Alt-Tab 出去时指针不会被关在窗口里；切回来再抓。
struct MouseCapture {
    want: bool,
    grabbed: bool,
    #[cfg(target_os = "linux")]
    focus: Option<linux_focus::FocusWatch>,
}

impl MouseCapture {
    fn new() -> MouseCapture {
        MouseCapture {
            want: false,
            grabbed: false,
            #[cfg(target_os = "linux")]
            focus: linux_focus::FocusWatch::new("RuneVox"),
        }
    }

    fn set_want(&mut self, want: bool) {
        self.want = want;
        self.apply();
    }

    /// 每帧调用：焦点变了就松开或抓回，返回是否切换过（切换后坐标会跳，要重新对齐）
    fn poll(&mut self) -> bool {
        let before = self.grabbed;
        self.apply();
        before != self.grabbed
    }

    fn apply(&mut self) {
        #[cfg(target_os = "linux")]
        let focused = self.focus.as_mut().map(|f| f.focused()).unwrap_or(true);
        #[cfg(not(target_os = "linux"))]
        let focused = true;

        let on = self.want && focused;
        if on == self.grabbed {
            return;
        }
        self.grabbed = on;

        #[cfg(windows)]
        show_mouse(!on);
        #[cfg(not(windows))]
        {
            set_cursor_grab(on);
            show_mouse(!on);
        }
    }
}

/// macroquad 的屏幕数据是自下而上的 RGBA8，动图编码要自上而下，
/// 顺便做一次盒式降采样：既缩小体积，也把纹理高频噪声抹平，LZW 压得更狠
fn downscale_rgba(img: &Image, target_w: usize) -> (u16, u16, Vec<u8>) {
    let sw = img.width as usize;
    let sh = img.height as usize;
    let tw = target_w.min(sw) & !1; // 偶数，NeuQuant 按 2×2 处理
    let th = (tw * sh / sw) & !1;
    let mut out = vec![0u8; tw * th * 4];
    for ty in 0..th {
        let y0 = ty * sh / th;
        let y1 = ((ty + 1) * sh / th).max(y0 + 1);
        for tx in 0..tw {
            let x0 = tx * sw / tw;
            let x1 = ((tx + 1) * sw / tw).max(x0 + 1);
            let (mut r, mut g, mut b, mut n) = (0u32, 0u32, 0u32, 0u32);
            for sy in y0..y1 {
                let row = (sh - 1 - sy) * sw; // 翻转成自上而下
                for sx in x0..x1 {
                    let si = (row + sx) * 4;
                    r += img.bytes[si] as u32;
                    g += img.bytes[si + 1] as u32;
                    b += img.bytes[si + 2] as u32;
                    n += 1;
                }
            }
            let di = (ty * tw + tx) * 4;
            out[di] = (r / n) as u8;
            out[di + 1] = (g / n) as u8;
            out[di + 2] = (b / n) as u8;
            out[di + 3] = 255;
        }
    }
    (tw as u16, th as u16, out)
}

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

async fn run(shot: Option<String>, gif: Option<String>) {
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
        player.pitch = -0.24;
    }

    let mut spells = SpellSystem::new();
    // --program "环启分火追冰合"：按符文里的字直接指定一套序列，省得每次手点
    if let Some(i) = std::env::args().position(|a| a == "--program") {
        if let Some(spec) = std::env::args().nth(i + 1) {
            let mut program: Vec<Rune> = Vec::new();
            for ch in spec.chars() {
                if let Some(r) = Rune::ALL.iter().find(|r| r.glyph().starts_with(ch)) {
                    if program.len() < spells.cap {
                        program.push(*r);
                    }
                }
            }
            spells.program = program;
        }
    }
    let mut enemies = Enemies::new();
    let mut h = Hud::new(font);
    // 出图时不要开场提示，画面干净
    if gif.is_none() && shot.is_none() {
        h.say("欢迎来到 RuneVox —— 按 Tab 编写你的法术序列");
    }
    if std::env::args().any(|a| a == "--editor") {
        h.editing = true;
    }

    let mut visited: HashSet<(i32, i32)> = HashSet::new();
    let mut prev_mouse = vec2(mouse_position().0, mouse_position().1);
    let mut action_cd = 0.0f32;
    let mut frames: u32 = 0;
    let mut fps_smooth = 60.0f32;

    // 动图录制：跳过最初几帧（区块还在生成），共 40 帧 @20fps = 2 秒
    let mut encoder: Option<gif::Encoder<std::fs::File>> = None;
    const GIF_START: u32 = 6;
    const GIF_END: u32 = 46;

    let mut capture = MouseCapture::new();
    capture.set_want(true);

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
            capture.set_want(!h.editing);
            // 放开/重新抓住鼠标的那一刻坐标会跳，先对齐到当前位置
            prev_mouse = vec2(mouse_position().0, mouse_position().1);
            #[cfg(windows)]
            {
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
                    h.say(format!("序列已满（上限 {}），先撤销一个", spells.cap));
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
            // 焦点切回/切走时抓取状态会变，坐标跟着跳，先对齐
            if capture.poll() {
                prev_mouse = vec2(mouse_position().0, mouse_position().1);
            }

            // 鼠标视角：抓着鼠标时位置是原始位移累加出来的，前后帧求差就是这次的移动量。
            // 用像素而不是 mouse_position_local：后者是 [-1,1] 的归一化坐标，喂给 look 灵敏度会低到转不动
            if capture.grabbed {
                let cur = vec2(mouse_position().0, mouse_position().1);
                let d = cur - prev_mouse;
                // 光标回中/窗口切换会产生巨大跳变，直接丢弃
                if d.length() < 90.0 && frames > 2 {
                    player.look(d.x, d.y, 0.0024);
                }
                prev_mouse = cur;
            }
            #[cfg(windows)]
            {
                warp_cursor_center();
                prev_mouse = vec2(screen_width() * 0.5, screen_height() * 0.5);
            }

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
                    } else if spells.run.is_some() {
                        h.say("法术程序还在执行，等它跑完");
                    } else if player.mana < spells.budget() {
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
                        if !ok && player.mana < spells.budget() {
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
        // 录制模式下用脚本代替键鼠：轻轻扫视 + 走两步，画面才不呆
        if gif.is_some() {
            let t = frames as f32;
            player.yaw = 0.90 + (t * 0.055).sin() * 0.06;
            player.pitch = -0.26 + (t * 0.040).sin() * 0.015;
            input.forward = frames > 18 && frames < 34;
        }

        player.update(&world, dt, &input);
        world.update(player.pos, 3, 2);
        spells.update(dt, &mut world, &mut player, &mut enemies);
        if let Some(msg) = spells.note.take() {
            h.say(msg);
        }
        enemies.update(dt, &mut player, &world);
        player.mana = (player.mana + 9.5 * dt).min(player.max_mana);

        // 新进入的区块：魔晶附近刷出魔物（出图模式只留脚本指定的那只，画面才稳定）
        let pcx = (player.pos.x / CS as f32).floor() as i32;
        let pcz = (player.pos.z / CS as f32).floor() as i32;
        let mut spawns: Vec<Vec3> = Vec::new();
        for (key, chunk) in world.chunks.iter() {
            if shot.is_some() {
                break;
            }
            if enemies.len() + spawns.len() >= 10 {
                break;
            }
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
            let target = player.eye() + player.forward() * 14.0 + side * 2.2 - vec3(0.0, 0.5, 0.0);
            enemies.spawn(target);
            let aim = (target - player.eye()).normalize_or_zero();
            spells.try_cast(&mut player, aim, &mut world, &mut enemies);
        }

        if shot.is_some() && frames == 26 {
            let img = get_screen_data();
            img.export_png(shot.as_ref().unwrap());
            println!("已保存截图 {}", shot.as_ref().unwrap());
            std::process::exit(0);
        }

        // 动图录制：第 14 帧刷一只魔物，第 16 帧开打，第 68 帧收尾
        if let Some(path) = &gif {
            if frames == 11 {
                let side = player.right();
                enemies.spawn(
                    player.eye() + player.forward() * 17.0 - side * 4.0 - vec3(0.0, 0.6, 0.0),
                );
            }
            if frames == 13 {
                let aim = (player.forward() - player.right() * 0.04).normalize_or_zero();
                spells.try_cast(&mut player, aim, &mut world, &mut enemies);
            }
            if frames >= GIF_START && frames < GIF_END {
                let img = get_screen_data();
                let (iw, ih, mut rgba) = downscale_rgba(&img, 576);
                if encoder.is_none() {
                    let file = std::fs::File::create(path).expect("无法创建动图文件");
                    encoder = Some(gif::Encoder::new(file, iw, ih, &[]).expect("无法写入动图"));
                }
                let mut frame = gif::Frame::from_rgba_speed(iw, ih, &mut rgba, 10);
                frame.delay = 5; // 单位 1/100 秒 → 20fps
                if let Some(enc) = encoder.as_mut() {
                    let _ = enc.write_frame(&frame);
                }
            }
            if frames >= GIF_END {
                drop(encoder.take());
                println!("已保存动图 {}（{} 帧）", path, GIF_END - GIF_START);
                std::process::exit(0);
            }
        }

        next_frame().await;
    }
}
