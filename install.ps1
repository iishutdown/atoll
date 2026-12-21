# Installs Atoll on Windows for this user: the island (atoll-island.exe), the skill for Claude Code, and a short
# rule that makes Claude Code use it by default in every conversation.
# Run it again to update:  powershell -ExecutionPolicy Bypass -File install.ps1   (add -NoRule to leave the rule out)
param([switch]$NoRule)
$ErrorActionPreference = 'Stop'
$here  = $PSScriptRoot
$rule  = Join-Path $env:USERPROFILE '.claude\rules\atoll.md'
$skill = Join-Path $env:USERPROFILE '.claude\skills\atoll'
$exe   = Join-Path $skill 'bin\atoll-island.exe'

# Python runs the commands Claude uses (scripts/atoll.py) and notices what Claude Code is doing.
$python = $null
foreach ($p in @('py', 'python', 'python3')) {
    $cmd = Get-Command $p -ErrorAction SilentlyContinue
    if ($cmd -and $cmd.Source -notlike '*WindowsApps*') { $python = $cmd.Source; break }
}
if (-not $python) { Write-Warning 'Atoll needs Python 3 for its commands. Install it with: winget install Python.Python.3.12' }

# Stop the island that runs now, so that its file can be replaced.
if (Test-Path $exe) { & $exe --quit; Start-Sleep -Milliseconds 1500 }
Get-Process atoll-island -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue

New-Item -ItemType Directory -Force -Path (Join-Path $skill 'bin') | Out-Null
Copy-Item -Recurse -Force (Join-Path $here 'skill\*') $skill

# The island: already in the release download, else built here when Rust is installed, else from the latest release.
$built = Join-Path $here 'windows\target\release\atoll-island.exe'
if (Test-Path (Join-Path $here 'skill\bin\atoll-island.exe')) {
    # the release zip carries it, and it was copied with the skill above
} else {
    if (Get-Command cargo -ErrorAction SilentlyContinue) {
        Push-Location (Join-Path $here 'windows'); cargo build --release; Pop-Location
    }
    if (Test-Path $built) {
        Copy-Item -Force $built $exe
    } else {
        $url = 'https://github.com/iishutdown/atoll/releases/latest/download/atoll-island.exe'
        Write-Host "Downloading the island from $url"
        Invoke-WebRequest -UseBasicParsing -Uri $url -OutFile $exe
    }
}

# The rule for Claude Code, the same file as on Linux.
if ($NoRule) { Remove-Item -Force -ErrorAction SilentlyContinue $rule }
else {
    New-Item -ItemType Directory -Force -Path (Split-Path $rule) | Out-Null
    Copy-Item -Force (Join-Path $here 'rule.md') $rule
    Write-Host "Claude Code will use Atoll by default in new conversations: $rule"
}

# Starts with Windows, and now.
Set-ItemProperty -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' -Name 'Atoll' -Value "`"$exe`""
Start-Process $exe
Write-Host 'Done. Atoll is at the top of your screen. Try:'
Write-Host "  py -3 `"$skill\scripts\demo.py`""
