#Requires -Version 7.4
<#
.SYNOPSIS
Builds the Windows downloads: the app as an installer and as a portable archive, and current-mcp on its own.

.DESCRIPTION
Writes to .nsh\dist\. Needs `nsh`, Visual Studio Build Tools with the C++ workload, cargo-about, Git for Windows (for
Bash) and Inno Setup 6 (winget install JRSoftware.InnoSetup).
#>
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
Set-Location (Join-Path $PSScriptRoot '..\..')

# The Bash of Git, not the one of the Windows Subsystem for Linux.
$bash = Join-Path (Split-Path (Split-Path (Get-Command git).Source)) 'bin\bash.exe'
$version = & $bash packaging/version.sh
$target = 'x86_64-pc-windows-msvc'
$out = '.nsh\out'
$dist = '.nsh\dist'
$work = '.nsh\packaging-windows'
if (Test-Path $work) { Remove-Item $work -Recurse -Force }
New-Item $work, $dist -ItemType Directory -Force | Out-Null

$iscc = @(
  "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe"
  "$env:ProgramFiles\Inno Setup 6\ISCC.exe"
  "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe"
) | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $iscc) { throw 'Inno Setup 6 is not installed: winget install JRSoftware.InnoSetup' }

# With the C runtime inside both programs, so that they start without the Visual C++ Redistributable.
$env:CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS = '-C target-feature=+crt-static'

# Changes the icon and the version details of a program.
$rcedit = "$work\rcedit.exe"
Invoke-WebRequest 'https://github.com/electron/rcedit/releases/download/v2.0.0/rcedit-x64.exe' -OutFile $rcedit
$expected = '3e7801db1a5edbec91b49a24a094aad776cb4515488ea5a4ca2289c400eade2a'
if ((Get-FileHash $rcedit -Algorithm SHA256).Hash -ne $expected) { throw 'rcedit is not the expected file' }
$copyright = (Select-String -Path LICENSE -Pattern '^Copyright').Line
$company = $copyright -replace '^Copyright \(c\) \d+ '

Write-Output '::group::Build current-mcp'
cargo build --release --locked --package current-mcp --target $target
$mcp = "target\$target\release\current-mcp.exe"
& $rcedit $mcp --set-icon assets\icon\icon.ico --set-file-version $version --set-product-version $version `
  --set-version-string ProductName Current --set-version-string FileDescription 'MCP server of Current' `
  --set-version-string InternalName current-mcp --set-version-string OriginalFilename current-mcp.exe `
  --set-version-string CompanyName $company --set-version-string LegalCopyright $copyright
Write-Output '::endgroup::'

Write-Output '::group::Build Current'
nsh package --target windows
foreach ($program in $mcp, "$out\Current\Current.exe") {
  $text = [Text.Encoding]::Latin1.GetString([IO.File]::ReadAllBytes((Resolve-Path $program)))
  if ($text -match '(?i)(vcruntime|msvcp)140\w*\.dll') { throw "$program needs $($Matches[0]), which not every PC has" }
}
Write-Output '::endgroup::'

Write-Output '::group::Complete and pack Current'
Copy-Item $mcp "$out\Current\"
Copy-Item LICENSE "$out\Current\LICENSE.txt"
# Our icon has a drawing for each size, so it stays clear at 16 pixels. Native Shell scales all sizes from the largest one.
& $rcedit "$out\Current\Current.exe" --set-icon assets\icon\icon.ico `
  --set-version-string CompanyName $company --set-version-string LegalCopyright $copyright
foreach ($program in $mcp, "$out\Current\Current.exe") {
  $details = (Get-Item $program).VersionInfo
  $details | Format-List ProductName, ProductVersion, FileDescription, CompanyName, LegalCopyright
  if ($details.ProductVersion -ne $version -or $details.CompanyName -ne $company) { throw "$program lacks its details" }
}
Copy-Item assets\icon\icon.ico "$out\Current\nsh\icon.ico"
& $bash packaging/licenses/build.sh app .nsh/out/Current/THIRD-PARTY-LICENSES.txt $target
Compress-Archive "$out\Current" "$dist\Current-$version-windows-x64.zip" -Force
Get-Content "$out\Current.iss"
# `nsh package` compiled this script before current-mcp was in the folder.
Remove-Item "$out\Current-setup.exe" -ErrorAction Ignore
& $iscc /Qp "/O$(Resolve-Path $out)" "$out\Current.iss"
Copy-Item "$out\Current-setup.exe" "$dist\Current-$version-windows-x64-setup.exe"
Write-Output '::endgroup::'

Write-Output '::group::Pack current-mcp'
$name = "current-mcp-$version-windows-x64"
New-Item "$work\$name" -ItemType Directory | Out-Null
Copy-Item $mcp "$work\$name\"
Copy-Item LICENSE "$work\$name\LICENSE.txt"
& $bash packaging/licenses/build.sh mcp ".nsh/packaging-windows/$name/THIRD-PARTY-LICENSES.txt" $target
Compress-Archive "$work\$name" "$dist\$name.zip" -Force
Write-Output '::endgroup::'
Get-ChildItem $dist
