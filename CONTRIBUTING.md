# 贡献指南

谢谢你愿意改这个东西。项目还很小，规则也简单。

## 环境

- Rust 1.75+，`cargo run` 就能跑。
- Windows 上用 MSVC 或 GNU 工具链都行。用 GNU 时如果遇到 `ld: cannot find -limm32`，
  说明 rustup 自带的 mingw 缺导入库，处理办法写在 `.cargo/config.toml.example` 里。
- Linux 需要 `libx11-dev libxi-dev libgl1-mesa-dev`。

## 提交之前

```bash
cargo run -- --selftest     # 49 项断言，必须全绿
cargo fmt                   # 统一格式
cargo clippy -- -D warnings # 有告警就顺手清掉
```

改了视觉相关的东西，建议重录一下演示动图，让 README 和实际效果一致：

```bash
cargo run -- --gif media/demo.gif
```

## 代码风格

- 注释和界面文案用中文，标识符用英文。
- 每个模块顶上一行 `//!` 说清它管什么。函数超过一屏就考虑拆。
- 不要为了"架构"引入框架。这个项目的价值在于短、直、能读——加抽象要能说清它在解决什么具体问题。

## 想加一个新符文

1. 在 `src/spell.rs` 的 `Rune` 枚举里加一个变体。
2. 补 `ALL`、`glyph()`、`name()`、`desc()`、`mana()`、`color()`、`is_effect()` / `is_control()` / `is_structural()`。
3. 修饰类：在 `parse()` 的修饰分支里往 `Mods` 上累加。
4. 效果类：在 `fire()` 里加分支，产出 `Projectile` 或直接改世界。
5. 控制类：进 `Ctrl::push`，要新的判断就在 `guard_holds()` 里加一种 `Guard`。
6. 在 `selftest.rs` 补一条断言（编译出几步、时刻和耗魔对不对），在 README 的符文表里补一行。

## 报问题

带上三样东西最省事：`cargo run -- --selftest` 的输出、你的系统和 Rust 版本、以及复现步骤。
画面问题尽量附一张 `--shot` 出来的截图。

## 协议

提交的代码按 [MIT](LICENSE) 授权。
