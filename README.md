# Slice

一个很小的桌面工具：**把大文件切成几份，或者把几份拼回原来的文件**。支持 Windows 和 macOS。

## 怎么用

打开 Slice，然后任选一种方式把文件给它：

- 把文件拖进窗口
- 点一下窗口中间，挑选文件
- 复制文件路径后，在窗口里按 `Ctrl+V`（Mac 是 `⌘V`）
- Windows 上还可以直接把文件拖到 `Slice.exe` 图标上

它会自己判断：普通文件就**切开**；如果是分片（`.001`、`.002`……）或清单文件（`.manifest.json`），就**拼回去**。

切出来的东西在程序旁边的 `Split` 文件夹里，拼好的文件在 `Merged` 文件夹里。
默认每份 100 MB，点左下角「分片大小」可以改。

## 第一次打开

**Windows**：双击 `Slice.exe`。如果出现蓝色的「Windows 已保护你的电脑」，点「更多信息」→「仍要运行」。
需要正常的显卡驱动（OpenGL 2.0 以上）。一般电脑都有；个别虚拟机或远程桌面里会提示「Slice 无法启动」。
请不要用「以管理员身份运行」，否则 Windows 会禁止往窗口里拖文件。

**macOS**：解压 `Slice-macos.zip` 得到 `Slice.app`。因为没有向苹果付费签名，第一次打开会被拦住：

1. 先双击一次，看到提示后关掉；
2. 打开「系统设置」→「隐私与安全性」，往下找到 Slice，点「仍要打开」。

老一点的系统可以直接右键点 `Slice.app` 选「打开」。
建议把 `Slice.app` 放在一个普通文件夹里。如果放在「应用程序」里，结果会保存到「文稿/Slice」。

## 对方没有 Slice 怎么办

分片就是把原文件按顺序切开，不用 Slice 也能还原。下面以 `video.mp4` 为例：

- **7-Zip**：右键 `video.mp4.001` → 解压。
- **Windows 命令行**（按顺序写全所有分片，用 `+` 连起来）：
  `copy /b video.mp4.001+video.mp4.002+video.mp4.003 video.mp4`
- **macOS / Linux 终端**：`cat video.mp4.0* > video.mp4`
  （超过 999 片时编号是 4 位，改用 `cat video.mp4.[0-9]* > video.mp4`）

反过来，用 7-Zip 分卷切出来的 `.001` 文件，Slice 也能拼（因为没有清单，会标明「未校验」）。

## 设置

设置页改过的内容会自动保存到程序旁边的 `config.toml`，也可以直接用记事本改这个文件，下次开始任务时生效。

## 从源码构建

需要安装 [Rust](https://rustup.rs)。

```sh
cargo test
cargo build --release          # Windows：target/release/Slice.exe
./scripts/bundle_macos.sh      # macOS：dist/Slice.app 和 dist/Slice-macos.zip
```

图标由 `scripts/make_icons.py`（需要 Pillow）生成，生成结果已经放在 `assets/` 里。

## 许可证

见 [LICENSE](LICENSE)。
