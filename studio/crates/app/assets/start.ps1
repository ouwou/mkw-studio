# Starts the mod in Dolphin. Where the game and Dolphin are is asked once and kept in places.txt.
$ErrorActionPreference = 'Stop'
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$top = Split-Path -Parent $here
Add-Type -AssemblyName System.Windows.Forms
function Ask($title, $filter) {
    $d = New-Object System.Windows.Forms.OpenFileDialog
    $d.Title = $title; $d.Filter = $filter
    if ($d.ShowDialog() -ne 'OK') { exit 0 }
    $d.FileName
}
$keep = Join-Path $here 'places.txt'
$game = ''; $dolphin = ''
if (Test-Path -LiteralPath $keep) { $l = @(Get-Content -LiteralPath $keep -Encoding UTF8); $game = $l[0]; $dolphin = $l[1] }
if (-not $game -or -not (Test-Path -LiteralPath $game)) {
    $near = Get-ChildItem -LiteralPath $top -File | Where-Object { '.iso', '.wbfs', '.rvz', '.wia', '.ciso', '.gcz' -contains $_.Extension } | Select-Object -First 1
    if ($near) { $game = $near.FullName } else { $game = Ask 'Where is your Mario Kart Wii?' 'Mario Kart Wii|*.iso;*.wbfs;*.rvz;*.wia;*.ciso;*.gcz;main.dol' }
}
if (-not $dolphin -or -not (Test-Path -LiteralPath $dolphin)) { $dolphin = Ask 'Where is Dolphin.exe?' 'Dolphin|Dolphin.exe' }
Set-Content -LiteralPath $keep -Value @($game, $dolphin) -Encoding UTF8
function Slash($p) { $p.Replace('\', '/') }
$mod = @{
    type = 'dolphin-game-mod-descriptor'; version = 1; 'display-name' = '%NAME%'; 'base-file' = (Slash $game)
    riivolution = @{ patches = @(@{ xml = (Slash (Join-Path $here 'mod.xml')); root = (Slash $here); options = @(@{ 'section-name' = 'MKW Studio'; 'option-name' = '%OPTION%'; choice = 1 }) }) }
}
$file = Join-Path $top '%NAME%.json'.Replace(':', '').Replace('?', '').Replace('*', '').Replace('/', '').Replace('\', '').Replace('"', '').Replace('<', '').Replace('>', '').Replace('|', '')
[IO.File]::WriteAllText($file, ($mod | ConvertTo-Json -Depth 8), (New-Object Text.UTF8Encoding $false))
Start-Process -FilePath $dolphin -ArgumentList @('-e', ('"' + $file + '"'))
