# Local mod: the screenshot tour (VISION.md 13.6). Runs the game in auto mode as a Mage in Elwynn and
# lets it open, photograph and close every screen (town, gem shop, inventory, tree, loot labels, help,
# Collection, merchant, stash, forge, Map Device, zone maps, dev panel), then stage a fight on the
# road (monster health bars, low health, a burst of banners, a called boss and its slam).
#
# A game window opens for about four minutes; don't touch it. Your own save, settings and tips are
# not touched: the run uses a throwaway copy of benilla-config. The pictures land in a folder under
# %TEMP%\azeroth-tour, which opens when the tour ends. They show Blizzard art: keep them private.

param([int]$Seconds = 300)

$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$exe  = Join-Path $here 'target\play\warcraft-survivors.exe'
if (-not (Test-Path $exe)) {
    Write-Host "Not built yet. Build it first with:  cargo build --profile play -p warcraft-survivors"
    exit 1
}

$stamp = Get-Date -Format 'yyyyMMdd-HHmmss'
$root  = Join-Path $env:TEMP "azeroth-tour\$stamp"
$home_ = Join-Path $root 'home'
$shots = Join-Path $root 'shots'
New-Item -ItemType Directory -Force $home_, $shots | Out-Null

# A fresh character in a copy of the settings: no saves, no tips seen, no Collection.
$config = Join-Path $here 'benilla-config'
if (Test-Path $config) {
    Copy-Item -Recurse -Force (Join-Path $config '*') $home_
}
Get-ChildItem $home_ -Filter 'survivors-save-*.txt' | Remove-Item -Force
foreach ($f in 'survivors-tips.txt', 'survivors-collection.txt') {
    $p = Join-Path $home_ $f
    if (Test-Path $p) { Remove-Item -Force $p }
}
Set-Content -Path (Join-Path $home_ 'survivors-pick.txt') -Value '6 1 0 5' -Encoding ascii

$env:WOW_DATA = (Resolve-Path (Join-Path $here '..\Data')).Path
$env:BENILLA_HOME = $home_
$env:WOW_SURVIVORS_AUTO = 'Mage'
$env:WOW_SURVIVORS_MAP = 'elwynn'
$env:WOW_SURVIVORS_SHOTS = $shots
$env:WOW_SURVIVORS_TOUR = '1'

$out = Join-Path $root 'game.log'
$err = Join-Path $root 'game.err.log'
Write-Host "Tour running (up to $Seconds s). Pictures: $shots"
$game = Start-Process -FilePath $exe -WorkingDirectory $here -PassThru `
    -RedirectStandardOutput $out -RedirectStandardError $err

$deadline = (Get-Date).AddSeconds($Seconds)
$done = $false
while (-not $game.HasExited -and (Get-Date) -lt $deadline) {
    Start-Sleep -Seconds 2
    $text = (Get-Content $out, $err -Raw -ErrorAction SilentlyContinue) -join "`n"
    if ($text -match 'tour done') { $done = $true; Start-Sleep -Seconds 3; break }
}
if (-not $game.HasExited) { Stop-Process -Id $game.Id -Force }

$text = (Get-Content $out, $err -ErrorAction SilentlyContinue) -replace '\x1b\[[0-9;]*m', ''
$text | Select-String -Pattern 'survivors auto: tour|panic' | ForEach-Object { $_.Line }
if ($done) { Write-Host "Tour finished." } else { Write-Host "Tour stopped before the end (time limit or crash)." }
Write-Host "$((Get-ChildItem $shots -Filter *.png | Where-Object { $_.Name -notlike 'shot-*' }).Count) screen pictures in $shots"
Invoke-Item $shots
