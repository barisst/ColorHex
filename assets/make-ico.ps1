# logo.svg tasarımını GDI+ ile çizip çok boyutlu assets\icon.ico üretir.
Add-Type -AssemblyName System.Drawing
$sizes = 16, 24, 32, 48, 64, 128, 256
$cols = '#FF5A5F','#FF9F1C','#FFD23F','#C04CFD','#3DA5FF','#7BD389','#5E60CE','#00B4D8','#2EC4B6'
$pngs = foreach ($s in $sizes) {
  $bmp = New-Object System.Drawing.Bitmap $s, $s
  $g = [System.Drawing.Graphics]::FromImage($bmp)
  $g.SmoothingMode = 'AntiAlias'; $g.PixelOffsetMode = 'HighQuality'
  $g.ScaleTransform($s / 256, $s / 256)
  $c = { param($h) [System.Drawing.ColorTranslator]::FromHtml($h) }
  $p = New-Object System.Drawing.Drawing2D.GraphicsPath
  $r = 56; $p.AddArc(0,0,2*$r,2*$r,180,90); $p.AddArc(256-2*$r,0,2*$r,2*$r,270,90)
  $p.AddArc(256-2*$r,256-2*$r,2*$r,2*$r,0,90); $p.AddArc(0,256-2*$r,2*$r,2*$r,90,90); $p.CloseFigure()
  $g.FillPath((New-Object System.Drawing.SolidBrush (& $c '#1E1E20')), $p)
  $pen = New-Object System.Drawing.Pen (& $c '#F2F2F2'), 24; $pen.StartCap = 'Round'; $pen.EndCap = 'Round'
  $g.DrawLine($pen, 166, 166, 212, 212)
  $lens = New-Object System.Drawing.Drawing2D.GraphicsPath; $lens.AddEllipse(40, 40, 144, 144)
  $g.SetClip($lens)
  for ($i = 0; $i -lt 9; $i++) {
    $g.FillRectangle((New-Object System.Drawing.SolidBrush (& $c $cols[$i])), 40 + 48 * ($i % 3), 40 + 48 * [math]::Floor($i / 3), 48, 48)
  }
  $g.ResetClip()
  $g.DrawRectangle((New-Object System.Drawing.Pen ([System.Drawing.Color]::White), 6), 88, 88, 48, 48)
  $g.DrawEllipse((New-Object System.Drawing.Pen (& $c '#F2F2F2'), 10), 40, 40, 144, 144)
  $g.Dispose()
  $ms = New-Object System.IO.MemoryStream; $bmp.Save($ms, [System.Drawing.Imaging.ImageFormat]::Png)
  if ($s -eq 256) { $bmp.Save("$PSScriptRoot\logo.png") }
  ,$ms.ToArray()
}
$out = New-Object System.IO.MemoryStream; $w = New-Object System.IO.BinaryWriter $out
$w.Write([uint16]0); $w.Write([uint16]1); $w.Write([uint16]$sizes.Count)
$off = 6 + 16 * $sizes.Count
for ($i = 0; $i -lt $sizes.Count; $i++) {
  $s = $sizes[$i]; $b = if ($s -ge 256) { 0 } else { $s }
  $w.Write([byte]$b); $w.Write([byte]$b); $w.Write([byte]0); $w.Write([byte]0)
  $w.Write([uint16]1); $w.Write([uint16]32); $w.Write([uint32]$pngs[$i].Length); $w.Write([uint32]$off)
  $off += $pngs[$i].Length
}
foreach ($d in $pngs) { $w.Write($d) }
[System.IO.File]::WriteAllBytes("$PSScriptRoot\icon.ico", $out.ToArray())
