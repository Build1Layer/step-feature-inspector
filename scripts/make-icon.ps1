Add-Type -AssemblyName System.Drawing

$root = Split-Path -Parent $PSScriptRoot
$outDir = Join-Path $root 'assets/icons/app/windows/exports'
New-Item -ItemType Directory -Force -Path $outDir | Out-Null
$icoPath = Join-Path $outDir 'step-feature-inspector.ico'
$pngPath = Join-Path $outDir 'step-feature-inspector-256.png'

$ink = [System.Drawing.Color]::FromArgb(255, 15, 32, 54)
$paper = [System.Drawing.Color]::FromArgb(255, 255, 255, 255)
$face = [System.Drawing.Color]::FromArgb(255, 226, 238, 246)
$side = [System.Drawing.Color]::FromArgb(255, 176, 199, 216)
$edge = [System.Drawing.Color]::FromArgb(255, 15, 32, 54)
$mint = [System.Drawing.Color]::FromArgb(255, 38, 205, 150)
$peach = [System.Drawing.Color]::FromArgb(255, 255, 138, 101)

function New-Pen($color, $width) {
    return New-Object System.Drawing.Pen($color, $width)
}

function Draw-Icon([int]$size) {
    $bmp = New-Object System.Drawing.Bitmap($size, $size)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::HighQuality
    $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
    $g.Clear([System.Drawing.Color]::Transparent)
    $u = $size / 256.0

    # Rounded ink background.
    $bg = New-Object System.Drawing.Drawing2D.GraphicsPath
    $r = 52 * $u
    $bg.AddArc((0 * $u), (0 * $u), (2 * $r), (2 * $r), 180, 90)
    $bg.AddArc(((256 - 2 * $r) * $u), (0 * $u), (2 * $r), (2 * $r), 270, 90)
    $bg.AddArc(((256 - 2 * $r) * $u), ((256 - 2 * $r) * $u), (2 * $r), (2 * $r), 0, 90)
    $bg.AddArc((0 * $u), ((256 - 2 * $r) * $u), (2 * $r), (2 * $r), 90, 90)
    $bg.CloseFigure()
    $g.FillPath((New-Object System.Drawing.SolidBrush($ink)), $bg)

    # Document sheet with a folded corner.
    $doc = @(
        (New-Object System.Drawing.PointF (54 * $u), (34 * $u)),
        (New-Object System.Drawing.PointF (168 * $u), (34 * $u)),
        (New-Object System.Drawing.PointF (202 * $u), (68 * $u)),
        (New-Object System.Drawing.PointF (202 * $u), (222 * $u)),
        (New-Object System.Drawing.PointF (54 * $u), (222 * $u))
    )
    $g.FillPolygon((New-Object System.Drawing.SolidBrush($paper)), $doc)
    $g.DrawPolygon((New-Pen $edge (6 * $u)), $doc)
    $g.DrawLine((New-Pen $edge (5 * $u)), (168 * $u), (34 * $u), (168 * $u), (68 * $u))
    $g.DrawLine((New-Pen $edge (5 * $u)), (168 * $u), (68 * $u), (202 * $u), (68 * $u))

    # Isometric part: top, left and right faces.
    $top = @(
        (New-Object System.Drawing.PointF (128 * $u), (86 * $u)),
        (New-Object System.Drawing.PointF (184 * $u), (118 * $u)),
        (New-Object System.Drawing.PointF (128 * $u), (150 * $u)),
        (New-Object System.Drawing.PointF (72 * $u), (118 * $u))
    )
    $left = @(
        (New-Object System.Drawing.PointF (72 * $u), (118 * $u)),
        (New-Object System.Drawing.PointF (128 * $u), (150 * $u)),
        (New-Object System.Drawing.PointF (128 * $u), (194 * $u)),
        (New-Object System.Drawing.PointF (72 * $u), (162 * $u))
    )
    $right = @(
        (New-Object System.Drawing.PointF (184 * $u), (118 * $u)),
        (New-Object System.Drawing.PointF (128 * $u), (150 * $u)),
        (New-Object System.Drawing.PointF (128 * $u), (194 * $u)),
        (New-Object System.Drawing.PointF (184 * $u), (162 * $u))
    )
    $g.FillPolygon((New-Object System.Drawing.SolidBrush($side)), $left)
    $g.FillPolygon((New-Object System.Drawing.SolidBrush($face)), $right)
    $g.FillPolygon((New-Object System.Drawing.SolidBrush($paper)), $top)
    $line = New-Pen $edge (5 * $u)
    $g.DrawPolygon($line, $top)
    $g.DrawPolygon($line, $left)
    $g.DrawPolygon($line, $right)

    # Highlighted bore candidate on the top face.
    $holeRect = New-Object System.Drawing.RectangleF ((128 - 22) * $u), ((118 - 22) * $u), (44 * $u), (44 * $u)
    $g.FillEllipse((New-Object System.Drawing.SolidBrush($mint)), $holeRect)
    $g.DrawEllipse((New-Pen $edge (4 * $u)), $holeRect)
    $inner = New-Object System.Drawing.RectangleF ((128 - 9) * $u), ((118 - 9) * $u), (18 * $u), (18 * $u)
    $g.FillEllipse((New-Object System.Drawing.SolidBrush($ink)), $inner)

    # Highlighted boss candidate on the right face.
    $boss = New-Object System.Drawing.RectangleF (150 * $u), (156 * $u), (18 * $u), (18 * $u)
    $g.FillEllipse((New-Object System.Drawing.SolidBrush($peach)), $boss)
    $g.DrawEllipse((New-Pen $edge (3 * $u)), $boss)

    $ms = New-Object System.IO.MemoryStream
    $bmp.Save($ms, [System.Drawing.Imaging.ImageFormat]::Png)
    $png = $ms.ToArray()
    $ms.Dispose()
    $g.Dispose()
    $bmp.Dispose()
    return ,$png
}

$sizes = @(16, 24, 32, 48, 64, 128, 256)
$images = @()
foreach ($s in $sizes) { $images += ,(Draw-Icon $s) }

# Save a 256 px preview PNG.
[System.IO.File]::WriteAllBytes($pngPath, $images[$images.Count - 1])

# Build a multi-resolution ICO (PNG-compressed entries).
$stream = New-Object System.IO.MemoryStream
$writer = New-Object System.IO.BinaryWriter($stream)
$writer.Write([uint16]0)
$writer.Write([uint16]1)
$writer.Write([uint16]$sizes.Count)
$offset = 6 + 16 * $sizes.Count
for ($i = 0; $i -lt $sizes.Count; $i++) {
    $s = $sizes[$i]
    $bytes = $images[$i]
    $writer.Write([byte]$(if ($s -eq 256) { 0 } else { $s }))
    $writer.Write([byte]$(if ($s -eq 256) { 0 } else { $s }))
    $writer.Write([byte]0)
    $writer.Write([byte]0)
    $writer.Write([uint16]1)
    $writer.Write([uint16]32)
    $writer.Write([uint32]$bytes.Length)
    $writer.Write([uint32]$offset)
    $offset += $bytes.Length
}
foreach ($bytes in $images) { $writer.Write($bytes) }
$writer.Flush()
[System.IO.File]::WriteAllBytes($icoPath, $stream.ToArray())
$writer.Dispose()
$stream.Dispose()

Write-Output "ico=$icoPath"
Write-Output "png=$pngPath"
