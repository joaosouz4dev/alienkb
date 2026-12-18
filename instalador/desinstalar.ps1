# Remove o alienkb: programas, atalhos e configuracao.
$ErrorActionPreference = 'SilentlyContinue'
$destino = Join-Path $env:LOCALAPPDATA 'Programs\alienkb'
Get-Process alienkb-gui | Stop-Process -Force
$area = [Environment]::GetFolderPath('Desktop')
foreach ($n in 'Iluminação Alienware.lnk', 'Acender luzes.lnk', 'Apagar luzes.lnk') { Remove-Item (Join-Path $area $n) -Force }
Remove-Item (Join-Path ([Environment]::GetFolderPath('Programs')) 'alienkb') -Recurse -Force
Remove-Item (Join-Path $env:LOCALAPPDATA 'alienkb') -Recurse -Force
Write-Host 'alienkb removido.' -ForegroundColor Green
# a propria pasta e apagada depois que este script termina
Start-Process cmd.exe -ArgumentList "/c timeout /t 2 >nul & rmdir /s /q `"$destino`"" -WindowStyle Hidden
