//! 2D HUD：状态条、工具槽、符文序列、符文编程面板。
use macroquad::prelude::*;

use crate::entities::Enemies;
use crate::player::Player;
use crate::spell::{Rune, SpellSystem};

pub const PANEL_BG: Color = Color::new(0.045, 0.055, 0.085, 0.86);
pub const PANEL_LINE: Color = Color::new(0.55, 0.62, 0.95, 0.35);
pub const TEXT: Color = Color::new(0.90, 0.93, 1.0, 1.0);
pub const TEXT_DIM: Color = Color::new(0.62, 0.67, 0.80, 1.0);
pub const ACCENT: Color = Color::new(0.62, 0.72, 1.0, 1.0);

pub struct Hud {
    pub editing: bool,
    pub sel: usize,
    pub tool: usize,
    pub toast: String,
    pub toast_t: f32,
    pub font: Option<Font>,
    pub hint_t: f32,
}

impl Hud {
    pub fn new(font: Option<Font>) -> Hud {
        Hud {
            editing: false,
            sel: 0,
            tool: 0,
            toast: String::new(),
            toast_t: 0.0,
            font,
            hint_t: 0.0,
        }
    }

    pub fn say(&mut self, msg: impl Into<String>) {
        self.toast = msg.into();
        self.toast_t = 2.8;
    }

    pub fn tick(&mut self, dt: f32) {
        self.toast_t = (self.toast_t - dt).max(0.0);
        self.hint_t += dt;
    }

    fn text(&self, s: &str, x: f32, y: f32, size: f32, color: Color) {
        draw_text_ex(
            s,
            x,
            y,
            TextParams {
                font: self.font.as_ref(),
                font_size: size as u16,
                font_scale: 1.0,
                color,
                ..Default::default()
            },
        );
    }

    fn tw(&self, s: &str, size: f32) -> f32 {
        measure_text(s, self.font.as_ref(), size as u16, 1.0).width
    }

    /// 带投影的文字：天空、树叶这类亮背景上也能读清，又不用压一块底板
    fn text_sh(&self, s: &str, x: f32, y: f32, size: f32, color: Color) {
        self.text(s, x + 1.5, y + 1.5, size, Color::new(0.0, 0.0, 0.0, 0.6));
        self.text(s, x, y, size, color);
    }

    fn bar(&self, x: f32, y: f32, w: f32, h: f32, ratio: f32, fill: Color, label: &str) {
        draw_rectangle(x, y, w, h, Color::new(0.03, 0.04, 0.07, 0.85));
        let r = ratio.clamp(0.0, 1.0);
        draw_rectangle(x + 1.0, y + 1.0, (w - 2.0) * r, h - 2.0, fill);
        draw_rectangle_lines(x, y, w, h, 1.5, Color::new(1.0, 1.0, 1.0, 0.22));
        self.text(
            label,
            x + 8.0,
            y + h - 4.0,
            13.0,
            Color::new(1.0, 1.0, 1.0, 0.92),
        );
    }

    fn slot(&self, x: f32, y: f32, size: f32, glyph: &str, color: Color, active: bool) {
        draw_rectangle(x, y, size, size, PANEL_BG);
        let line = if active {
            color
        } else {
            Color::new(1.0, 1.0, 1.0, 0.16)
        };
        let thick = if active { 2.5 } else { 1.5 };
        draw_rectangle_lines(x, y, size, size, thick, line);
        let gw = self.tw(glyph, 26.0);
        self.text(glyph, x + (size - gw) * 0.5, y + size * 0.68, 26.0, color);
    }

