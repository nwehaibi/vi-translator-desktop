# fork: CI (Fork build, Windows): the isolated trial (FORK.md: the experimental build on a data folder of its own),
# on everyday data made up here, never anyone's own. Windows PowerShell 5.1, as on the owner's PC. Checks:
#  - the launcher copies the everyday data into the isolated folder, checks the copy, runs the program's self-test on
#    it, and leaves the everyday data as it was (checked here too, apart from the launcher's own check);
#  - a line translated during the trial is the one line new-translations.jsonl gives; the copy isn't made again;
#  - the program won't start without an isolated folder, nor on one it can't use; the launcher won't run a program
#    whose fingerprint isn't the build's, nor an isolated folder inside the everyday data;
#  - the app itself, its window opened by the launcher: says it's the experimental copy, keeps its webview's data in
#    the isolated folder, refuses a second copy; closed, the everyday data as it was;
#  - this machine's own app folders (APPDATA, LOCALAPPDATA, Documents, Pictures) as they were.
$ErrorActionPreference = "Stop"
$env:VIT_FORK_NO_DIALOG = "1"
$app = (Resolve-Path "out/app").Path
$launcher = Join-Path $app "isolated-test.ps1"
$exe = @(Get-ChildItem -LiteralPath $app -Filter "vi-translator-xbox-windows-x64-*.exe")[0].FullName
$t = Join-Path $env:RUNNER_TEMP "isolated-trial"
if (Test-Path $t) { Remove-Item -Recurse -Force -LiteralPath $t }
New-Item -ItemType Directory -Force -Path $t | Out-Null
$ev = Join-Path $t "everyday"
$orig = @{
    Roaming   = Join-Path $ev "Roaming\com.vitranslator.app"
    Local     = Join-Path $ev "Local\com.vitranslator.app"
    Documents = Join-Path $ev "Documents\VI Translator"
    Pictures  = Join-Path $ev "Pictures\VI Translator"
}
$root = Join-Path $t "trial root"

