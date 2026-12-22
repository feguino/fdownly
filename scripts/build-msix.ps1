<#
.SYNOPSIS
  Package the Windows release build of FDownly as an MSIX for the Microsoft Store.

.DESCRIPTION
  Wraps the .exe that `pnpm tauri build` produces (the same one the .msi and
  .exe installers ship) with apps/desktop/packaging/msix/AppxManifest.xml
  and the tile icons, then packs it with makeappx.exe from the Windows SDK.

  The package is left unsigned: the Store signs it on upload. To try it on
  this machine without signing, use -Register (needs Developer Mode on).

  Identity values come from parameters, else from the environment variables
  MSSTORE_IDENTITY_NAME, MSSTORE_PUBLISHER, MSSTORE_PUBLISHER_DISPLAY_NAME and
  MSSTORE_DISPLAY_NAME. Store builds also read .env.msix.local in the project root.
  Registration defaults to a separate test identity.

.EXAMPLE
  # After `pnpm tauri build` in apps/desktop:
  ./scripts/build-msix.ps1 -Register      # install the loose package locally
  ./scripts/build-msix.ps1                # write target/msix/*.msix
#>
[CmdletBinding()]
param(
  [string]$Exe,
  [string]$Version,
  [string]$IdentityName = $env:MSSTORE_IDENTITY_NAME,
  [string]$Publisher = $env:MSSTORE_PUBLISHER,
  [string]$PublisherDisplayName = $env:MSSTORE_PUBLISHER_DISPLAY_NAME,
  [string]$DisplayName = $env:MSSTORE_DISPLAY_NAME,
  [string]$OutDir,
  [switch]$Register
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$desktop = Join-Path $root 'apps/desktop'
if (-not $OutDir) { $OutDir = Join-Path $root 'target/msix' }

# --- Inputs -----------------------------------------------------------------

if (-not $Exe) {
  $candidates = @('target/release/fdownly-desktop.exe', 'target/release/FDownly.exe') |
    ForEach-Object { Join-Path $root $_ }
  $Exe = $candidates | Where-Object { Test-Path $_ } | Select-Object -First 1
  if (-not $Exe) { throw "No release build found. Run 'pnpm tauri build' in apps/desktop first." }
}

if (-not $Version) {
  $conf = Get-Content (Join-Path $desktop 'src-tauri/tauri.conf.json') -Raw | ConvertFrom-Json
  $Version = $conf.version
}
$Version = $Version -replace '^v', ''
if ($Version -notmatch '^\d+\.\d+\.\d+$') {
  # MSIX versions are four numbers; pre-releases (1.2.0-beta.1) have no place in the Store.
  throw "Version '$Version' is not plain MAJOR.MINOR.PATCH; the Store build is for stable releases only."
}
$msixVersion = "$Version.0"   # the Store requires the fourth part to be 0

if ($Register) {
  if (-not $IdentityName) { $IdentityName = 'FDownly.LocalTest' }
  if (-not $Publisher) { $Publisher = 'CN=FDownly Local Test' }
  if (-not $PublisherDisplayName) { $PublisherDisplayName = 'FDownly Local Test' }
} else {
  $config = Join-Path $root '.env.msix.local'
  if (Test-Path -LiteralPath $config) {
    $values = @{}
    foreach ($line in Get-Content -LiteralPath $config -Encoding UTF8) {
      if ($line -match '^\s*(MSSTORE_\w+)\s*=(.*)$') {
        $values[$Matches[1]] = $Matches[2].Trim()
      }
    }
    if (-not $IdentityName) { $IdentityName = $values['MSSTORE_IDENTITY_NAME'] }
    if (-not $Publisher) { $Publisher = $values['MSSTORE_PUBLISHER'] }
    if (-not $PublisherDisplayName) { $PublisherDisplayName = $values['MSSTORE_PUBLISHER_DISPLAY_NAME'] }
    if (-not $DisplayName) { $DisplayName = $values['MSSTORE_DISPLAY_NAME'] }
  }
  if (-not ($IdentityName -and $Publisher -and $PublisherDisplayName)) {
    throw 'Missing Store identity. Set MSSTORE_* in .env.msix.local or the environment.'
  }
}
if (-not $DisplayName) { $DisplayName = 'FDownly' }

# --- Stage the package layout -----------------------------------------------

$stage = Join-Path $OutDir 'package'
if (Test-Path $stage) { Remove-Item -Recurse -Force $stage }
New-Item -ItemType Directory -Force (Join-Path $stage 'Assets') | Out-Null

Copy-Item $Exe (Join-Path $stage 'FDownly.exe')

$icons = Join-Path $desktop 'src-tauri/icons'
foreach ($icon in 'StoreLogo.png', 'Square44x44Logo.png', 'Square150x150Logo.png') {
  Copy-Item (Join-Path $icons $icon) (Join-Path $stage "Assets/$icon")
}
# Taskbar and Start icons per size, with tile-less variants for dark
# (altform-unplated) and light (altform-lightunplated) taskbars. Windows only
# finds them through resources.pri, which is made below.
Copy-Item (Join-Path $icons 'Square44x44Logo.targetsize-*.png') (Join-Path $stage 'Assets')

$esc = { param($s) [Security.SecurityElement]::Escape($s) }
$manifest = (Get-Content (Join-Path $desktop 'packaging/msix/AppxManifest.xml') -Raw).
  Replace('{{IDENTITY_NAME}}', (& $esc $IdentityName)).
  Replace('{{PUBLISHER}}', (& $esc $Publisher)).
  Replace('{{PUBLISHER_DISPLAY_NAME}}', (& $esc $PublisherDisplayName)).
  Replace('{{DISPLAY_NAME}}', (& $esc $DisplayName)).
  Replace('{{VERSION}}', $msixVersion)
if ($manifest -match '\{\{\w+\}\}') { throw "Unfilled placeholder in manifest: $($Matches[0])" }
$manifestPath = Join-Path $stage 'AppxManifest.xml'
[IO.File]::WriteAllText($manifestPath, $manifest, (New-Object Text.UTF8Encoding $false))

$makepri = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\*\x64\makepri.exe" -ErrorAction SilentlyContinue |
  Sort-Object { [version]$_.Directory.Parent.Name } -Descending |
  Select-Object -First 1
if ($makepri) {
  $priConfig = Join-Path $OutDir 'priconfig.xml'
  & $makepri.FullName createconfig /cf $priConfig /dq en-US /o | Out-Null
  if ($LASTEXITCODE -ne 0) { throw "makepri createconfig failed with exit code $LASTEXITCODE" }
  & $makepri.FullName new /pr $stage /cf $priConfig /mn $manifestPath /of (Join-Path $stage 'resources.pri') /o | Out-Null
  if ($LASTEXITCODE -ne 0) { throw "makepri new failed with exit code $LASTEXITCODE" }
} else {
  Write-Warning 'makepri.exe not found: the taskbar will show the plated icon. Install the Windows 10/11 SDK.'
}

Write-Host "Staged $DisplayName $msixVersion ($IdentityName) in $stage"

# --- Local install (unsigned, Developer Mode) --------------------------------

if ($Register) {
  Add-AppxPackage -Register $manifestPath
  Write-Host "Registered. Start '$DisplayName' from the Start menu; remove it with:"
  Write-Host "  Get-AppxPackage $IdentityName | Remove-AppxPackage"
  return
}

# --- Pack -------------------------------------------------------------------

$makeappx = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\*\x64\makeappx.exe" -ErrorAction SilentlyContinue |
  Sort-Object { [version]$_.Directory.Parent.Name } -Descending |
  Select-Object -First 1
if (-not $makeappx) { throw 'makeappx.exe not found. Install the Windows 10/11 SDK.' }

$msix = Join-Path $OutDir "FDownly_${Version}_x64.msix"
& $makeappx.FullName pack /o /d $stage /p $msix
if ($LASTEXITCODE -ne 0) { throw "makeappx failed with exit code $LASTEXITCODE" }

Write-Host "Wrote $msix"