    pub fn draw(&self, p: &Player, s: &SpellSystem, en: &Enemies, fps: f32) {
        let sw = screen_width();
        let sh = screen_height();

        if !self.editing {
            let cx = sw * 0.5;
            let cy = sh * 0.5;
            let c = Color::new(1.0, 1.0, 1.0, 0.75);
            draw_line(cx - 9.0, cy, cx - 3.0, cy, 2.0, c);
            draw_line(cx + 3.0, cy, cx + 9.0, cy, 2.0, c);
            draw_line(cx, cy - 9.0, cx, cy - 3.0, 2.0, c);
            draw_line(cx, cy + 3.0, cx, cy + 9.0, 2.0, c);
        }

        let info = format!(
            "RuneVox  ·  FPS {:.0}  ·  坐标 {:.0},{:.0},{:.0}  ·  区块 {},{}",
            fps,
            p.pos.x,
            p.pos.y,
            p.pos.z,
            (p.pos.x / 16.0).floor() as i32,
            (p.pos.z / 16.0).floor() as i32
        );
        let sub = format!(
            "魔物 {}  击杀 {}  ·  {}",
            en.len(),
            en.kills,
            if p.fly {
                "飞行模式"
            } else {
                "步行模式"
            }
        );
        // 天空和树叶偏亮，文字要有投影才读得清
        self.text_sh(&info, 24.0, 34.0, 17.0, TEXT_DIM);
        self.text_sh(&sub, 24.0, 58.0, 15.0, TEXT_DIM);

        let bw = 240.0;
        let by = sh - 96.0;
        self.bar(
            24.0,
            by,
            bw,
            16.0,
            p.hp / p.max_hp,
            Color::new(0.85, 0.22, 0.30, 0.95),
            &format!("生命 {:.0}/{:.0}", p.hp.max(0.0), p.max_hp),
        );
        self.bar(
            24.0,
            by + 22.0,
            bw,
            16.0,
            p.mana / p.max_mana,
            Color::new(0.30, 0.55, 0.95, 0.95),
            &format!("魔力 {:.0}/{:.0}", p.mana, p.max_mana),
        );

        // 魔晶和深度摆到右上角：跟着坐标一起看，"往下多少格、还差几块能炼"一目了然
        let depth = (p.spawn.y - p.pos.y).max(0.0) as i32;
        let gear = format!(
            "魔晶 {}  ·  炼化 {} 次  ·  伤害 ×{:.2}",
            p.crystals, p.refines, p.power
        );
        let deep = format!("深度 {} 格  ·  U 炼化 {} 块", depth, p.refine_cost());
        self.text_sh(
            &gear,
            sw - 24.0 - self.tw(&gear, 15.0),
            34.0,
            15.0,
            ACCENT,
        );
        self.text_sh(
            &deep,
            sw - 24.0 - self.tw(&deep, 14.0),
            56.0,
            14.0,
            TEXT_DIM,
        );

        let tools = ["法杖", "镐", "方块"];
        let tsize = 52.0;
        let tx0 = sw * 0.5 - (tsize * 3.0 + 16.0) * 0.5;
        for (i, name) in tools.iter().enumerate() {
            let x = tx0 + i as f32 * (tsize + 8.0);
            let y = sh - 72.0;
            draw_rectangle(x, y, tsize, tsize, PANEL_BG);
            draw_rectangle_lines(
                x,
                y,
                tsize,
                tsize,
                if self.tool == i { 2.5 } else { 1.2 },
                if self.tool == i {
                    ACCENT
                } else {
                    Color::new(1.0, 1.0, 1.0, 0.16)
                },
            );
            self.text(name, x + 6.0, y + 22.0, 15.0, TEXT);
            self.text(
                &format!("{}", i + 1),
                x + tsize - 16.0,
                y + tsize - 8.0,
                13.0,
                TEXT_DIM,
            );
        }

        let slots = s.cap;
        let ssize = 46.0;
        let sx0 = sw * 0.5 - (ssize * slots as f32 + (slots - 1) as f32 * 6.0) * 0.5;
        let sy = sh - 132.0;
        self.text(
            &format!("法术序列   耗魔 {:.0}", s.budget()),
            sx0,
            sy - 8.0,
            14.0,
            TEXT_DIM,
        );
        for i in 0..slots {
            let x = sx0 + i as f32 * (ssize + 6.0);
            match s.program.get(i) {
                Some(r) => self.slot(x, sy, ssize, r.glyph(), r.color(), true),
                None => {
                    draw_rectangle(x, sy, ssize, ssize, Color::new(0.03, 0.04, 0.06, 0.55));
                    draw_rectangle_lines(x, sy, ssize, ssize, 1.0, Color::new(1.0, 1.0, 1.0, 0.10));
                }
            }
        }

        // 程序在跑的时候，把执行到第几步、下一条还差多久摆出来
        if let Some((done, total, wait)) = s.progress() {
            let label = format!("程序 {}/{} · 下一条 {:.1}s", done, total, wait);
            let w = self.tw(&label, 13.0);
            let right = sx0 + ssize * slots as f32 + (slots - 1) as f32 * 6.0;
            self.text(&label, right - w, sy - 8.0, 13.0, ACCENT);
        }

        if s.cooldown > 0.0 {
            let w = 120.0;
            let x = sw * 0.5 - w * 0.5;
            let y = sy + ssize + 8.0;
            draw_rectangle(x, y, w, 5.0, Color::new(0.1, 0.1, 0.15, 0.8));
            draw_rectangle(
                x,
                y,
                w * (1.0 - (s.cooldown / 0.5).clamp(0.0, 1.0)),
                5.0,
                ACCENT,
            );
        }

        if self.hint_t < 22.0 && !self.editing {
            let hint = "WASD 移动 · 空格 跳跃 · 左键 使用工具 · 右键 施法 · Tab 符文编程 · F 飞行";
            let w = self.tw(hint, 16.0);
            let a = (1.0 - (self.hint_t - 16.0) / 6.0).clamp(0.0, 1.0);
            self.text_sh(
                hint,
                sw * 0.5 - w * 0.5,
                92.0,
                16.0,
                Color::new(0.88, 0.92, 1.0, a),
            );
        }

        if self.toast_t > 0.0 {
            let w = self.tw(&self.toast, 18.0);
            let a = (self.toast_t / 0.6).clamp(0.0, 1.0);
            draw_rectangle(
                sw * 0.5 - w * 0.5 - 14.0,
                110.0,
                w + 28.0,
                34.0,
                Color::new(0.04, 0.05, 0.08, 0.78 * a),
            );
            self.text(
                &self.toast,
                sw * 0.5 - w * 0.5,
                133.0,
                18.0,
                Color::new(0.95, 0.97, 1.0, a),
            );
        }

        if p.hurt_flash > 0.0 {
            draw_rectangle(
                0.0,
                0.0,
                sw,
                sh,
                Color::new(0.75, 0.05, 0.10, 0.22 * p.hurt_flash / 0.35),
            );
        }

        if self.editing {
            self.draw_editor(s, p);
        }
    }

