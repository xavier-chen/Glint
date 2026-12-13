$ErrorActionPreference = "Stop"
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
$area = [Windows.Forms.SystemInformation]::VirtualScreen
$image = New-Object Drawing.Bitmap($area.Width, $area.Height)
$g = [Drawing.Graphics]::FromImage($image)
$g.CopyFromScreen($area.Location, [Drawing.Point]::Empty, $area.Size)
$g.Dispose()
$form = New-Object Windows.Forms.Form
$form.FormBorderStyle = 'None'
$form.StartPosition = 'Manual'
$form.Bounds = $area
$form.TopMost = $true
$form.Cursor = [Windows.Forms.Cursors]::Cross
$form.BackgroundImage = $image
$form.KeyPreview = $true
$form.Add_KeyDown({if($_.KeyCode -eq 'Escape'){$form.Close()}})
$form.Add_MouseDown({
    if($_.Button -eq 'Right'){$form.Close(); return}
    $script:origin = $_.Location
})
$form.Add_MouseMove({
    if($script:origin){
        $script:region = [Drawing.Rectangle]::FromLTRB([Math]::Min($script:origin.X,$_.X),[Math]::Min($script:origin.Y,$_.Y),[Math]::Max($script:origin.X,$_.X),[Math]::Max($script:origin.Y,$_.Y))
        $form.Invalidate()
    }
})
$form.Add_Paint({
    if($script:region){$_.Graphics.DrawRectangle([Drawing.Pens]::DeepSkyBlue,$script:region)}
})
$form.Add_MouseUp({
    if($script:region.Width -gt 2 -and $script:region.Height -gt 2){
        $crop = $image.Clone($script:region,$image.PixelFormat)
        $crop.Save($env:GLINT_CAPTURE,[Drawing.Imaging.ImageFormat]::Png)
        $crop.Dispose()
    }
    $form.Close()
})
[void]$form.ShowDialog()
$image.Dispose()
$form.Dispose()
