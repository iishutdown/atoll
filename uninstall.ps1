# Removes Atoll from Windows: the island, its start with Windows, the skill and its settings.
$skill = Join-Path $env:USERPROFILE '.claude\skills\atoll'
$exe   = Join-Path $skill 'bin\atoll-island.exe'
if (Test-Path $exe) { & $exe --quit; Start-Sleep -Milliseconds 1500 }
Get-Process atoll-island -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Remove-ItemProperty -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' -Name 'Atoll' -ErrorAction SilentlyContinue
foreach ($d in @($skill, (Join-Path $env:LOCALAPPDATA 'atoll'), (Join-Path $env:APPDATA 'atoll'))) {
    if (Test-Path $d) { Remove-Item -Recurse -Force $d }
}
Write-Host 'Atoll is removed.'
