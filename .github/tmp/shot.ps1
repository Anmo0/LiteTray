param($f)
Add-Type -AssemblyName System.Windows.Forms,System.Drawing
$b=[Windows.Forms.Screen]::PrimaryScreen.Bounds; $s=New-Object Drawing.Bitmap $b.Width,$b.Height; $g=[Drawing.Graphics]::FromImage($s); $g.CopyFromScreen(0,0,0,0,$s.Size); $s.Save($f,'Png')
