# 生成星光播放器品牌图标：512 PNG（窗口图标）与多尺寸 ICO（exe / 安装包 / 快捷方式）
# 设计：深空圆角底 + 青紫渐变四芒星（兼作播放方向）+ 三色星轨
Add-Type -AssemblyName System.Drawing

$scriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path

function Col([string]$hex, [int]$alpha = 255) {
  $c = [System.Drawing.ColorTranslator]::FromHtml($hex)
  if ($alpha -ge 255) { return $c }
  return [System.Drawing.Color]::FromArgb($alpha, $c.R, $c.G, $c.B)
}
function New-RRPath([float]$x, [float]$y, [float]$w, [float]$h, [float]$r) {
  $p = [System.Drawing.Drawing2D.GraphicsPath]::new()
  $d = [float]($r * 2)
  $p.AddArc($x, $y, $d, $d, 180, 90)
  $p.AddArc($x + $w - $d, $y, $d, $d, 270, 90)
  $p.AddArc($x + $w - $d, $y + $h - $d, $d, $d, 0, 90)
  $p.AddArc($x, $y + $h - $d, $d, $d, 90, 90)
  $p.CloseFigure()
  return $p
}
function New-StarPath([float]$cx, [float]$cy, [float]$rx, [float]$ry, [float]$inner, [float]$rotDeg) {
  $p = [System.Drawing.Drawing2D.GraphicsPath]::new()
  $ang = -90.0 + $rotDeg
  for ($i = 0; $i -lt 4; $i++) {
    $a = ($ang + $i * 90.0) * [Math]::PI / 180.0
    $b = ($ang + $i * 90.0 + 45.0) * [Math]::PI / 180.0
    $x1 = $cx + $rx * [Math]::Cos($a); $y1 = $cy + $ry * [Math]::Sin($a)
    $x2 = $cx + $inner * [Math]::Cos($b); $y2 = $cy + $inner * [Math]::Sin($b)
    # 让四个外角长短略有差异：右侧（播放指向）更长，顶部更尖
    if ($i -eq 1) { $x1 = $cx + $rx * 1.10 * [Math]::Cos($a); $y1 = $cy + $ry * 1.10 * [Math]::Sin($a) }
    if ($i -eq 3) { $x1 = $cx + $rx * 0.88 * [Math]::Cos($a); $y1 = $cy + $ry * 0.88 * [Math]::Sin($a) }
    if ($i -eq 3) { $x1 = $cx + $rx * 0.94 * [Math]::Cos($a); $y1 = $cy + $ry * 0.94 * [Math]::Sin($a) }
    if ($i -eq 0) { $p.StartFigure(); $p.AddLine($x1, $y1, $x2, $y2) } else { $p.AddLine($x1, $y1, $x2, $y2) }
  }
  $p.CloseFigure()
  return $p
}

