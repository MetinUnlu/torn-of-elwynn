# Launch the locally built (modded) Azeroth Survivors.
# Reads the game data from ..\Data and keeps its own settings in .\benilla-config,
# separate from the original AzerothSurvivors.exe's settings.
#
# Zones that load with this Data folder: Elwynn Forest, Westfall, Duskwood,
# Gurubashi Arena, Fire Plume Ridge, Gates of Ahn'Qiraj. Others hang on the loading screen.

$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$exe  = Join-Path $here 'target\play\warcraft-survivors.exe'
if (-not (Test-Path $exe)) {
    Write-Host "Not built yet. Build it first with:  cargo build --profile play -p warcraft-survivors"
    exit 1
}
$env:WOW_DATA = (Resolve-Path (Join-Path $here '..\Data')).Path
& $exe
