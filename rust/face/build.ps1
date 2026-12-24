# Builds FaceCam.dll and FaceHelper.exe into -Out with the compiler that ships with Windows.
param([Parameter(Mandatory)][string]$Out)
$ErrorActionPreference = 'Stop'; $fw = [Runtime.InteropServices.RuntimeEnvironment]::GetRuntimeDirectory(); $wm = "$env:windir\System32\WinMetadata"
$refs = @("/r:$fw\System.Runtime.dll", "/r:$fw\System.Runtime.WindowsRuntime.dll") + ('Foundation', 'Graphics', 'Media', 'Storage', 'Security', 'AI' | % { "/r:$wm\Windows.$_.winmd" })
New-Item -ItemType Directory -Force $Out | Out-Null
& "$fw\csc.exe" /nologo /target:library "/out:$Out\FaceCam.dll" $refs "$PSScriptRoot\..\..\facecam.cs"; if ($LASTEXITCODE) { throw 'FaceCam.dll' }
& "$fw\csc.exe" /nologo /target:winexe /optimize "/out:$Out\FaceHelper.exe" "/r:$Out\FaceCam.dll" $refs /r:System.Windows.Forms.dll /r:System.Drawing.dll "$PSScriptRoot\FaceHelper.cs"; if ($LASTEXITCODE) { throw 'FaceHelper.exe' }
