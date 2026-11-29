# Met en scène le bureau de la VM Windows pour les captures de la fiche App Store :
# thème sombre, fond d'écran Windows par défaut, aucune icône sur le bureau,
# barre des tâches épurée, notifications coupées, dossier de photos et notes.
# Rien de personnel : seulement des fichiers créés ici.
param([string]$Lang = 'fr')
$ErrorActionPreference = 'Continue'

$personalize = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize'
Set-ItemProperty $personalize AppsUseLightTheme 0 -Type DWord
Set-ItemProperty $personalize SystemUsesLightTheme 0 -Type DWord
Set-ItemProperty $personalize EnableTransparency 1 -Type DWord

# Fond : la fleur sombre de Windows 11, sans Windows à la une.
$spot = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\DesktopSpotlight\Settings'
if (!(Test-Path $spot)) { New-Item $spot -Force | Out-Null }
Set-ItemProperty $spot EnabledState 0 -Type DWord
Set-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Wallpapers' BackgroundType 0 -Type DWord -ErrorAction SilentlyContinue
Add-Type @"
using System.Runtime.InteropServices;
public class W { [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int SystemParametersInfo(int a, int b, string c, int d); }
"@
[W]::SystemParametersInfo(20, 0, 'C:\Windows\Web\Wallpaper\Windows\img19.jpg', 3) | Out-Null

# Bureau sans icônes ; barre des tâches : loupe seule, sans widgets ni vue des tâches.
$adv = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced'
Set-ItemProperty $adv HideIcons 1 -Type DWord
Set-ItemProperty $adv ShowTaskViewButton 0 -Type DWord
Set-ItemProperty $adv TaskbarDa 0 -Type DWord -ErrorAction SilentlyContinue
Set-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Search' SearchboxTaskbarMode 1 -Type DWord

# Ne pas déranger : aucune bulle pendant les captures.
Set-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Notifications\Settings' NOC_GLOBAL_SETTING_TOASTS_ENABLED 0 -Type DWord
Set-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\PushNotifications' ToastEnabled 0 -Type DWord

# Un album d'images (les fonds d'écran fournis avec Windows), dans Public :
# le chemin affiché par l'Explorateur ne montre pas le nom du compte.
$pics = Join-Path ([Environment]::GetFolderPath('CommonPictures')) ($(if ($Lang -eq 'fr') { "Fonds d'écran" } else { 'Wallpapers' }))
New-Item $pics -ItemType Directory -Force | Out-Null
$n = 4210
Get-ChildItem 'C:\Windows\Web\Wallpaper\Theme*\*.jpg' | ForEach-Object {
  Copy-Item $_.FullName (Join-Path $pics ("IMG_{0}.jpg" -f $n)) -Force; $n += 7
}

Stop-Process -Name explorer -Force
Start-Sleep 3
if (!(Get-Process explorer -ErrorAction SilentlyContinue)) { Start-Process explorer }
"prêt : $pics"
