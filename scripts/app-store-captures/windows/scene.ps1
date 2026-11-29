# Pose une scène sur le bureau de la VM, avant sa capture (capture-windows.sh).
#   scene.ps1 <bureau|document|dessin|notes|jeu|vide> <fr|en> [dossier de assets/]
# bureau : l'Explorateur sur un dossier de photos, les notes derrière ;
# document : les notes du Bloc-notes devant l'Explorateur ;
# dessin : Paint en plein écran avec une illustration ; notes : le Bloc-notes
# en plein écran ; jeu : SuperTuxKart en démonstration (les karts pilotés par
# l'ordinateur) ; vide : le bureau seul.
# -Box « x0,y0,x1,y1 » (parts de l'écran) : la zone gardée par capture-windows.sh,
# au-dessus du filigrane « Activer Windows » ; les fenêtres se placent dedans.
param([string]$Scene = 'bureau', [string]$Lang = 'fr', [string]$Box = '0,0,1,1', [string]$Track = 'lighthouse', [string]$Assets = '\\Mac\Home\Downloads\kybernow-captures\assets')
$ErrorActionPreference = 'Continue'
Add-Type @"
using System; using System.Runtime.InteropServices;
public class U {
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int w, int hh, uint f);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int cmd);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern int GetSystemMetrics(int i);
  [DllImport("user32.dll")] public static extern void keybd_event(byte vk, byte scan, uint flags, IntPtr extra);
}
"@
[U]::SetProcessDPIAware() | Out-Null
$sw = [U]::GetSystemMetrics(0); $sh = [U]::GetSystemMetrics(1)
$taskbar = [int]($sh * 0.034)

function Front($h) {
  # Une touche sans effet (F24) : Windows laisse alors un autre processus passer au
  # premier plan (Alt ferait apparaître les raccourcis du Bloc-notes).
  [U]::keybd_event(0x87, 0, 0, [IntPtr]::Zero); [U]::keybd_event(0x87, 0, 2, [IntPtr]::Zero)
  [U]::SetForegroundWindow($h) | Out-Null
}
function Place($h, [double]$x, [double]$y, [double]$w, [double]$hh) {
  [U]::ShowWindow($h, 9) | Out-Null
  $b = $Box -split ',' | ForEach-Object { [double]$_ }
  $bx = $sw * $b[0]; $by = $sh * $b[1]; $bw = $sw * ($b[2] - $b[0]); $bh = [Math]::Min($sh * $b[3], $sh - $taskbar) - $by
  [U]::SetWindowPos($h, [IntPtr]::Zero, [int]($bx + $bw * $x), [int]($by + $bh * $y), [int]($bw * $w), [int]($bh * $hh), 0x40) | Out-Null
}
function WaitWindow($name, $title = '') {
  for ($i = 0; $i -lt 60; $i++) {
    $p = Get-Process $name -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowHandle -ne 0 -and $_.MainWindowTitle -like "*$title*" } | Select-Object -First 1
    if ($p) { return $p.MainWindowHandle }
    Start-Sleep -Milliseconds 500
  }
  return [IntPtr]::Zero
}
function Keys($text) { try { (New-Object -ComObject WScript.Shell).SendKeys($text) } catch {} }
function Zoom($n) { # Ctrl + « + » du pavé numérique, n fois (zoom du Bloc-notes)
  for ($i = 0; $i -lt $n; $i++) {
    [U]::keybd_event(0x11, 0, 0, [IntPtr]::Zero); [U]::keybd_event(0x6B, 0, 0, [IntPtr]::Zero)
    [U]::keybd_event(0x6B, 0, 2, [IntPtr]::Zero); [U]::keybd_event(0x11, 0, 2, [IntPtr]::Zero); Start-Sleep -Milliseconds 200
  }
}

# Tout fermer : fenêtres de l'Explorateur, Bloc-notes, Paint, le jeu.
(New-Object -ComObject Shell.Application).Windows() | ForEach-Object { $_.Quit() }
Get-Process notepad, mspaint, supertuxkart -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Sleep 1

$pictures = [Environment]::GetFolderPath('MyPictures')
$docs = [Environment]::GetFolderPath('MyDocuments')
$album = Join-Path ([Environment]::GetFolderPath('CommonPictures')) ($(if ($Lang -eq 'fr') { "Fonds d'écran" } else { 'Wallpapers' }))
$notesName = $(if ($Lang -eq 'fr') { 'Week-end au lac.md' } else { 'Lake weekend.md' })
$notes = Join-Path $docs $notesName
Copy-Item (Join-Path $Assets "notes-$Lang.md") $notes -Force

