param([uint32]$ProcessId)
$ErrorActionPreference = 'Stop'
Add-Type -Path "$PSScriptRoot\uia.cs" -ReferencedAssemblies UIAutomationClient, UIAutomationTypes, System.Drawing, WindowsBase
[Uia]::Run($ProcessId)
