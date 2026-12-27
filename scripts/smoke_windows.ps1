# CI 自检：真的启动 Slice.exe，让它切一个 250 MB 的文件，核对分片后截图。
$ErrorActionPreference = 'Stop'
New-Item -ItemType Directory -Force smoke/app | Out-Null
Copy-Item target/release/Slice.exe smoke/app/
$src = Join-Path (Resolve-Path smoke) 'demo.bin'
fsutil file createnew $src 262144000 | Out-Null

$err = Join-Path (Resolve-Path smoke) 'stderr.txt'
$p = Start-Process -FilePath (Resolve-Path smoke/app/Slice.exe) -ArgumentList "`"$src`"" -RedirectStandardError $err -PassThru
Start-Sleep -Seconds 12

Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$bounds = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
$bmp = New-Object System.Drawing.Bitmap $bounds.Width, $bounds.Height
$g = [System.Drawing.Graphics]::FromImage($bmp)
$g.CopyFromScreen($bounds.Location, [System.Drawing.Point]::Empty, $bounds.Size)
$bmp.Save((Join-Path (Resolve-Path smoke) 'windows.png'))

$p.Refresh()
"进程仍在运行：$(-not $p.HasExited)"
"窗口标题：$($p.MainWindowTitle)"
Get-Content $err -Encoding utf8 -ErrorAction SilentlyContinue
if (-not $p.HasExited) { "峰值内存：{0:N1} MB" -f ($p.PeakWorkingSet64 / 1MB); Stop-Process -Id $p.Id }
# GitHub 的 Windows 构建机没有显卡，只有 OpenGL 1.1，窗口起不来。这种情况跳过自检，不算失败。
if ((Test-Path $err) -and (Select-String -Path $err -Pattern 'requires opengl' -Quiet)) {
    Remove-Item smoke/windows.png -ErrorAction SilentlyContinue
    '::notice::这台构建机没有可用的显卡驱动（OpenGL 2.0），跳过界面自检。'
    exit 0
}
$parts = Get-ChildItem smoke/app/Split -Recurse -File -ErrorAction SilentlyContinue
$parts | ForEach-Object { "{0}  {1}" -f $_.Length, $_.Name }
if (($parts | Measure-Object).Count -ne 4) { throw '没有得到 3 个分片和 1 个清单' }
