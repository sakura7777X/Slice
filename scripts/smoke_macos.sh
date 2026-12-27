#!/bin/bash
# CI 自检：真的启动 Slice.app，让它切一个 250 MB 的文件，核对分片后截图。
set -euo pipefail
mkdir -p smoke/app
cp -R dist/Slice.app smoke/app/
src="$PWD/smoke/demo.bin"
mkfile -n 250m "$src"

smoke/app/Slice.app/Contents/MacOS/Slice "$src" &
pid=$!
sleep 12
screencapture -x smoke/macos.png || echo "截图失败"
ps -o rss= -p "$pid" | awk '{printf "内存：%.1f MB\n", $1/1024}' || echo "进程已退出"
kill "$pid" 2>/dev/null || true
ls -l smoke/app/Split/*/
test "$(ls smoke/app/Split/*/ | wc -l | tr -d ' ')" = 4
