# 一键生成占位图标到 src-tauri/icons/。
#
# 流程：
#   1. 用 .NET System.Drawing 画一张 1024x1024 蓝色圆形 PNG (字母 B) 作为源图
#   2. 调用 `pnpm tauri icon` 把源图打成 Tauri 需要的全套 (含正式 ICO)
#
# 必须在仓库根目录有效（脚本自己处理 cwd）。

$ErrorActionPreference = 'Stop'

$Root      = Resolve-Path "$PSScriptRoot\.."
$IconsDir  = Join-Path $Root 'src-tauri\icons'
$SourcePng = Join-Path $Root 'scripts\.icon-source.png'

Add-Type -AssemblyName System.Drawing
New-Item -ItemType Directory -Force -Path $IconsDir       | Out-Null
New-Item -ItemType Directory -Force -Path (Split-Path $SourcePng) | Out-Null

# --- 1. 生成 1024x1024 源 PNG ---
$Size = 1024
$bmp = New-Object System.Drawing.Bitmap $Size, $Size
$g   = [System.Drawing.Graphics]::FromImage($bmp)
$g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
$g.Clear([System.Drawing.Color]::Transparent)

$brush = New-Object System.Drawing.SolidBrush ([System.Drawing.Color]::FromArgb(255, 79, 140, 255))
$g.FillEllipse($brush, 0, 0, $Size, $Size)

$font = New-Object System.Drawing.Font('Segoe UI', [int]($Size * 0.55), [System.Drawing.FontStyle]::Bold)
$sf   = New-Object System.Drawing.StringFormat
$sf.Alignment     = [System.Drawing.StringAlignment]::Center
$sf.LineAlignment = [System.Drawing.StringAlignment]::Center
$rect = New-Object System.Drawing.RectangleF 0, 0, $Size, $Size
$g.DrawString('B', $font, [System.Drawing.Brushes]::White, $rect, $sf)

$bmp.Save($SourcePng, [System.Drawing.Imaging.ImageFormat]::Png)
$g.Dispose(); $bmp.Dispose()
Write-Host "源图已写入: $SourcePng"

# --- 2. 调 Tauri CLI 生成完整图标集 (含正式 .ico) ---
Push-Location $Root
try {
  & pnpm tauri icon $SourcePng
  if ($LASTEXITCODE -ne 0) {
    throw "pnpm tauri icon 退出码 $LASTEXITCODE"
  }
} finally {
  Pop-Location
}

Write-Host "完成。可执行 pnpm tauri dev"
