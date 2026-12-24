# 生成星光播放器 1.3.0 中性风格品牌素材（石墨深灰 #202328 + 钢蓝灰 #9DB6CF）
# 输出：installer/assets/wizard_*.png、assets/app.png、assets/app.ico（多尺寸）
Add-Type -AssemblyName System.Drawing

$scriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$root = Split-Path -Parent (Split-Path -Parent $scriptDir)
$assetsDir = Join-Path $root 'assets'

$ink0 = '#1F2226'
$ink1 = '#25292E'
$lineDark = '#3A4048'
$white = '#F4F6F8'
$soft = '#D3D9E0'
$muted = '#9AA3AD'
$faint = '#737C87'
$accent = '#9DB6CF'
$accentHi = '#DCE6F0'
$accentLo = '#829BB5'
$paper = '#F5F6F8'
$paperLine = '#DFE3E8'
$foot = '#959DA7'

function Col([string]$hex, [int]$alpha = 255) {
  $c = [System.Drawing.ColorTranslator]::FromHtml($hex)
  if ($alpha -ge 255) { return $c }
  return [System.Drawing.Color]::FromArgb($alpha, $c.R, $c.G, $c.B)
}
function New-Path([float]$x, [float]$y, [float]$w, [float]$h, [float]$r) {
  $p = [System.Drawing.Drawing2D.GraphicsPath]::new()
  $d = [float]($r * 2)
  if ($r -le 0) { $p.AddRectangle([System.Drawing.RectangleF]::new($x, $y, $w, $h)); return $p }
  $p.AddArc($x, $y, $d, $d, 180, 90)
  $p.AddArc($x + $w - $d, $y, $d, $d, 270, 90)
  $p.AddArc($x + $w - $d, $y + $h - $d, $d, $d, 0, 90)
  $p.AddArc($x, $y + $h - $d, $d, $d, 90, 90)
  $p.CloseFigure()
  return $p
}
function Fill-RR($g, [string]$hex, [float]$x, [float]$y, [float]$w, [float]$h, [float]$r, [int]$alpha = 255) {
  $p = New-Path $x $y $w $h $r
  $b = [System.Drawing.SolidBrush]::new((Col $hex $alpha))
  $g.FillPath($b, $p); $b.Dispose(); $p.Dispose()
}
function Stroke-RR($g, [string]$hex, [float]$x, [float]$y, [float]$w, [float]$h, [float]$r, [float]$pw, [int]$alpha = 255) {
  $p = New-Path $x $y $w $h $r
  $pen = [System.Drawing.Pen]::new((Col $hex $alpha), $pw)
  $g.DrawPath($pen, $p); $pen.Dispose(); $p.Dispose()
}
function New-Star([float]$cx, [float]$cy, [float]$rx, [float]$ry, [float]$inner, [float]$rotDeg = 0) {
  $p = [System.Drawing.Drawing2D.GraphicsPath]::new()
  $ang = -90.0 + $rotDeg
  for ($i = 0; $i -lt 4; $i++) {
    $a = ($ang + $i * 90.0) * [Math]::PI / 180.0
    $b = ($ang + $i * 90.0 + 45.0) * [Math]::PI / 180.0
    $x1 = $cx + $rx * [Math]::Cos($a); $y1 = $cy + $ry * [Math]::Sin($a)
    $x2 = $cx + $inner * [Math]::Cos($b); $y2 = $cy + $inner * [Math]::Sin($b)
    if ($i -eq 0) { $p.StartFigure(); $p.AddLine($x1, $y1, $x2, $y2) } else { $p.AddLine($x1, $y1, $x2, $y2) }
  }
  $p.CloseFigure()
  return $p
}
function Font([string]$name, [float]$px, [System.Drawing.FontStyle]$style = [System.Drawing.FontStyle]::Regular) {
  return [System.Drawing.Font]::new($name, $px, $style, [System.Drawing.GraphicsUnit]::Pixel)
}
function Draw-Text($g, [string]$text, [System.Drawing.Font]$f, [string]$hex, [float]$x, [float]$y) {
  $b = [System.Drawing.SolidBrush]::new((Col $hex))
  $g.DrawString($text, $f, $b, $x, $y); $b.Dispose()
}
function New-Canvas([int]$w, [int]$h) {
  $bmp = [System.Drawing.Bitmap]::new($w, $h, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
  $g = [System.Drawing.Graphics]::FromImage($bmp)
  $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
  $g.TextRenderingHint = [System.Drawing.Text.TextRenderingHint]::AntiAliasGridFit
  $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
  $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
  return @($bmp, $g)
}

# 中性品牌标：深灰圆角底 + 钢蓝四芒星（无光晕、无星轨）
function Draw-BrandTile($g, [float]$x, [float]$y, [float]$size) {
  $r = $size * 0.24
  $tile = New-Path $x $y $size $size $r
  $rect = [System.Drawing.RectangleF]::new($x, $y, $size, $size)
  $gb = [System.Drawing.Drawing2D.LinearGradientBrush]::new($rect, (Col '#262A30'), (Col '#1D2024'), 90.0)
  $g.FillPath($gb, $tile); $gb.Dispose()
  $cx = $x + $size * 0.5; $cy = $y + $size * 0.5
  $star = New-Star $cx $cy ($size * 0.33) ($size * 0.40) ($size * 0.105)
  $sr = [System.Drawing.RectangleF]::new($x, $y, $size, $size)
  $sb = [System.Drawing.Drawing2D.LinearGradientBrush]::new($sr, (Col $accentHi), (Col $accentLo), 68.0)
  $g.FillPath($sb, $star); $sb.Dispose()
  $inner = New-Star ($cx - $size * 0.02) ($cy - $size * 0.015) ($size * 0.155) ($size * 0.19) ($size * 0.05)
  $ib = [System.Drawing.SolidBrush]::new((Col '#F4F7FA' 70))
  $g.FillPath($ib, $inner); $ib.Dispose(); $inner.Dispose(); $star.Dispose()
  Stroke-RR $g '#4B5561' ($x + 0.5) ($y + 0.5) ($size - 1) ($size - 1) $r ([Math]::Max(1.0, $size * 0.014)) 220
  $tile.Dispose()
}

function Draw-Background([int]$W, [int]$H, [string]$outPath) {
  $pair = New-Canvas $W $H
  $bmp = $pair[0]; $g = $pair[1]
  $sx = $W / 994.0; $sy = $H / 720.0
  $g.ScaleTransform($sx, $sy)
  $rectAll = [System.Drawing.RectangleF]::new(0, 0, 994, 720)
  $b = [System.Drawing.SolidBrush]::new((Col $paper))
  $g.FillRectangle($b, $rectAll); $b.Dispose()
  $b = [System.Drawing.SolidBrush]::new((Col '#FFFFFF'))
  $g.FillRectangle($b, [System.Drawing.RectangleF]::new(0, 0, 994, 88)); $b.Dispose()
  $pen = [System.Drawing.Pen]::new((Col $paperLine), 1.0)
  $g.DrawLine($pen, 0, 88, 994, 88)
  $g.DrawLine($pen, 44, 666, 950, 666)
  $pen.Dispose()
  Draw-BrandTile $g 930 30 28
  $fFoot = Font 'Microsoft YaHei' 10.5
  Draw-Text $g '© 2026 StarlightPlayer Project  ·  星光播放器安装向导' $fFoot $foot 44 678
  $fFoot.Dispose()
  $g.Dispose()
  $bmp.Save($outPath, [System.Drawing.Imaging.ImageFormat]::Png)
  $bmp.Dispose()
}

function Draw-Hero([int]$W, [int]$H, [string]$outPath) {
  $pair = New-Canvas $W $H
  $bmp = $pair[0]; $g = $pair[1]
  $g.ScaleTransform(($W / 336.0), ($H / 643.0))
  $g.Clear([System.Drawing.Color]::Transparent)

  $card = New-Path 0 0 336 643 26
  $rect = [System.Drawing.RectangleF]::new(0, 0, 336, 643)
  $grad = [System.Drawing.Drawing2D.LinearGradientBrush]::new($rect, (Col $ink0), (Col $ink1), 90.0)
  $g.FillPath($grad, $card); $grad.Dispose()
  Stroke-RR $g $lineDark 0.5 0.5 335 642 26 1.0 220

  Draw-BrandTile $g 30 34 62

  $fTitle = Font 'Microsoft YaHei' 29 ([System.Drawing.FontStyle]::Bold)
  Draw-Text $g '星光播放器' $fTitle $white 30 118
  $fTitle.Dispose()
  $fSub = Font 'Microsoft YaHei' 12
  Draw-Text $g 'STARLIGHT PLAYER  ·  安装向导' $fSub $muted 31 162
  $fSub.Dispose()

  $penLine = [System.Drawing.Pen]::new((Col $lineDark), 1.0)
  $g.DrawLine($penLine, 30, 196, 306, 196)
  $g.DrawLine($penLine, 30, 570, 306, 570)
  $penLine.Dispose()

  $fTag = Font 'Microsoft YaHei' 13.5
  Draw-Text $g '把想看的，交给星光。' $fTag $soft 30 214
  $fTag.Dispose()

  $fHead = Font 'Microsoft YaHei' 11.5 ([System.Drawing.FontStyle]::Bold)
  Draw-Text $g '安装内容' $fHead $accent 30 264
  $fHead.Dispose()

  $items = @(
    '本地视频 / 音频流畅播放',
    'libmpv 内核 · 硬件解码',
    '同目录剧集自动排队',
    '多音轨 / 字幕 / 倍速切换',
    '右键扩展 · 快捷键齐备'
  )
  $fItem = Font 'Microsoft YaHei' 12.8
  $y = 294
  foreach ($it in $items) {
    $b = [System.Drawing.SolidBrush]::new((Col $accent))
    $g.FillEllipse($b, 31, $y + 8, 5.5, 5.5); $b.Dispose()
    Draw-Text $g $it $fItem $soft 48 $y
    $y += 34
  }
  $fItem.Dispose()

  $tags = @('MP4', 'MKV', 'MP3', 'FLAC')
  $fTag2 = Font 'Segoe UI' 10.5 ([System.Drawing.FontStyle]::Bold)
  $tx = 30
  foreach ($t in $tags) {
    Fill-RR $g '#2C3138' $tx 486 54 26 8
    Stroke-RR $g '#414B56' $tx 486 54 26 8 1.0 255
    $b = [System.Drawing.SolidBrush]::new((Col '#C6D2DF'))
    $sf = [System.Drawing.StringFormat]::new()
    $sf.Alignment = [System.Drawing.StringAlignment]::Center
    $sf.LineAlignment = [System.Drawing.StringAlignment]::Center
    $g.DrawString($t, $fTag2, $b, [System.Drawing.RectangleF]::new($tx, 484, 54, 28), $sf)
    $b.Dispose(); $sf.Dispose()
    $tx += 62
  }
  $fTag2.Dispose()

  $fVer = Font 'Microsoft YaHei' 12
  Draw-Text $g 'v1.3.0  ·  Windows x64' $fVer $soft 30 588
  $fVer.Dispose()
  $fBrand = Font 'Segoe UI' 10.5
  Draw-Text $g 'StarlightPlayer Project' $fBrand $faint 30 612
  $fBrand.Dispose()

  $g.Dispose()
  $bmp.Save($outPath, [System.Drawing.Imaging.ImageFormat]::Png)
  $bmp.Dispose()
}

function Draw-SmallLogo([int]$Size, [string]$outPath) {
  $pair = New-Canvas $Size $Size
  $bmp = $pair[0]; $g = $pair[1]
  $g.ScaleTransform(($Size / 147.0), ($Size / 147.0))
  $g.Clear([System.Drawing.Color]::Transparent)
  Draw-BrandTile $g 10 10 127
  $g.Dispose()
  $bmp.Save($outPath, [System.Drawing.Imaging.ImageFormat]::Png)
  $bmp.Dispose()
}

function Draw-AppIcon([int]$Size, [string]$outPath) {
  $pair = New-Canvas $Size $Size
  $bmp = $pair[0]; $g = $pair[1]
  $g.Clear([System.Drawing.Color]::Transparent)
  Draw-BrandTile $g 12 12 ($Size - 24)
  $g.Dispose()
  $bmp.Save($outPath, [System.Drawing.Imaging.ImageFormat]::Png)
  $bmp.Dispose()
}

# 由 PNG 生成多尺寸 ICO（16..256，PNG 压缩帧）
function New-IcoFromPng([string]$pngPath, [string]$outPath) {
  $src = [System.Drawing.Image]::FromFile($pngPath)
  $sizes = @(16, 24, 32, 48, 64, 128, 256)
  $frames = @()
  foreach ($s in $sizes) {
    $bmp = [System.Drawing.Bitmap]::new($s, $s, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
    $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
    $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
    $g.Clear([System.Drawing.Color]::Transparent)
    $g.DrawImage($src, 0, 0, $s, $s)
    $g.Dispose()
    $ms = [System.IO.MemoryStream]::new()
    $bmp.Save($ms, [System.Drawing.Imaging.ImageFormat]::Png)
    $frames += ,@($s, $ms.ToArray())
    $ms.Dispose(); $bmp.Dispose()
  }
  $src.Dispose()
  $fs = [System.IO.File]::Create($outPath)
  $bw = [System.IO.BinaryWriter]::new($fs)
  $bw.Write([UInt16]0); $bw.Write([UInt16]1); $bw.Write([UInt16]$frames.Count)
  $offset = 6 + 16 * $frames.Count
  foreach ($fr in $frames) {
    $s = [int]$fr[0]; $data = [byte[]]$fr[1]
    $bw.Write([byte]$(if ($s -ge 256) { 0 } else { $s }))
    $bw.Write([byte]$(if ($s -ge 256) { 0 } else { $s }))
    $bw.Write([byte]0); $bw.Write([byte]0)
    $bw.Write([UInt16]1); $bw.Write([UInt16]32)
    $bw.Write([UInt32]$data.Length); $bw.Write([UInt32]$offset)
    $offset += $data.Length
  }
  foreach ($fr in $frames) { $bw.Write([byte[]]$fr[1]) }
  $bw.Dispose(); $fs.Dispose()
}

Draw-Background 994 720 (Join-Path $scriptDir 'wizard_back_994x720.png')
Draw-Background 796 576 (Join-Path $scriptDir 'wizard_back_796x576.png')
Draw-Background 596 432 (Join-Path $scriptDir 'wizard_back_596x432.png')
Draw-Hero 336 643 (Join-Path $scriptDir 'wizard_hero_336x643.png')
Draw-SmallLogo 147 (Join-Path $scriptDir 'wizard_small_147.png')
$appPng = Join-Path $assetsDir 'app.png'
$appIco = Join-Path $assetsDir 'app.ico'
Draw-AppIcon 512 $appPng
New-IcoFromPng $appPng $appIco

Get-ChildItem $scriptDir -Filter 'wizard_*.png' | ForEach-Object { "{0}  {1}" -f $_.Name, $_.Length }
"app.png  {0}" -f (Get-Item $appPng).Length
"app.ico  {0}" -f (Get-Item $appIco).Length