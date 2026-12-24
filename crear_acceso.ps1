$base = $PSScriptRoot
$shell = New-Object -ComObject WScript.Shell
$destinos = @([Environment]::GetFolderPath('Desktop'), [Environment]::GetFolderPath('Programs'))
foreach ($d in $destinos) {
  Remove-Item (Join-Path $d 'Weddell Voz.lnk') -ErrorAction SilentlyContinue
  $s = $shell.CreateShortcut((Join-Path $d 'Weddell Studio.lnk'))
  $s.TargetPath = Join-Path $base '.venv\Scripts\pythonw.exe'
  $s.Arguments = '"' + (Join-Path $base 'WeddellStudio.pyw') + '"'
  $s.WorkingDirectory = $base
  $s.IconLocation = (Join-Path $base 'weddell-studio.ico') + ',0'
  $s.Description = 'Weddell Studio'
  $s.Save()
}