function OpenNotes {
  # Le Bloc-notes rouvre ses onglets : on repart d'un Bloc-notes neuf.
  Remove-Item "$env:LOCALAPPDATA\Packages\Microsoft.WindowsNotepad_8wekyb3d8bbwe\LocalState\TabState\*" -Force -ErrorAction SilentlyContinue
  Start-Process notepad.exe -ArgumentList "`"$notes`""
  WaitWindow notepad ($notesName -replace '\.md$', '')
}
function OpenAlbum {
  Start-Process explorer.exe -ArgumentList "`"$album`""
  $h = WaitWindow explorer ($(Split-Path $album -Leaf))
  Start-Sleep 2
  Front $h; Start-Sleep 1
  Keys '^+2'   # grandes icônes
  Start-Sleep 1
  $h
}

switch ($Scene) {
  'bureau' {
    $n = OpenNotes; Place $n 0.50 0.10 0.40 0.62
    $e = OpenAlbum; Place $e 0.10 0.24 0.50 0.56; Front $e
  }
  'document' {
    $e = OpenAlbum; Place $e 0.06 0.08 0.50 0.62
    $n = OpenNotes; Place $n 0.30 0.18 0.56 0.70; Front $n
    Start-Sleep 1; Zoom 2   # zoom à 120 %
  }
  'dessin' {
    $img = Join-Path $pictures ($(if ($Lang -eq 'fr') { 'Lac au soleil couchant.png' } else { 'Lake at sunset.png' }))
    Copy-Item (Join-Path $Assets 'dessin.png') $img -Force
    Start-Process mspaint.exe -ArgumentList "`"$img`""
    $p = WaitWindow mspaint; Place $p 0 0 1 1; Front $p
  }
  'notes' {
    $n = OpenNotes; Place $n 0 0 1 1; Front $n
    Start-Sleep 1; Zoom 3
  }
  'jeu' {
    $stk = 'C:\Program Files\SuperTuxKart 1.5\supertuxkart.exe'
    # Premier lancement sans questions : pas d'Internet, un joueur « Joueur » (pas le nom du compte).
    $cfgDir = Join-Path $env:APPDATA 'supertuxkart\config-0.10'
    New-Item $cfgDir -ItemType Directory -Force | Out-Null
    $cfg = Join-Path $cfgDir 'config.xml'
    if (Test-Path $cfg) {
      # Graphismes au plus haut (textures pleines, lueurs, géométrie détaillée).
      $x = (Get-Content $cfg -Raw) -replace '<enable_internet value="\d" />', '<enable_internet value="2" />'
      $set = @{ max_texture_size = '2048'; enable_texture_compression = 'false'; hq_mipmap = 'true'; enable_glow = 'true';
                enable_bloom = 'true'; enable_light_shaft = 'true'; enable_high_definition_textures = '3'; 'geometry-level' = '0'; music_on = 'false'; sfx_on = 'false' }
      foreach ($k in $set.Keys) { $x = $x -replace "(\s$k)=`"[^`"]*`"", "`$1=`"$($set[$k])`"" }
      $x | Set-Content $cfg -Encoding UTF8
    } else {
      Set-Content $cfg "<?xml version=`"1.0`"?>`n<stkconfig version=`"8`" >`n    <enable_internet value=`"2`" />`n</stkconfig>" -Encoding UTF8
    }
    $players = Join-Path $cfgDir 'players.xml'
    if (!(Test-Path $players)) {
      Set-Content $players "<?xml version=`"1.0`"?>`n<players version=`"1`" >`n    <current player=`"Joueur`"/>`n    <player name=`"Joueur`" guest=`"false`" use-frequency=`"1`" icon-filename=`"`" remember-password=`"false`" default-kart-color=`"0`">`n    </player>`n</players>" -Encoding UTF8
    }
    # Démonstration : une course entre karts pilotés par l'ordinateur, en plein écran.
    Start-Process $stk -WorkingDirectory (Split-Path $stk) -ArgumentList '--fullscreen', "--screensize=${sw}x${sh}", '--demo-mode=1', '--demo-laps=3', '--demo-karts=8', "--demo-tracks=$Track"
    $g = WaitWindow supertuxkart; Front $g
  }
  'vide' { }
}
"scène $Scene posée ($sw x $sh)"