function New-IconBitmap([int]$size) {
  $bmp = [System.Drawing.Bitmap]::new($size, $size, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
  $g = [System.Drawing.Graphics]::FromImage($bmp)
  $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
  $g.TextRenderingHint = [System.Drawing.Text.TextRenderingHint]::AntiAliasGridFit
  $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
  $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
  $g.Clear([System.Drawing.Color]::Transparent)
  $g.ScaleTransform(($size / 512.0), ($size / 512.0))

  # 圆角深空底板
  $bgPath = New-RRPath 14 14 484 484 112
  $bgRect = [System.Drawing.RectangleF]::new(14, 14, 484, 484)
  $bgBrush = [System.Drawing.Drawing2D.LinearGradientBrush]::new($bgRect, (Col '#0A1024'), (Col '#141B3A'), 58.0)
  $g.FillPath($bgBrush, $bgPath); $bgBrush.Dispose()

  $oldClip = $g.Clip
  $g.SetClip($bgPath)

  # 中心柔光
  $glowPath = [System.Drawing.Drawing2D.GraphicsPath]::new()
  $glowPath.AddEllipse(48, 40, 416, 416)
  $pgb = [System.Drawing.Drawing2D.PathGradientBrush]::new($glowPath)
  $pgb.CenterPoint = [System.Drawing.PointF]::new(256, 238)
  $pgb.CenterColor = Col '#3FB8F0' 86
  $pgb.SurroundColors = @([System.Drawing.Color]::FromArgb(0, 0x3F, 0xB8, 0xF0))
  $g.FillPath($pgb, $glowPath); $pgb.Dispose(); $glowPath.Dispose()

  $violetPath = [System.Drawing.Drawing2D.GraphicsPath]::new()
  $violetPath.AddEllipse(160, 210, 330, 300)
  $pgb2 = [System.Drawing.Drawing2D.PathGradientBrush]::new($violetPath)
  $pgb2.CenterPoint = [System.Drawing.PointF]::new(340, 372)
  $pgb2.CenterColor = Col '#8B6CFF' 58
  $pgb2.SurroundColors = @([System.Drawing.Color]::FromArgb(0, 0x8B, 0x6C, 0xFF))
  $g.FillPath($pgb2, $violetPath); $pgb2.Dispose(); $violetPath.Dispose()

  if ($size -ge 32) {
    # 星点
    $dots = @(
      @(86, 122, 3.2, 150), @(414, 96, 2.6, 120), @(446, 188, 2.0, 90),
      @(66, 330, 2.2, 80), @(402, 404, 3.0, 130), @(120, 428, 2.0, 70),
      @(334, 74, 2.2, 100), @(182, 74, 1.8, 70), @(438, 302, 1.8, 80)
    )
    foreach ($d in $dots) {
      $b = [System.Drawing.SolidBrush]::new((Col '#CFEFFF' $d[3]))
      $g.FillEllipse($b, $d[0] - $d[2], $d[1] - $d[2], $d[2] * 2, $d[2] * 2); $b.Dispose()
    }

    # 倾斜星轨：青 / 紫 / 暖金 三段弧线
    $state = $g.Save()
    $g.TranslateTransform(256, 256); $g.RotateTransform(-22.0); $g.TranslateTransform(-256, -256)
    $pen1 = [System.Drawing.Pen]::new((Col '#6FE6FF' 190), 4.2)
    $pen1.StartCap = [System.Drawing.Drawing2D.LineCap]::Round; $pen1.EndCap = [System.Drawing.Drawing2D.LineCap]::Round
    $g.DrawArc($pen1, 54, 82, 404, 348, 142, 102); $pen1.Dispose()
    $pen2 = [System.Drawing.Pen]::new((Col '#9C8CFF' 180), 4.2)
    $pen2.StartCap = [System.Drawing.Drawing2D.LineCap]::Round; $pen2.EndCap = [System.Drawing.Drawing2D.LineCap]::Round
    $g.DrawArc($pen2, 54, 82, 404, 348, 250, 92); $pen2.Dispose()
    $pen3 = [System.Drawing.Pen]::new((Col '#F4C987' 170), 3.6)
    $pen3.StartCap = [System.Drawing.Drawing2D.LineCap]::Round; $pen3.EndCap = [System.Drawing.Drawing2D.LineCap]::Round
    $g.DrawArc($pen3, 66, 94, 380, 324, 348, 54); $pen3.Dispose()
    $penRing = [System.Drawing.Pen]::new((Col '#BFE9FF' 34), 2.0)
    $g.DrawEllipse($penRing, 54, 82, 404, 348); $penRing.Dispose()
    $g.Restore($state)

    # 星轨上的亮点
    $dotA = [System.Drawing.SolidBrush]::new((Col '#E8FBFF' 220))
    $g.FillEllipse($dotA, 78, 124, 8, 8); $dotA.Dispose()
    $dotB = [System.Drawing.SolidBrush]::new((Col '#F6D9A6' 200))
    $g.FillEllipse($dotB, 388, 388, 7, 7); $dotB.Dispose()
  }

  $g.Clip = $oldClip

  # 四芒星外发光（柔影）
  $glowStar = New-StarPath 256 254 178 132 56 -12
  $ga = New-StarPath 256 262 196 150 62 -12
  $bGlow = [System.Drawing.SolidBrush]::new((Col '#46CCFF' 55))
  $g.FillPath($bGlow, $ga); $bGlow.Dispose(); $ga.Dispose(); $glowStar.Dispose()

  # 主星体：青 -> 蓝 -> 紫 渐变
  $star = New-StarPath 256 250 174 126 54 -12
  $sRect = [System.Drawing.RectangleF]::new(70, 110, 380, 300)
  $sb = [System.Drawing.Drawing2D.LinearGradientBrush]::new($sRect, (Col '#E6FCFF'), (Col '#58DBFF'), 42.0)
  $cb = [System.Drawing.Drawing2D.ColorBlend]::new(3)
  $cb.Positions = @(0.0, 0.58, 1.0)
  $cb.Colors = @((Col '#DDFBFF'), (Col '#5FDBFF'), (Col '#9A8BFF'))
  $sb.InterpolationColors = $cb
  $g.FillPath($sb, $star); $sb.Dispose()

  # 内层柔和高光
  $innerStar = New-StarPath 250 244 104 76 32 -12
  $ib = [System.Drawing.SolidBrush]::new((Col '#FFFFFF' 88))
  $g.FillPath($ib, $innerStar); $ib.Dispose(); $innerStar.Dispose()
  $star.Dispose()

  # 外描边
  $borderPen = [System.Drawing.Pen]::new((Col '#A6ECFF' 55), 2.4)
  $g.DrawPath($borderPen, $bgPath); $borderPen.Dispose()
  $bgPath.Dispose()

  $g.Dispose()
  return $bmp
}

function Get-PngBytes($bmp) {
  $ms = [System.IO.MemoryStream]::new()
  $bmp.Save($ms, [System.Drawing.Imaging.ImageFormat]::Png)
  return ,$ms.ToArray()
}

function Get-DibBytes($bmp) {
  $w = $bmp.Width; $h = $bmp.Height
  $ms = [System.IO.MemoryStream]::new(); $bw = [System.IO.BinaryWriter]::new($ms)
  $maskRow = [int]([math]::Floor(($w + 31) / 32) * 4)
  $maskSize = $maskRow * $h
  $bw.Write([uint32]40); $bw.Write([int32]$w); $bw.Write([int32]($h * 2))
  $bw.Write([uint16]1); $bw.Write([uint16]32); $bw.Write([uint32]0)
  $bw.Write([uint32]($w * $h * 4 + $maskSize))
  $bw.Write([int32]0); $bw.Write([int32]0); $bw.Write([uint32]0); $bw.Write([uint32]0)
  for ($y = $h - 1; $y -ge 0; $y--) {
    for ($x = 0; $x -lt $w; $x++) {
      $p = $bmp.GetPixel($x, $y)
      $bw.Write([byte]$p.B); $bw.Write([byte]$p.G); $bw.Write([byte]$p.R); $bw.Write([byte]$p.A)
    }
  }
  $zeros = [byte[]]::new($maskSize)
  $bw.Write($zeros)
  $bw.Flush()
  return ,$ms.ToArray()
}

$sizes = @(16, 24, 32, 48, 64, 128, 256)
$images = @()
foreach ($s in $sizes) {
  $bmp = New-IconBitmap $s
  if ($s -eq 256) { $bytes = Get-PngBytes $bmp } else { $bytes = Get-DibBytes $bmp }
  $images += [pscustomobject]@{ Size = $s; Bytes = $bytes; IsPng = ($s -eq 256) }
  if ($s -eq 256) { [System.IO.File]::WriteAllBytes((Join-Path $scriptDir 'app.png'), $bytes) }
  $bmp.Dispose()
}

# 写 ICO 容器
$icoPath = Join-Path $scriptDir 'app.ico'
$fs = [System.IO.File]::Create($icoPath); $bw = [System.IO.BinaryWriter]::new($fs)
$bw.Write([uint16]0); $bw.Write([uint16]1); $bw.Write([uint16]$images.Count)
$offset = 6 + 16 * $images.Count
foreach ($img in $images) {
  $wb = if ($img.Size -ge 256) { 0 } else { $img.Size }
  $bw.Write([byte]$wb); $bw.Write([byte]$wb); $bw.Write([byte]0); $bw.Write([byte]0)
  $bw.Write([uint16]1); $bw.Write([uint16]32)
  $bw.Write([uint32]$img.Bytes.Length); $bw.Write([uint32]$offset)
  $offset += $img.Bytes.Length
}
foreach ($img in $images) { $bw.Write([byte[]]$img.Bytes) }
$bw.Flush(); $fs.Close()

Get-ChildItem -LiteralPath $scriptDir -Filter 'app.*' | Select-Object Name,Length