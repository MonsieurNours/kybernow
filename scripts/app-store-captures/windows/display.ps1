# Définition de l'écran de la VM : display.ps1 (liste) | display.ps1 2868 1320 (change)
param([int]$Width = 0, [int]$Height = 0)
Add-Type @"
using System; using System.Runtime.InteropServices;
public class D {
 [StructLayout(LayoutKind.Sequential, CharSet=CharSet.Unicode)] public struct DEVMODE {
  [MarshalAs(UnmanagedType.ByValTStr, SizeConst=32)] public string dmDeviceName; public short dmSpecVersion; public short dmDriverVersion; public short dmSize; public short dmDriverExtra; public int dmFields; public int dmPositionX; public int dmPositionY; public int dmDisplayOrientation; public int dmDisplayFixedOutput; public short dmColor; public short dmDuplex; public short dmYResolution; public short dmTTOption; public short dmCollate;
  [MarshalAs(UnmanagedType.ByValTStr, SizeConst=32)] public string dmFormName; public short dmLogPixels; public int dmBitsPerPel; public int dmPelsWidth; public int dmPelsHeight; public int dmDisplayFlags; public int dmDisplayFrequency; public int dmICMMethod; public int dmICMIntent; public int dmMediaType; public int dmDitherType; public int dmReserved1; public int dmReserved2; public int dmPanningWidth; public int dmPanningHeight; }
 [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern bool EnumDisplaySettingsW(string dev, int mode, ref DEVMODE dm);
 [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int ChangeDisplaySettingsExW(string dev, ref DEVMODE dm, IntPtr hwnd, int flags, IntPtr p);
 [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
}
"@
[D]::SetProcessDPIAware() | Out-Null
$dev = '\\.\DISPLAY1'
$dm = New-Object D+DEVMODE; $dm.dmSize = [System.Runtime.InteropServices.Marshal]::SizeOf([type][D+DEVMODE])
if ($Width -eq 0) {
  $i = 0; $set = @{}
  while ([D]::EnumDisplaySettingsW($dev, $i, [ref]$dm)) { $set["$($dm.dmPelsWidth)x$($dm.dmPelsHeight)"] = 1; $i++ }
  [D]::EnumDisplaySettingsW($dev, -1, [ref]$dm) | Out-Null
  "actuelle $($dm.dmPelsWidth)x$($dm.dmPelsHeight) ; $i modes"
  ($set.Keys | Sort-Object { [int]($_ -split 'x')[0] }) -join ' '
} else {
  [D]::EnumDisplaySettingsW($dev, -1, [ref]$dm) | Out-Null
  $dm.dmPelsWidth = $Width; $dm.dmPelsHeight = $Height; $dm.dmFields = 0x180000
  $r = [D]::ChangeDisplaySettingsExW($dev, [ref]$dm, [IntPtr]::Zero, 0, [IntPtr]::Zero)
  "changement $Width x $Height : $r"
}
