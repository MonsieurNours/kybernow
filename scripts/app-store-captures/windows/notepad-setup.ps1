# Règle le Bloc-notes pour les captures, par l'automatisation de l'interface :
# pas de vérification de l'orthographe (le texte anglais serait souligné),
# nouvelle session à chaque ouverture (pas d'onglets d'une autre langue),
# police Segoe UI Variable Text (plutôt que Consolas).
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
$A = [System.Windows.Automation.AutomationElement]
$Desc = [System.Windows.Automation.TreeScope]::Descendants
Get-Process notepad -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Process notepad.exe; Start-Sleep 3
$p = Get-Process notepad | ? MainWindowHandle -ne 0 | select -First 1
$root = $A::FromHandle($p.MainWindowHandle)
function ById($id) { $root.FindAll($Desc, (New-Object System.Windows.Automation.PropertyCondition($A::AutomationIdProperty, $id))) }
function ByName($n) { $root.FindFirst($Desc, (New-Object System.Windows.Automation.PropertyCondition($A::NameProperty, $n))) }
(ById 'SettingsButton' | select -First 1).GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
Start-Sleep 3
$spell = (ById 'SpellCheckSwitch' | select -First 1).GetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern)
if ($spell.Current.ToggleState -eq 'On') { $spell.Toggle() }
"orthographe : $($spell.Current.ToggleState)"
foreach ($x in (ById 'InternalExpander')) { if ($x.Current.Name -match 'marrage|Police') { $x.GetCurrentPattern([System.Windows.Automation.ExpandCollapsePattern]::Pattern).Expand() } }
Start-Sleep 2
(ById 'TurnOffButton' | select -First 1).GetCurrentPattern([System.Windows.Automation.SelectionItemPattern]::Pattern).Select()
"nouvelle session : ok"
$family = ById 'FontFamilyComboBox' | select -First 1
$edit = $family.FindFirst($Desc, (New-Object System.Windows.Automation.PropertyCondition($A::AutomationIdProperty, 'EditableText')))
$edit.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern).SetValue('Segoe UI Variable Text')
$edit.SetFocus(); Start-Sleep 1
(New-Object -ComObject WScript.Shell).SendKeys('{ENTER}')
Start-Sleep 1
"police : $($edit.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern).Current.Value)"
Start-Sleep 1
Get-Process notepad | Stop-Process -Force
# Onglets gardés d'une session précédente.
Remove-Item "$env:LOCALAPPDATA\Packages\Microsoft.WindowsNotepad_8wekyb3d8bbwe\LocalState\TabState\*" -Force -ErrorAction SilentlyContinue
