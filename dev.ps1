<#
.SYNOPSIS
  Runs FDownly's everyday commands: start, build, test and package the desktop
  app, the website, the command line and the browser extension.

.DESCRIPTION
  Run it from anywhere in a PowerShell window:

    ./dev.ps1                 # list the commands
    ./dev.ps1 app             # start the desktop app
    ./dev.ps1 site-serve      # build the website and open it locally

  Each command below says what it does. They need Node.js, pnpm and Rust
  (rustup) installed; run `./dev.ps1 install` once after cloning.
#>
[CmdletBinding()]
param(
  # The command to run. Leave it out to list them.
  [Parameter(Position = 0)]
  [string]$Command = 'help',

  # Anything after the command, passed on to the cli command.
  [Parameter(ValueFromRemainingArguments = $true)]
  [string[]]$Rest = @()
)

$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot

# Runs one program and stops if it fails.
function Invoke-Step {
  param([string]$Program, [string[]]$Arguments)
  Write-Host "> $Program $($Arguments -join ' ')" -ForegroundColor DarkGray
  # Tools print warnings on stderr; Windows PowerShell would treat those as
  # errors. The exit code says whether the step failed.
  $ErrorActionPreference = 'Continue'
  & $Program @Arguments
  if ($LASTEXITCODE -ne 0) { throw "$Program failed with exit code $LASTEXITCODE" }
}

# Every command: its name, what it does, and the steps it runs.
$commands = [ordered]@{
  # --- Setup -------------------------------------------------------------
  'install' = @{
    Help = 'Install the JavaScript packages for every app (run once after cloning or pulling)'
    Run  = { Invoke-Step pnpm @('install') }
  }

  # --- Desktop app -------------------------------------------------------
  'app' = @{
    Help = 'Start the desktop app with live reload (Tauri window, interface on http://localhost:1420)'
    Run  = { Invoke-Step pnpm @('dev') }
  }
  'app-web' = @{
    Help = 'Start only the app''s interface in the browser on http://localhost:1420 (no Rust; downloads do not work)'
    Run  = { Invoke-Step pnpm @('--filter', '@fdownly/desktop', 'dev') }
  }
  'app-build' = @{
    Help = 'Build the desktop app''s installers (.msi and .exe on Windows) into target/release/bundle'
    Run  = { Invoke-Step pnpm @('--filter', '@fdownly/desktop', 'tauri', 'build') }
  }
  'app-msix' = @{
    Help = 'Package the built app as an MSIX for the Microsoft Store (run app-build first)'
    Run  = { Invoke-Step powershell @('-NoProfile', '-File', './scripts/build-msix.ps1') }
  }

  # --- Website -----------------------------------------------------------
  'site' = @{
    Help = 'Start the website with live reload on http://localhost:3000'
    Run  = { Invoke-Step pnpm @('--filter', 'next', 'dev') }
  }
  'site-build' = @{
    Help = 'Build the static website into apps/next/out'
    Run  = { Invoke-Step pnpm @('--filter', 'next', 'build') }
  }
  'site-serve' = @{
    Help = 'Build the website, then serve the result on http://localhost:4173, as a static host would'
    Run  = {
      Invoke-Step pnpm @('--filter', 'next', 'build')
      Invoke-Step pnpm @('--filter', 'next', 'serve')
    }
  }
  'site-screenshots' = @{
    Help = 'Retake the app screenshots the website shows (start app-web in another window first)'
    Run  = { Invoke-Step pnpm @('--filter', 'next', 'screenshots') }
  }

  # --- Command line ------------------------------------------------------
  'cli' = @{
    Help = 'Run the fdownly command line; pass its arguments after --, e.g. ./dev.ps1 cli -- list'
    Run  = { Invoke-Step cargo (@('run', '-p', 'fdownly-cli', '--') + @($Rest | Where-Object { $_ -ne '--' })) }
  }
  'cli-build' = @{
    Help = 'Build the fdownly command line in release mode into target/release/fdownly.exe'
    Run  = { Invoke-Step cargo @('build', '--release', '-p', 'fdownly-cli') }
  }

  # --- Browser extension -------------------------------------------------
  'ext' = @{
    Help = 'Start the browser extension in a Chrome window with live reload'
    Run  = { Invoke-Step pnpm @('ext:dev') }
  }
  'ext-firefox' = @{
    Help = 'Start the browser extension in a Firefox window with live reload'
    Run  = { Invoke-Step pnpm @('ext:dev:firefox') }
  }
  'ext-build' = @{
    Help = 'Build the extension for Chrome and Firefox and zip both for the stores (apps/extension/.output)'
    Run  = {
      Invoke-Step pnpm @('ext:build:all')
      Invoke-Step pnpm @('ext:zip:all')
    }
  }

  # --- Checks ------------------------------------------------------------
  'test' = @{
    Help = 'Run the Rust tests and the extension tests'
    Run  = {
      Invoke-Step cargo @('test', '--workspace')
      Invoke-Step pnpm @('--filter', '@fdownly/extension', 'test')
    }
  }
  'lint' = @{
    Help = 'Lint the JavaScript apps and the Rust code (clippy)'
    Run  = {
      Invoke-Step pnpm @('lint')
      Invoke-Step cargo @('clippy', '--workspace', '--all-targets')
    }
  }
  'check' = @{
    Help = 'Check that version numbers match across the apps and no translation is missing'
    Run  = {
      Invoke-Step pnpm @('check:version')
      Invoke-Step pnpm @('check:locales')
    }
  }
  'build-all' = @{
    Help = 'Build everything: desktop installers, command line, website and extension'
    Run  = {
      foreach ($name in 'app-build', 'cli-build', 'site-build', 'ext-build') { & $commands[$name].Run }
    }
  }
}

if ($Command -in 'help', '-h', '--help' -or -not $commands.Contains($Command)) {
  if ($Command -notin 'help', '-h', '--help') {
    Write-Host "Unknown command: $Command`n" -ForegroundColor Red
  }
  Write-Host "Usage: ./dev.ps1 <command>`n"
  $width = ($commands.Keys | Measure-Object -Maximum -Property Length).Maximum
  foreach ($name in $commands.Keys) {
    Write-Host ("  {0}  {1}" -f $name.PadRight($width), $commands[$name].Help)
  }
  if ($Command -notin 'help', '-h', '--help') { exit 1 }
  exit 0
}

& $commands[$Command].Run
