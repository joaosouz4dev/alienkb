# Instalador do alienkb: copia os programas para a pasta do usuario e cria os atalhos.
# Nao precisa de administrador.
$ErrorActionPreference = 'Stop'
$origem = $PSScriptRoot
$destino = Join-Path $env:LOCALAPPDATA 'Programs\alienkb'

Get-Process alienkb-gui -ErrorAction SilentlyContinue | Stop-Process -Force
New-Item -ItemType Directory -Force $destino | Out-Null
foreach ($f in 'alienkb.exe', 'alienkb-gui.exe', 'desinstalar.ps1', 'desinstalar.cmd', 'README.md', 'LICENSE') {
    $p = Join-Path $origem $f
    if (Test-Path $p) { Copy-Item $p $destino -Force }
}

$gui = Join-Path $destino 'alienkb-gui.exe'
$cli = Join-Path $destino 'alienkb.exe'
$ws = New-Object -ComObject WScript.Shell
function Novo-Atalho($arquivo, $alvo, $argumentos, $icone, $descricao, $janela) {
    $l = $ws.CreateShortcut($arquivo)
    $l.TargetPath = $alvo
    $l.Arguments = $argumentos
    $l.WorkingDirectory = $destino
    $l.IconLocation = $icone
    $l.Description = $descricao
    $l.WindowStyle = $janela
    $l.Save()
}

$area = [Environment]::GetFolderPath('Desktop')
$menu = Join-Path ([Environment]::GetFolderPath('Programs')) 'alienkb'
New-Item -ItemType Directory -Force $menu | Out-Null
$lampada = "$env:SystemRoot\System32\shell32.dll,43"

Novo-Atalho (Join-Path $menu 'Iluminação Alienware.lnk') $gui '' $lampada 'Controle de iluminação (alienkb)' 1
Novo-Atalho (Join-Path $menu 'Acender luzes.lnk') $cli 'acender' "$env:SystemRoot\System32\shell32.dll,43" 'Acende todas as luzes' 7
Novo-Atalho (Join-Path $menu 'Apagar luzes.lnk') $cli 'apagar' "$env:SystemRoot\System32\shell32.dll,27" 'Apaga todas as luzes' 7
Novo-Atalho (Join-Path $menu 'Desinstalar alienkb.lnk') (Join-Path $destino 'desinstalar.cmd') '' "$env:SystemRoot\System32\shell32.dll,31" 'Remove o alienkb' 1
Novo-Atalho (Join-Path $area 'Iluminação Alienware.lnk') $gui '' $lampada 'Controle de iluminação (alienkb)' 1
Novo-Atalho (Join-Path $area 'Acender luzes.lnk') $cli 'acender' "$env:SystemRoot\System32\shell32.dll,43" 'Acende todas as luzes' 7
Novo-Atalho (Join-Path $area 'Apagar luzes.lnk') $cli 'apagar' "$env:SystemRoot\System32\shell32.dll,27" 'Apaga todas as luzes' 7

Write-Host ''
Write-Host "alienkb instalado em $destino" -ForegroundColor Green
Write-Host 'Atalhos criados na area de trabalho e no menu Iniciar (pasta alienkb).'
Write-Host ''
if (-not $env:ALIENKB_SEM_ABRIR) { Start-Process $gui }
