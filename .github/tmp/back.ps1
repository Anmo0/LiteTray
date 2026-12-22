param($img)
Add-Type -AssemblyName System.Windows.Forms,System.Drawing
$f=New-Object Windows.Forms.Form; $f.FormBorderStyle='None'; $f.StartPosition='Manual'; $f.Bounds=[Windows.Forms.Screen]::PrimaryScreen.WorkingArea
$f.BackgroundImage=[Drawing.Image]::FromFile($img); $f.BackgroundImageLayout='Stretch'; $f.ShowInTaskbar=$false; [Windows.Forms.Application]::Run($f)
