# Builds the program, as a setup and as a zip, into target\setup.
# Needs Rust and Inno Setup 6: winget install JRSoftware.InnoSetup
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$out = Join-Path $root 'target\setup'
$triple = 'x86_64-pc-windows-msvc'
Push-Location $root
try {
    # Without this, the program would contain the folders (and so the user
    # name) of the computer that built it.
    $cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $env:USERPROFILE '.cargo' }
    $env:CARGO_ENCODED_RUSTFLAGS = "--remap-path-prefix=$cargoHome=cargo", "--remap-path-prefix=$root=." -join [char]0x1f
    cargo build --profile dist --bin tarkov-wiki-board --locked
    if ($LASTEXITCODE) { throw 'cargo build failed' }
    $exe = Join-Path $root 'target\dist\tarkov-wiki-board.exe'
    $text = [Text.Encoding]::Latin1.GetString([IO.File]::ReadAllBytes($exe))
    if ($text.Contains($env:USERPROFILE) -or $text.Contains($root)) { throw 'The program contains local paths' }

    # The licences of everything that is part of the program.
    New-Item -ItemType Directory -Force $out | Out-Null
    $meta = cargo metadata --format-version 1 --locked --filter-platform $triple | ConvertFrom-Json
    $used = cargo tree -e normal --target $triple --prefix none -f '{p}' --locked |
        ForEach-Object { ($_ -split ' ')[0..1] -join ' v' -replace ' vv', ' v' } | Sort-Object -Unique
    $texts = [ordered]@{}
    foreach ($p in $meta.packages | Sort-Object name, version) {
        $id = "$($p.name) v$($p.version)"
        if ($p.name -eq 'tarkov-wiki-board' -or $used -notcontains $id) { continue }
        $dir = Split-Path $p.manifest_path
        $files = @(Get-ChildItem $dir -File | Where-Object Name -match '^(un)?licen[sc]e|^copying|^notice|^copyright')
        $files += @(Get-ChildItem $dir -Recurse -File -Filter *.txt | Where-Object Name -match '^(ofl|ufl)|licen[sc]e' | Where-Object DirectoryName -ne $dir)
        $all = @($files | ForEach-Object { (Get-Content $_ -Raw) -replace "`r", '' } | Where-Object { $_ })
        if (!$all) { $all = @("Licence: $($p.license) (the package comes without the text)`nSource: $(if ($p.repository) { $p.repository } else { "https://crates.io/crates/$($p.name)" })") }
        foreach ($t in $all) {
            $k = $t.Trim()
            if (!$texts.Contains($k)) { $texts[$k] = [Collections.Generic.List[string]]::new() }
            $texts[$k].Add("$id ($($p.license))")
        }
    }
    $line = '=' * 78
    $body = foreach ($k in $texts.Keys) { $line; ($texts[$k] | Sort-Object -Unique) -join "`n"; $line; ''; $k; '' }
    "Tarkov Wiki Board contains the following open source packages.`n`n" + ($body -join "`n") |
        Set-Content (Join-Path $out 'licenses.txt') -Encoding utf8

    $version = ($meta.packages | Where-Object name -eq 'tarkov-wiki-board').version
    $iscc = "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe", "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe" |
        Where-Object { Test-Path $_ } | Select-Object -First 1
    if (!$iscc) { throw 'Inno Setup 6 is missing' }
    & $iscc /Qp "/DVersion=$version" (Join-Path $PSScriptRoot 'setup.iss')
    if ($LASTEXITCODE) { throw 'ISCC failed' }

    # The same program without the setup.
    $zip = Join-Path $out "Tarkov-Wiki-Board-$version.zip"
    $dir = Join-Path $out 'zip\Tarkov Wiki Board'
    New-Item -ItemType Directory -Force $dir | Out-Null
    Copy-Item $exe (Join-Path $dir 'Tarkov-Wiki-Board.exe')
    Copy-Item (Join-Path $out 'licenses.txt') $dir
    Compress-Archive $dir $zip -Force

    foreach ($f in (Join-Path $out "Tarkov-Wiki-Board-Setup-$version.exe"), $zip) {
        "{0}  {1}" -f (Get-FileHash $f -Algorithm SHA256).Hash.ToLower(), (Split-Path $f -Leaf)
    }
} finally {
    $env:CARGO_ENCODED_RUSTFLAGS = $null
    Pop-Location
}