function Fail([string]$m) { Write-Host "::error::$m"; exit 1 }
function Check($ok, [string]$m) { if (-not $ok) { Fail $m } else { Write-Host "ok: $m" } }
function Bytes([string]$path, [int]$n, [int]$seed) {
    New-Item -ItemType Directory -Force -Path (Split-Path $path) | Out-Null
    $b = New-Object byte[] $n
    (New-Object Random $seed).NextBytes($b)
    [IO.File]::WriteAllBytes($path, $b)
}
function Text([string]$path, [string]$text) {
    New-Item -ItemType Directory -Force -Path (Split-Path $path) | Out-Null
    [IO.File]::WriteAllText($path, $text)
}
# (the program, waited for, its output shown: its exit code)
function Run([string[]]$argv) {
    $opts = @{ FilePath = $exe; NoNewWindow = $true; PassThru = $true; RedirectStandardOutput = "$t\out.txt"; RedirectStandardError = "$t\err.txt" }
    if ($argv.Count -gt 0) { $opts.ArgumentList = (($argv | ForEach-Object { if ($_ -match '\s') { '"' + $_ + '"' } else { $_ } }) -join ' ') }
    $p = Start-Process @opts
    $null = $p.Handle
    $p.WaitForExit()
    Get-Content "$t\out.txt", "$t\err.txt" | Write-Host
    return $p.ExitCode
}
# (the launcher, as the .cmd starts it, on the made-up everyday data: its exit code)
function Launch([string]$folder, [string]$script, [string[]]$more) {
    $argv = @("-NoProfile", "-ExecutionPolicy", "Bypass", "-File", $script, "-Root", $folder,
        "-OrigRoaming", $orig.Roaming, "-OrigLocal", $orig.Local, "-OrigDocuments", $orig.Documents, "-OrigPictures", $orig.Pictures) + $more
    & powershell.exe @argv | Write-Host
    return $LASTEXITCODE
}
# (every file under a folder: its path inside it, size and SHA-256)
function Listing([string]$dir) {
    if (-not (Test-Path -LiteralPath $dir)) { return "(none)" }
    $base = (Resolve-Path -LiteralPath $dir).Path.TrimEnd('\') + '\'
    ((Get-ChildItem -LiteralPath $dir -Recurse -File -Force | ForEach-Object {
        "$($_.FullName.Substring($base.Length))|$($_.Length)|$((Get-FileHash -LiteralPath $_.FullName -Algorithm SHA256).Hash)"
    } | Sort-Object) -join "`n")
}
$machine = @(
    (Join-Path $env:APPDATA "com.vitranslator.app"),
    (Join-Path $env:LOCALAPPDATA "com.vitranslator.app"),
    (Join-Path ([Environment]::GetFolderPath("MyDocuments")) "VI Translator"),
    (Join-Path ([Environment]::GetFolderPath("MyPictures")) "VI Translator")
)
$machineBefore = $machine | ForEach-Object { Listing $_ }

# ---- the made-up everyday data: settings, a model, the webview's data, a translation memory, saved frames
Text (Join-Path $orig.Roaming "config.json") '{"capture_fps":12}'
Bytes (Join-Path $orig.Roaming "models\model.bin") 262144 1
Text (Join-Path $orig.Local "EBWebView\Default\Preferences") '{"x":1}'
Bytes (Join-Path $orig.Pictures "debug-frames\rec\0001.png") 65536 2
$db = Join-Path $orig.Documents "translation-db"
New-Item -ItemType Directory -Force -Path $db | Out-Null
[IO.File]::WriteAllText("$t\seed.jsonl", "{`"en`":`"get in the car`",`"ar`":`"x1`",`"source`":`"local`"}`n{`"en`":`"follow him`",`"ar`":`"x2`",`"source`":`"reviewed`"}`n")
Check ((Run @("--fork-merge-translations", "$t\seed.jsonl", $db, "--apply")) -eq 0) "a memory made for the made-up everyday data"
Get-ChildItem -LiteralPath $db -Filter "*.before-merge-*" | Remove-Item -Force
$everyday = Listing $ev

# ---- 1. the launcher: the copy, checked; the self-test on the isolated folder; the everyday data as it was
Check ((Launch $root $launcher @("-SelfTest")) -eq 0) "the launcher's first run (copy and self-test)"
Check (Test-Path (Join-Path $root "copied.txt")) "the copy made"
Check ((Listing (Join-Path $root "AppData\Roaming\com.vitranslator.app")) -eq (Listing $orig.Roaming)) "settings and models copied as they are"
Check ((Listing (Join-Path $root "AppData\Local\com.vitranslator.app")) -eq (Listing $orig.Local)) "the webview's data copied as it is"
Check ((Listing (Join-Path $root "Documents\VI Translator")) -eq (Listing $orig.Documents)) "the memory copied as it is"
Check ((Listing (Join-Path $root "baseline\translation-db")) -eq (Listing $db)) "the memory as it was, kept aside"
Check (-not (Test-Path (Join-Path $root "Pictures\VI Translator\debug-frames\rec"))) "saved frames not copied"
$report = @(Get-ChildItem -LiteralPath (Join-Path $root "checks") -Filter "*-report.txt" | Sort-Object Name)[-1]
Check ((Get-Content -LiteralPath $report.FullName -Raw) -match "^unchanged") "the launcher's report: unchanged"
Check ((Listing $ev) -eq $everyday) "the everyday data as it was"
$newFile = Join-Path $root "new-translations.jsonl"
Check ((Test-Path $newFile) -and (@(Get-Content -LiteralPath $newFile | Where-Object { $_.Trim() }).Count -eq 0)) "no new translations yet"

# ---- 2. a line translated during the trial: the one new line; the copy not made again
$copied = Get-Content -LiteralPath (Join-Path $root "copied.txt") -Raw
[IO.File]::WriteAllText("$t\trial.jsonl", "{`"en`":`"meet me at the docks`",`"ar`":`"x3`",`"source`":`"local`"}`n")
Check ((Run @("--fork-data", $root, "--fork-merge-translations", "$t\trial.jsonl", (Join-Path $root "Documents\VI Translator\translation-db"), "--apply")) -eq 0) "a line translated in the isolated memory"
Check ((Launch $root $launcher @("-SelfTest")) -eq 0) "the launcher's second run"
Check ((Get-Content -LiteralPath (Join-Path $root "copied.txt") -Raw) -eq $copied) "the copy not made again"
$lines = @(Get-Content -LiteralPath $newFile -Encoding UTF8 | Where-Object { $_.Trim() })
Check (($lines.Count -eq 1) -and ($lines[0] -match "meet me at the docks")) "the trial's one new line, for review"
Check ((Listing $ev) -eq $everyday) "the everyday data as it was"

# ---- 3. the program: no window without an isolated folder, nor on one it can't use
Check ((Run @()) -eq 2) "no window without --fork-data"
Check ((Run @("--fork-data")) -eq 2) "no window with --fork-data and no folder"
Text "$t\a-file" "x"
Check ((Run @("--fork-data", "$t\a-file")) -eq 2) "no window on a folder that can't be one"

# ---- 4. the launcher: not inside the everyday data; not a program of another fingerprint
Check ((Launch (Join-Path $orig.Documents "trial") $launcher @("-SelfTest")) -eq 1) "refused: the isolated folder inside the everyday data"
$other = Join-Path $t "other build"
New-Item -ItemType Directory -Force -Path $other | Out-Null
Copy-Item -LiteralPath $exe, $launcher -Destination $other
$name = Split-Path -Leaf $exe
[IO.File]::WriteAllText((Join-Path $other "SHA256SUMS.txt"), ("0" * 64) + "  ./$name`n")
Check ((Launch (Join-Path $t "other root") (Join-Path $other "isolated-test.ps1") @("-SelfTest")) -eq 1) "refused: a program whose fingerprint isn't the build's"
Check (-not (Test-Path (Join-Path $t "other root\copied.txt"))) "nothing copied for it"
Check ((Listing $ev) -eq $everyday) "the everyday data as it was"

# ---- 5. the app's window, opened by the launcher
$webview = Join-Path $root "AppData\Local\com.vitranslator.app\EBWebView"
$webviewFiles = @(Get-ChildItem -LiteralPath $webview -Recurse -File -Force).Count
$lout = Join-Path $t "launcher-out.txt"
$largs = "-NoProfile -ExecutionPolicy Bypass -File `"$launcher`" -Root `"$root`" -OrigRoaming `"$($orig.Roaming)`" -OrigLocal `"$($orig.Local)`" -OrigDocuments `"$($orig.Documents)`" -OrigPictures `"$($orig.Pictures)`""
$l = Start-Process -FilePath "powershell.exe" -ArgumentList $largs -PassThru -NoNewWindow -RedirectStandardOutput $lout -RedirectStandardError "$t\launcher-err.txt"
$null = $l.Handle
$stem = [IO.Path]::GetFileNameWithoutExtension($exe)
$proc = $null
$title = ""
for ($i = 0; $i -lt 120; $i++) {
    Start-Sleep -Seconds 1
    $proc = Get-Process -Name $stem -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($proc) { $proc.Refresh(); $title = $proc.MainWindowTitle }
    # (the Arabic for "experimental", in the experimental copy's title)
    if ($title -match '\u062A\u062C\u0631\u064A\u0628\u064A\u0629') { break }
}
Write-Host "the app's window: '$title'"
Check ($null -ne $proc) "the app started by the launcher"
Check ($title -match '\u062A\u062C\u0631\u064A\u0628\u064A\u0629') "its window says it's the experimental copy"
Start-Sleep -Seconds 15
$now = @(Get-ChildItem -LiteralPath $webview -Recurse -File -Force).Count
Write-Host "the webview's files in the isolated folder: $webviewFiles before, $now now"
Check ($now -gt $webviewFiles) "its webview's data in the isolated folder"
Check ((Run @("--fork-data", (Join-Path $t "second root"))) -eq 2) "a second copy refused while it runs"
Stop-Process -Id $proc.Id -Force
if (-not $l.WaitForExit(180000)) { Get-Content $lout | Write-Host; Fail "the launcher didn't finish after the app closed" }
Get-Content $lout | Write-Host
Check ($l.ExitCode -eq 0) "the launcher after the app: the everyday data as it was"
Check ((Listing $ev) -eq $everyday) "the everyday data as it was (checked here)"

# ---- this machine's own app folders
$machineAfter = $machine | ForEach-Object { Listing $_ }
for ($i = 0; $i -lt $machine.Count; $i++) {
    Check ($machineAfter[$i] -eq $machineBefore[$i]) "this machine's $($machine[$i]) as it was"
}
Write-Host "the isolated trial: all checks passed"
# (the step's result is this script's: not the exit code the last program it ran left behind — a copy refused, on purpose)
exit 0
