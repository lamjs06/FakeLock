' Starts the lock screen with no console window (window style 0 = hidden).
' lock.ps1 is looked up next to this file, so the folder can live anywhere.
dir = CreateObject("Scripting.FileSystemObject").GetParentFolderName(WScript.ScriptFullName)
CreateObject("WScript.Shell").Run "powershell.exe -NoProfile -STA -ExecutionPolicy Bypass -File """ & dir & "\lock.ps1""", 0, False
