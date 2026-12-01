# RuneVox · Linux 客户端

一个 1.7 MB 的单文件游戏：体素世界，加上一门用符文拼出来的法术语言。

## 直接跑

```bash
./run.sh
```

## 装进应用菜单（不需要 sudo）

```bash
./install.sh
```

装到 `~/.local/bin/runevox`，再往 `~/.local/share/applications` 和用户图标目录各放一个文件。
之后终端敲 `runevox`，或者在应用菜单里搜 **RuneVox / 符文体素**。

卸载：

```bash
rm -f ~/.local/bin/runevox \
      ~/.local/share/applications/runevox.desktop \
      ~/.local/share/icons/hicolor/256x256/apps/runevox.png
```

## 运行要求

- x86_64 Linux，X11 或 XWayland 桌面（纯 Wayland 会话会走 XWayland，需要装 `xwayland`）
- OpenGL 3.3 以上（Mesa 软件渲染也能跑，帧率会低）
- 系统里有中文字体（找不到时界面会退化成方框，装一个 `fonts-noto-cjk` 即可）
- 没有其它运行时依赖：`ldd` 只看到 libc / libm / libgcc，X11 和 GL 都是运行时按需加载

## 操作

| 按键 | 作用 |
| --- | --- |
| W A S D | 移动 |
| 鼠标 | 视角（进游戏时窗口抓住鼠标，Alt-Tab 切走会自动放开） |
| 空格 / Ctrl | 上升 / 下降（飞行模式） |
| Shift | 冲刺 |
| F | 切换飞行 / 步行 |
| 鼠标左键 | 施法 |
| Tab | 打开 / 关闭符文编程面板 |
| ↑ ↓ | 面板里选符文 |
| 回车 | 追加到序列末尾 |
| 退格 | 撤销最后一个 |
| Delete | 清空序列 |
| Esc | 退出 |

## 建议的测试顺序

1. 直接进场，鼠标转一圈：视角应该跟手，甩到屏幕边缘也不会突然停住。
2. 按 `Tab`，组一套段结构：`环` → `启` → `分` → `火` → `追` → `冰` → `合`，
   关掉面板后按住左键：会连放三波「分裂炎爆 + 追踪霜锥」，HUD 显示 `程序 2/6 · 下一条 0.2s`。
3. 试试 `若` → `启` → `火` → `冰` → `合`：视野里没有魔物时整段跳过，还会把 23 点魔力退回来。
4. Alt-Tab 切走再切回来：鼠标应该被放开/重新抓住，不会把指针关在窗口里。

## 其它

- 没有存档，世界每次启动重新生成。
- 同目录下 `runevox --selftest` 可以跑 49 项无窗口自检。
