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
use std::time::Instant;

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

/// Xwayland 下 Mesa 默认会挑 llvmpipe 软件光栅化：光是 50 万顶点就能吃掉 20ms。
/// 机器上明明装了 NVIDIA 驱动，只是没人告诉 GLX 用哪一个，这里提前指过去。
#[cfg(target_os = "linux")]
fn prefer_hardware_gl() {
    if std::env::var_os("__GLX_VENDOR_LIBRARY_NAME").is_some() {
        return;
    }
    let driver = std::path::Path::new("/proc/driver/nvidia/version").exists();
    let glx = [
        "/usr/lib/libGLX_nvidia.so.0",
        "/usr/lib64/libGLX_nvidia.so.0",
        "/usr/lib/x86_64-linux-gnu/libGLX_nvidia.so.0",
    ]
    .iter()
    .any(|p| std::path::Path::new(p).exists());
    if driver && glx {
        std::env::set_var("__GLX_VENDOR_LIBRARY_NAME", "nvidia");
    }
}

fn main() {
    #[cfg(target_os = "linux")]
    prefer_hardware_gl();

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
    // 视距（区块环半径）：越大看得越远，顶点也越多。默认 4 = 72 格，能跑满 60 帧
    let view_ring: i32 = arg_value("--view", "4").parse().unwrap_or(4).clamp(2, 8);
    // 调试用：起手直接给几块魔晶，省得为了看炼化先挖半小时
    let give: u32 = arg_value("--give", "0").parse().unwrap_or(0);
    // 调试用：起手先炼几次，用来看高炼化下的画面和数值
    let pre_refine: u32 = arg_value("--refine", "0").parse().unwrap_or(0);

    // 录动图时用 960×540：一是不用缩放掉画质，二是体积小得多
    let (w, h) = if gif.is_some() {
        (960, 540)
    } else {
        (1280, 720)
    };

    macroquad::Window::from_config(window_conf(w, h), run(shot, gif, view_ring, give, pre_refine));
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

/// 鼠标状态：想不想接管（在玩时才接管）、窗口有没有焦点。
///
/// Linux 上不用 pointer grab —— Xwayland 下 XI2 原始位移经常压根不送来，
/// 一抓指针视角就彻底卡死。这里改成"读绝对坐标求差 + 每帧把指针拉回窗口中心"，
/// 和 Windows 的老办法一致；失焦时不拉，指针自然能出窗口。
struct MouseCapture {
    want: bool,
    active: bool,
    #[cfg(target_os = "linux")]
    focus: Option<linux_focus::FocusWatch>,
}

impl MouseCapture {
    fn new() -> MouseCapture {
        MouseCapture {
            want: false,
            active: false,
            #[cfg(target_os = "linux")]
            focus: linux_focus::FocusWatch::new("RuneVox"),
        }
    }

    fn set_want(&mut self, want: bool) {
        self.want = want;
        self.apply();
    }

    /// 每帧调用：焦点变了就接管或放开，返回是否切换过（切换后坐标会跳，要重新对齐）
    fn poll(&mut self) -> bool {
        let before = self.active;
        self.apply();
        before != self.active
    }

    /// 把指针拉回窗口中心，给下一帧留出各个方向的移动余量
    /// 这一帧指针在窗口里的真实坐标；Linux 直接问 X 服务器，比 macroquad 的坐标可靠
    fn pointer(&mut self) -> Option<(f32, f32)> {
        #[cfg(target_os = "linux")]
        if let Some(f) = self.focus.as_mut() {
            return f.pointer_pos();
        }
        None
    }

    /// 归位，并返回归位之后指针实际所在的位置，作为下一帧的基准
    fn warp_measure(&mut self) -> Option<(f32, f32)> {
        #[cfg(target_os = "linux")]
        if let Some(f) = self.focus.as_mut() {
            return f.warp_and_measure();
        }
        #[cfg(windows)]
        warp_cursor_center();
        None
    }

    fn apply(&mut self) {
        #[cfg(target_os = "linux")]
        let focused = self.focus.as_mut().map(|f| f.focused()).unwrap_or(true);
        #[cfg(not(target_os = "linux"))]
        let focused = true;

        let on = self.want && focused;
        if on == self.active {
            return;
        }
        self.active = on;

        // Linux 只藏光标，不抓指针；macOS 继续用 pointer grab + 原始位移
        #[cfg(target_os = "linux")]
        show_mouse(!on);
        #[cfg(target_os = "macos")]
        {
            set_cursor_grab(on);
            show_mouse(!on);
        }
        #[cfg(windows)]
        show_mouse(!on);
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

async fn run(
    shot: Option<String>,
    gif: Option<String>,
    view_ring: i32,
    give: u32,
    pre_refine: u32,
) {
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
    player.crystals = give;
    for _ in 0..pre_refine {
        player.refine();
    }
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

    let probe_secs: f32 = std::env::args()
        .position(|a| a == "--probe")
        .and_then(|i| std::env::args().nth(i + 1))
        .and_then(|v| v.parse().ok())
        .unwrap_or(0.0);
    let render_scale: f32 = std::env::args()
        .position(|a| a == "--scale")
        .and_then(|i| std::env::args().nth(i + 1))
        .and_then(|v| v.parse().ok())
        .map(|v: f32| v.clamp(0.3, 1.0))
        .unwrap_or(1.0);
    let mut rt: Option<RenderTarget> = None;
    let mut rt_size = (0u32, 0u32);

    // 每帧都会被覆盖，初值只是给 probe 一个起点
    #[allow(unused_assignments)]
    let mut logic_ms = 0.0f32;
    #[allow(unused_assignments)]
    let mut draw_ms = 0.0f32;
    #[allow(unused_assignments)]
    let mut hud_ms = 0.0f32;

    let mut probe_time = 0.0f32;
    let mut probe_acc = 0.0f32;
    let mut probe_frames = 0u32;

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
            // 焦点切回/切走时接管状态会变，坐标跟着跳，先对齐
            if capture.poll() {
                prev_mouse = vec2(mouse_position().0, mouse_position().1);
            }

            // 鼠标视角：读绝对坐标求差，再把指针拉回窗口中心。
            // 用像素而不是 mouse_position_local：后者是 [-1,1] 的归一化坐标，喂给 look 灵敏度会低到转不动
            if capture.active {
                let cur = capture
                    .pointer()
                    .map(|(x, y)| vec2(x, y))
                    .unwrap_or_else(|| {
                        let (x, y) = mouse_position();
                        vec2(x, y)
                    });
                let d = cur - prev_mouse;
                // 窗口切换、指针被拉回中心时会产生巨大跳变，直接丢弃
                if d.length() < 60.0 && frames > 2 {
                    player.look(d.x, d.y, 0.0024);
                }

                #[cfg(any(target_os = "linux", windows))]
                {
                    // 基准不是"理论上应该在中心的那个点"，而是归位之后读回来的真实坐标：
                    // 窗口被平铺挪动、中心缓存过期时，这样也不会每帧多算出一段假位移
                    prev_mouse = capture
                        .warp_measure()
                        .map(|(x, y)| vec2(x, y))
                        .unwrap_or_else(|| vec2(screen_width() * 0.5, screen_height() * 0.5));
                }
                #[cfg(not(any(target_os = "linux", windows)))]
                {
                    prev_mouse = cur;
                }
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

            // 炼化：把挖到的魔晶烧进法杖，换魔力上限和伤害，是"往下走"的唯一理由
            if is_key_pressed(KeyCode::U) {
                if player.refine() {
                    h.say(format!(
                        "炼化完成 ×{}：魔力上限 {:.0}，法术伤害 ×{:.2}",
                        player.refines, player.max_mana, player.power
                    ));
                } else {
                    h.say(format!(
                        "魔晶不够：这次要 {} 块，手里有 {}",
                        player.refine_cost(),
                        player.crystals
                    ));
                }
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

        let t_logic = Instant::now();
        player.update(&world, dt, &input);
        world.view_ring = view_ring;
        world.update(player.pos, 3, 2);
        spells.update(dt, &mut world, &mut player, &mut enemies);
        if let Some(msg) = spells.note.take() {
            h.say(msg);
        }
        // 世界不认识玩家：它只记账，这里把这一帧被挖走的魔晶收进背包
        if world.crystals_mined > 0 {
            let n = world.crystals_mined;
            world.crystals_mined = 0;
            player.crystals += n;
            h.say(format!("魔晶 +{}（共 {}）", n, player.crystals));
        }
        enemies.update(dt, &mut player, &world);
        logic_ms = t_logic.elapsed().as_secs_f32() * 1000.0;
        player.mana = (player.mana + 9.5 * dt).min(player.max_mana);

        // 新进入的区块：魔晶附近刷出魔物（出图模式只留脚本指定的那只，画面才稳定）
        let pcx = (player.pos.x / CS as f32).floor() as i32;
        let pcz = (player.pos.z / CS as f32).floor() as i32;
        let mut spawns: Vec<(Vec3, u32)> = Vec::new();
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
                // 埋得越深的那块魔晶，守着它的魔灵越硬：每 14 格加一层
                let tier = ((top - c.1).max(0) / 14) as u32;
                if p.distance(player.pos) < 48.0 {
                    spawns.push((p, tier));
                }
            }
        }
        for (p, tier) in spawns {
            enemies.spawn_tier(p, tier);
        }

        if player.hp <= 0.0 {
            player.respawn();
            h.say("你被噬魔灵击倒了……已在出生点重生");
        }

        // ---------------------------------------------------------- 渲染
        // 3D 场景可以按低于窗口的分辨率渲染再放大，像素少了帧率就回来了；
        // HUD 仍然按窗口分辨率画，字不会糊。
        let sky = Color::new(0.52, 0.71, 0.92, 1.0);
        let sw = screen_width();
        let sh = screen_height();
        let tw = ((sw * render_scale).round() as u32).max(1);
        let th = ((sh * render_scale).round() as u32).max(1);

        let t_draw = Instant::now();
        let draw_scene = || {
            clear_background(sky);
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
        };

        if render_scale < 0.995 {
            let size_changed = rt_size != (tw, th) || rt.is_none();
            if size_changed {
                let target = render_target_ex(
                    tw,
                    th,
                    RenderTargetParams {
                        sample_count: 1,
                        depth: true,
                    },
                );
                target.texture.set_filter(FilterMode::Linear);
                rt = Some(target);
                rt_size = (tw, th);
            }
            if let Some(target) = rt.as_ref() {
                let mut cam = player.camera();
                cam.render_target = Some(target.clone());
                set_camera(&cam);
                draw_scene();
                set_default_camera();
                draw_texture_ex(
                    &target.texture,
                    0.0,
                    0.0,
                    WHITE,
                    DrawTextureParams {
                        dest_size: Some(vec2(sw, sh)),
                        flip_y: true,
                        ..Default::default()
                    },
                );
            }
        } else {
            if std::env::var("RV_NODRAW").is_err() {
                set_camera(&player.camera());
                draw_scene();
                set_default_camera();
            }
        }
        draw_ms = t_draw.elapsed().as_secs_f32() * 1000.0;
        let t_hud = Instant::now();
        h.draw(&player, &spells, &enemies, fps_smooth);
        hud_ms = t_hud.elapsed().as_secs_f32() * 1000.0;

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

        // --probe N：每秒打一行帧率/朝向，给"手感不对"做量化排查用
        if probe_secs > 0.0 {
            probe_acc += dt;
            probe_frames += 1;
            if probe_acc >= 1.0 {
                let (mx, my) = mouse_position();
                let verts: usize = world
                    .chunks
                    .values()
                    .flat_map(|c| c.meshes.iter())
                    .map(|m| m.vertices.len())
                    .sum();
                let meshes: usize = world.chunks.values().map(|c| c.meshes.len()).sum();
                eprintln!(
                    "probe t={:>4.1}s fps={:>3} logic={:>5.1}ms draw={:>5.1}ms hud={:>5.1}ms verts={} meshes={} yaw={:>6.2} pitch={:>6.2} mouse=({:>5.0},{:>5.0}) active={}",
                    probe_time, probe_frames, logic_ms, draw_ms, hud_ms, verts, meshes, player.yaw, player.pitch, mx, my, capture.active
                );
                probe_time += probe_acc;
                probe_acc = 0.0;
                probe_frames = 0;
                if probe_time >= probe_secs {
                    std::process::exit(0);
                }
            }
        }

        next_frame().await;
    }
}
