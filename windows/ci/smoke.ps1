# Drives the real island on a Windows machine (GitHub Actions): commands, hover, drag, the magnet, quit.
# Fails on the first thing that doesn't work. Small pictures of the island go to the log as notices.
param([string]$Exe)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing.Common, System.Drawing.Primitives
$refs = @([System.Drawing.Bitmap].Assembly.Location, [System.Drawing.Size].Assembly.Location, [System.ComponentModel.Component].Assembly.Location)
Add-Type -ReferencedAssemblies $refs -TypeDefinition @'
using System; using System.Runtime.InteropServices; using System.Drawing; using System.Drawing.Imaging;
public static class W {
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
    [DllImport("user32.dll")] public static extern IntPtr FindWindow(string c, string t);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
    [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, uint d, IntPtr e);
    [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
    public static RECT Rect() { RECT r; GetWindowRect(FindWindow("AtollIsland", null), out r); return r; }
    public static void Down() { mouse_event(2, 0, 0, 0, IntPtr.Zero); }
    public static void Up() { mouse_event(4, 0, 0, 0, IntPtr.Zero); }
    public static string Shot(int x, int y, int w, int h) {
        using (var b = new Bitmap(w, h)) { using (var g = Graphics.FromImage(b)) g.CopyFromScreen(x, y, 0, 0, b.Size);
            using (var m = new System.IO.MemoryStream()) { b.Save(m, ImageFormat.Png); return Convert.ToBase64String(m.ToArray()); } }
    }
}
'@
[W]::SetProcessDPIAware() | Out-Null
$skill = Join-Path $env:RUNNER_TEMP 'skill'
Copy-Item -Recurse -Force (Join-Path $PSScriptRoot '..\..\skill') $skill
New-Item -ItemType Directory -Force (Join-Path $skill 'bin') | Out-Null
Copy-Item $Exe (Join-Path $skill 'bin\atoll-island.exe')
$atoll = Join-Path $skill 'scripts\atoll.py'
$run = Join-Path $env:LOCALAPPDATA 'atoll\run'
$settings = Join-Path $env:APPDATA 'atoll\atoll.json'
function Check($ok, $what) { if (-not $ok) { throw "FAILED: $what" } ; Write-Host "ok: $what" }
function Shot($name) {
    $r = [W]::Rect(); $x = [Math]::Max(0, [int](($r.L + $r.R) / 2) - 300)
    Write-Host "::notice title=shot $name::$([W]::Shot($x, [Math]::Max(0, $r.T - 4), 600, [Math]::Min(330, $r.B - $r.T + 8)))"
}
function Center { $r = [W]::Rect(); return @([int](($r.L + $r.R) / 2), [int](($r.T + $r.B) / 2)) }
function Drag($fromX, $fromY, $toX, $toY) {
    [W]::SetCursorPos($fromX, $fromY) | Out-Null; Start-Sleep -Milliseconds 300; [W]::Down()
    for ($i = 1; $i -le 30; $i++) {
        [W]::SetCursorPos([int]($fromX + ($toX - $fromX) * $i / 30), [int]($fromY + ($toY - $fromY) * $i / 30)) | Out-Null
        Start-Sleep -Milliseconds 15
    }
    Start-Sleep -Milliseconds 200; [W]::Up(); Start-Sleep -Milliseconds 900
}

# 1. Started by the first command, as Claude would.
python $atoll set copy --title 'Copying your photos' --percent 42 --eta 900 --detail '790 of 1,870 files' --show transfer --data '{"from":"Laptop","to":"PHOTOS"}'
Start-Sleep 4
$status = Get-Content (Join-Path $run '.island-status') | ConvertFrom-Json
Check ($status.island -eq 'windows' -and $status.components.Count -ge 15) "the island started and loaded $($status.components.Count) components"
Check (@($status.errors.PSObject.Properties).Count -eq 0) 'no component failed'
$home0 = [W]::Rect()
Check ($home0.T -ge -40 -and $home0.T -lt 40) "it sits near the top of the screen (window top $($home0.T))"
Shot 'running'

# 2. Commands that wait for the island's answer.
$loaded = python $atoll reload
Check ($LASTEXITCODE -eq 0 -and "$loaded" -match 'bar') 'reload answers with the components'
python $atoll play confetti; Check ($LASTEXITCODE -eq 0) 'play confetti'

# 3. Hovering opens the card.
$c = Center; [W]::SetCursorPos($c[0], $c[1]) | Out-Null; Start-Sleep -Milliseconds 1800
$open = [W]::Rect()
Check (($open.B - $open.T) -gt ($home0.B - $home0.T) + 40) "hover opens the card ($($home0.B - $home0.T) -> $($open.B - $open.T) px high)"
Shot 'card'
[W]::SetCursorPos(5, 700) | Out-Null; Start-Sleep -Milliseconds 1500

# 4. Drag it away: it follows and remembers.
$c = Center
Drag $c[0] ($home0.T + 30) ($c[0] - 320) ($home0.T + 330)
$moved = [W]::Rect()
Check ([Math]::Abs((($moved.L + $moved.R) / 2) - ($c[0] - 320)) -lt 12 -and $moved.T -gt 250) "drag moves it (top $($moved.T))"
Check ((Get-Content $settings -Raw) -match 'float_at') 'the new place is saved'
Shot 'moved'

# 5. Back near home: the magnet takes it the rest of the way.
$m = Center
Drag $m[0] ($moved.T + 30) ($c[0] + 14) ($home0.T + 30 + 10)
$back = [W]::Rect()
Check ([Math]::Abs((($back.L + $back.R) / 2) - (($home0.L + $home0.R) / 2)) -le 2 -and [Math]::Abs($back.T - $home0.T) -le 2) "the magnet snaps it home (top $($back.T), was $($home0.T))"
Check (-not ((Get-Content $settings -Raw) -match 'float_at')) 'home is saved as home'

# 6. Asking the user, and ending.
$job = Start-Job { param($a) python $a ask swap --title 'Photos copied' --detail "1. Unplug PHOTOS.`n2. Plug in the other drive." --button "done=I've done it" --timeout 60 } -ArgumentList $atoll
Start-Sleep 3; Shot 'ask'
python $atoll clear swap
$answer = Receive-Job $job -Wait
Check ("$answer" -match 'cleared') "ask ends when its task is cleared ($answer)"
python $atoll done copy --detail '1,870 photos copied'
Start-Sleep 2; Shot 'done'

# 7. Quits when asked, and the installer's --quit works.
& (Join-Path $skill 'bin\atoll-island.exe') --quit
Start-Sleep 3
Check (-not (Get-Process atoll-island -ErrorAction SilentlyContinue)) 'it quits'
Write-Host 'All checks passed.'
