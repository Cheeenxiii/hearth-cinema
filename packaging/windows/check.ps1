# Checks that the installer installs, that the interface opens, that a new
# version replaces the one that runs, and that the uninstaller leaves nothing.
# Usage: check.ps1 <file>
param([Parameter(Mandatory)] [string] $File)
$ErrorActionPreference = 'Stop'

$program = "$env:LOCALAPPDATA\Programs\Hearth Cinema"
Start-Process $File /S -Wait

# A hosted runner has no graphics driver: Qt then draws with this library.
$archive = Join-Path $env:TEMP opengl32sw.7z
curl.exe --fail --silent --show-error --location --retry 3 --output $archive `
  https://download.qt.io/development_releases/prebuilt/llvmpipe/windows/opengl32sw-64-mesa_11_2_2-signed_sha256.7z
if ((Get-FileHash $archive).Hash -ne 'c61f801c1760aa24b02c7a8354323cddf368b86f8f5c34b50b3b224f7d728afd') { throw 'another library' }
7z x -y $archive "-o$program" | Out-Null
$env:QT_OPENGL = 'software'

# It ends by itself only when it cannot open.
$interface = Start-Process "$program\hearth-cinema.exe" -PassThru
if ($interface.WaitForExit(20000)) { throw "it ended with $($interface.ExitCode)" }
$interface.Refresh()
if (-not $interface.MainWindowHandle) { throw 'it has no window' }

$setup = Start-Process $File /S -PassThru -Wait
if ($setup.ExitCode) { throw "the new version is not installed: $($setup.ExitCode)" }
if (-not $interface.HasExited) { throw 'it runs during its replacement' }

# The uninstaller goes on in a copy of itself.
Start-Process "$program\uninstall.exe" /S -Wait
$places = $env:LOCALAPPDATA, "$env:LOCALAPPDATA\Programs", `
  "$env:APPDATA\Microsoft\Windows\Start Menu\Programs"
for ($second = 0; $left = Get-ChildItem $places -Filter 'hearth*'; $second++) {
  if ($second -eq 30) { throw "these are left: $left" }
  Start-Sleep 1
}
if (Test-Path HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\hearth-cinema) {
  throw 'Windows still lists it'
}
