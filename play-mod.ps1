# Launch the locally built (modded) Azeroth Survivors.
# Reads the game data from ..\Data and keeps its own settings in .\benilla-config,
# separate from the original AzerothSurvivors.exe's settings.
#
# Zones that load with this Data folder: Elwynn Forest, Westfall, Duskwood,
# Gurubashi Arena, Fire Plume Ridge, Gates of Ahn'Qiraj. Others hang on the loading screen.

$here  = Split-Path -Parent $MyInvocation.MyCommand.Path
$play  = Join-Path $here 'target\play\warcraft-survivors.exe'
$debug = Join-Path $here 'target\debug\warcraft-survivors.exe'
$hasPlay  = Test-Path $play
$hasDebug = Test-Path $debug

if (-not $hasPlay -and -not $hasDebug) {
    Write-Host "Not built yet. Build it first with:  cargo build -p warcraft-survivors"
    exit 1
}

if ($hasPlay -and $hasDebug) {
    if ((Get-Item $play).LastWriteTimeUtc -ge (Get-Item $debug).LastWriteTimeUtc) {
        $exe = $play; $tag = 'play'
    } else {
        $exe = $debug; $tag = 'debug'
    }
} elseif ($hasPlay) {
    $exe = $play; $tag = 'play'
} else {
    $exe = $debug; $tag = 'debug'
}

Write-Host "Launching warcraft-survivors ($tag build)..."
$env:WOW_DATA = (Resolve-Path (Join-Path $here '..\Data')).Path
& $exe