    fn draw_editor(&self, s: &SpellSystem, p: &Player) {
        let sw = screen_width();
        let pw = 408.0;
        let px = sw - pw - 46.0;
        let py = 76.0;
        let rows = Rune::ALL.len();
        // 符文涨到 18 个以后，行距要再收一点才能一屏放下；
        // 收紧后放不下第二行说明，类型标签改为和名字同一行的窄标签
        let row_h = if rows > 16 {
            27.0
        } else if rows > 12 {
            31.0
        } else {
            34.0
        };
        let ph = 82.0 + rows as f32 * row_h + 64.0;

        draw_rectangle(px - 16.0, py - 46.0, pw + 32.0, ph, PANEL_BG);
        draw_rectangle_lines(px - 16.0, py - 46.0, pw + 32.0, ph, 1.5, PANEL_LINE);

        self.text("符文编程", px, py - 20.0, 22.0, TEXT);
        self.text(
            "上下键 选择 · 回车 追加 · 退格 撤销 · Del 清空 · Tab 关闭",
            px,
            py + 2.0,
            12.0,
            TEXT_DIM,
        );

        for (i, r) in Rune::ALL.iter().enumerate() {
            let y = py + 22.0 + i as f32 * row_h;
            let selected = i == self.sel;
            if selected {
                draw_rectangle(
                    px - 8.0,
                    y - 4.0,
                    pw + 16.0,
                    row_h - 2.0,
                    Color::new(0.20, 0.26, 0.45, 0.75),
                );
            }
            draw_rectangle(px, y, 24.0, 24.0, Color::new(0.03, 0.04, 0.07, 0.9));
            draw_rectangle_lines(px, y, 24.0, 24.0, 1.0, Color::new(1.0, 1.0, 1.0, 0.15));
            self.text(r.glyph(), px + 5.0, y + 18.0, 16.0, r.color());

            let (kind, kc) = if r.is_effect() {
                ("效果", Color::new(0.95, 0.72, 0.42, 1.0))
            } else if r.is_control() {
                ("控制", Color::new(0.50, 0.94, 0.88, 1.0))
            } else if r.is_structural() {
                ("结构", Color::new(0.90, 0.86, 0.72, 1.0))
            } else {
                ("修饰", Color::new(0.72, 0.78, 1.0, 1.0))
            };

            self.text(r.name(), px + 32.0, y + 17.0, 14.0, TEXT);
            self.text(kind, px + 72.0, y + 17.0, 11.0, kc);
            self.text(r.desc(), px + 104.0, y + 17.0, 12.0, TEXT_DIM);

            let cost = format!("{:.0}", r.mana());
            let w = self.tw(&cost, 13.0);
            self.text(&cost, px + pw - w - 4.0, y + 17.0, 13.0, ACCENT);
        }

        let fy = py + 30.0 + rows as f32 * row_h;
        self.text(
            &format!("当前序列   预算 {:.0}   （上限 {}）", s.budget(), s.cap),
            px,
            fy,
            14.0,
            TEXT_DIM,
        );
        let mut x = px;
        let y = fy + 10.0;
        for i in 0..s.cap {
            match s.program.get(i) {
                Some(r) => {
                    draw_rectangle(x, y, 26.0, 26.0, Color::new(0.03, 0.04, 0.07, 0.95));
                    draw_rectangle_lines(x, y, 26.0, 26.0, 1.2, r.color());
                    self.text(r.glyph(), x + 6.0, y + 19.0, 17.0, r.color());
                }
                None => {
                    draw_rectangle(x, y, 26.0, 26.0, Color::new(0.03, 0.04, 0.06, 0.6));
                    draw_rectangle_lines(x, y, 26.0, 26.0, 1.0, Color::new(1.0, 1.0, 1.0, 0.1));
                }
            }
            x += 30.0;
        }
        self.text(
            &format!("魔力 {:.0}/{:.0}", p.mana, p.max_mana),
            px + pw - 90.0,
            fy,
            13.0,
            TEXT_DIM,
        );
    }
}
