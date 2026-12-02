' Start/stop screen recording: tells the lock screen app (which does the recording) to toggle.
' lock.ps1 polls for rec.toggle in this same folder, deletes it and starts or stops the recorder.
dir = CreateObject("Scripting.FileSystemObject").GetParentFolderName(WScript.ScriptFullName)
CreateObject("Scripting.FileSystemObject").CreateTextFile(dir & "\rec.toggle", True).Close
