# VI Translator: the experimental build run on a data folder of its own (FORK.md: "تشغيل النسخة التجريبية بمجلد
# بيانات معزول"). Windows PowerShell 5.1 and later; saved as UTF-8 with its mark (PowerShell 5.1 reads it so).
#
# Each time, in this order:
#  1. the experimental program: the one SHA256SUMS.txt next to this file names, with that fingerprint (a program put in
#     its place — an update of the original's, an earlier build — is refused: it would know nothing of the folder);
#  2. no VI Translator running; the isolated folder not inside the everyday data, nor the everyday data inside it;
#  3. the fingerprints (size and SHA-256) of every file of the everyday data, in its four places;
#  4. the first time (or -Fresh): that data copied into the isolated folder — the source only read — and the copy
#     checked file by file against those fingerprints; the translation memory as it was kept aside (baseline);
#  5. the experimental program on the isolated folder (--fork-data), waited for until it closes;
#  6. the fingerprints again: the everyday data must be exactly as it was (a report in checks\, either way);
#  7. the lines translated during the trial (since the copy) written to new-translations.jsonl, for review: nothing
#     merged anywhere (merging them is a separate step, only on its owner's word: FORK.md).
# Exit: 0 the everyday data as it was; 1 refused or failed before the program ran; 2 the self-test failed; 3 the
# everyday data changed.
param(
    [string]$Root = (Join-Path $env:USERPROFILE "VI Translator Test"),
    [switch]$Fresh,
    [switch]$SelfTest,
    [switch]$NoDialog,
    [string]$Exe = "",
    [string]$OrigRoaming = (Join-Path $env:APPDATA "com.vitranslator.app"),
    [string]$OrigLocal = (Join-Path $env:LOCALAPPDATA "com.vitranslator.app"),
    [string]$OrigDocuments = (Join-Path ([Environment]::GetFolderPath("MyDocuments")) "VI Translator"),
    [string]$OrigPictures = (Join-Path ([Environment]::GetFolderPath("MyPictures")) "VI Translator")
)
$ErrorActionPreference = "Stop"
$here = $PSScriptRoot
$stamp = Get-Date -Format "yyyy-MM-dd_HH-mm-ss"
$dialogs = -not ($SelfTest -or $NoDialog -or $env:VIT_FORK_NO_DIALOG)

function Say([string]$ar, [string]$en) { Write-Host $ar; Write-Host "  $en" -ForegroundColor DarkGray }
# (a message in a window: Windows' console shows Arabic letters apart and left to right)
function Tell([string]$ar, [string]$en, [string]$kind = "info") {
    Say $ar $en
    if (-not $dialogs) { return }
    Add-Type -AssemblyName System.Windows.Forms
    $icon = [System.Windows.Forms.MessageBoxIcon]::Information
    if ($kind -eq "warn") { $icon = [System.Windows.Forms.MessageBoxIcon]::Warning }
    if ($kind -eq "error") { $icon = [System.Windows.Forms.MessageBoxIcon]::Error }
    $opts = [System.Windows.Forms.MessageBoxOptions]([int][System.Windows.Forms.MessageBoxOptions]::RtlReading -bor [int][System.Windows.Forms.MessageBoxOptions]::RightAlign -bor [int][System.Windows.Forms.MessageBoxOptions]::DefaultDesktopOnly)
    [void][System.Windows.Forms.MessageBox]::Show($ar, "VI Translator — النسخة التجريبية", [System.Windows.Forms.MessageBoxButtons]::OK, $icon, [System.Windows.Forms.MessageBoxDefaultButton]::Button1, $opts)
}
function Stop-Here([string]$ar, [string]$en, [int]$code = 1) { Tell $ar $en "error"; exit $code }

# ---- 1. the experimental program, by its fingerprint
$sums = Join-Path $here "SHA256SUMS.txt"
if (-not (Test-Path -LiteralPath $sums)) { Stop-Here "لم أجد SHA256SUMS.txt بجانب هذا الملف: أبقِ ملفات البناء معًا كما نُزّلت." "SHA256SUMS.txt missing next to this file" }
$listed = @{}
foreach ($line in Get-Content -LiteralPath $sums) {
    $p = $line.Trim() -split '\s+', 2
    if ($p.Count -eq 2) { $listed[$p[1].TrimStart('*').TrimStart('.', '/', '\')] = $p[0] }
}
if (-not $Exe) {
    $found = @($listed.Keys | Where-Object { Test-Path -LiteralPath (Join-Path $here $_) })
    if ($found.Count -ne 1) { Stop-Here "لم أجد ملف النسخة التجريبية الذي يذكره SHA256SUMS.txt بجانب هذا الملف." "The program SHA256SUMS.txt names isn't next to this file" }
    $Exe = Join-Path $here $found[0]
}
$Exe = (Resolve-Path -LiteralPath $Exe).Path
$name = Split-Path -Leaf $Exe
if (-not $listed.ContainsKey($name) -or ((Get-FileHash -LiteralPath $Exe -Algorithm SHA256).Hash -ne $listed[$name])) {
    Stop-Here "ملف البرنامج ليس النسخة التجريبية التي بُنيت ($name): بصمته لا تطابق SHA256SUMS.txt. لا يُشغَّل على أي بيانات." "The program's fingerprint doesn't match SHA256SUMS.txt: not started"
}

# ---- 2. no VI Translator running; the folders apart
$running = @(Get-Process -ErrorAction SilentlyContinue | Where-Object {
    $_.Id -ne $PID -and ($_.ProcessName -match "vi-translator|vi translator" -or ($_.ProcessName -ne "explorer" -and $_.MainWindowTitle -match '^VI Translator v?\d'))
})
if ($running.Count -gt 0) {
    Stop-Here ("نسخة من VI Translator تعمل الآن. أغلقها (ومن علبة الإشعارات أيضًا) ثم أعد التشغيل:`n" + (($running | ForEach-Object { $_.ProcessName }) -join "`n")) "A VI Translator is running: close it first"
}
function Full([string]$p) { [IO.Path]::GetFullPath($p).TrimEnd('\') + '\' }
function Within([string]$a, [string]$b) { (Full $a).StartsWith((Full $b), [StringComparison]::OrdinalIgnoreCase) }
$whole = [IO.Path]::GetFullPath($Root)
if ($whole.TrimEnd('\') -eq [IO.Path]::GetPathRoot($whole).TrimEnd('\')) { Stop-Here "اختر مجلدًا للتجربة لا قرصًا كاملًا: $Root" "The isolated folder can't be a whole drive" }
# (its full path, without a last "\": as the program is given it)
$Root = $whole.TrimEnd('\')
$places = @(
    @{ Name = "AppData\Roaming"; Path = $OrigRoaming; To = (Join-Path $Root "AppData\Roaming\com.vitranslator.app") },
    @{ Name = "AppData\Local"; Path = $OrigLocal; To = (Join-Path $Root "AppData\Local\com.vitranslator.app") },
    @{ Name = "Documents"; Path = $OrigDocuments; To = (Join-Path $Root "Documents\VI Translator") },
    # (saved frames and snapshots: not copied — the trial keeps its own, in the isolated folder)
    @{ Name = "Pictures"; Path = $OrigPictures; To = $null }
)
foreach ($o in $places) {
    if ((Within $Root $o.Path) -or (Within $o.Path $Root)) { Stop-Here "مجلد التجربة ($Root) داخل بياناتك الأصلية أو يحتويها ($($o.Path)). اختر مجلدًا آخر." "The isolated folder and the everyday data overlap" }
}

# ---- fingerprints: every file under a folder, by its path inside it
function Fingerprints([string]$folder) {
    $list = @{}
    if (-not (Test-Path -LiteralPath $folder)) { return $list }
    $base = (Full $folder)
    Get-ChildItem -LiteralPath $folder -Recurse -File -Force -ErrorAction SilentlyContinue | ForEach-Object {
        try { $h = (Get-FileHash -LiteralPath $_.FullName -Algorithm SHA256).Hash } catch { $h = "unreadable" }
        $list[$_.FullName.Substring($base.Length)] = "$($_.Length):$h"
    }
    return $list
}
function AllFingerprints() {
    $all = @{}
    foreach ($o in $places) { $all[$o.Name] = (Fingerprints $o.Path) }
    return $all
}
function Count($all) { ($all.Values | ForEach-Object { $_.Count } | Measure-Object -Sum).Sum }
function Differences($before, $after) {
    $out = @()
    foreach ($n in $before.Keys) {
        $b = $before[$n]; $a = $after[$n]
        foreach ($k in $b.Keys) {
            if (-not $a.ContainsKey($k)) { $out += "removed: $n\$k" }
            elseif ($a[$k] -ne $b[$k]) { $out += "changed: $n\$k" }
        }
        foreach ($k in $a.Keys) { if (-not $b.ContainsKey($k)) { $out += "added: $n\$k" } }
    }
    return $out
}
# (the program for a tool: on the isolated folder too, its output kept in checks\; the exit code)
function Tool([string[]]$argv, [string]$what) {
    $q = ($argv | ForEach-Object { if ($_ -match '[\s"]') { '"' + ($_ -replace '"', '\"') + '"' } else { $_ } }) -join ' '
    $p = Start-Process -FilePath $Exe -ArgumentList $q -NoNewWindow -PassThru -RedirectStandardOutput (Join-Path $checks "$stamp-$what.out.txt") -RedirectStandardError (Join-Path $checks "$stamp-$what.err.txt")
    $null = $p.Handle
    $p.WaitForExit()
    return $p.ExitCode
}
$memoryNow = Join-Path $Root "Documents\VI Translator\translation-db"
$baseline = Join-Path $Root "baseline\translation-db"
$marker = Join-Path $Root "copied.txt"
$checks = Join-Path $Root "checks"

# ---- -Fresh: the earlier trial kept aside, whole, its new translations written out first
if ($Fresh -and (Test-Path -LiteralPath $marker)) {
    New-Item -ItemType Directory -Force -Path $checks | Out-Null
    if ((Test-Path -LiteralPath $baseline) -and (Test-Path -LiteralPath $memoryNow)) {
        $null = Tool @("--fork-data", $Root, "--fork-new-translations", $baseline, $memoryNow, "--out", (Join-Path $Root "new-translations.jsonl")) "new-translations"
    }
    $aside = "$Root-$stamp"
    Say "أنقل مجلد التجربة السابق جانبًا كما هو: $aside" "Moving the earlier isolated folder aside: $aside"
    Move-Item -LiteralPath $Root -Destination $aside
}
New-Item -ItemType Directory -Force -Path $checks | Out-Null

# ---- 3. the everyday data's fingerprints
Say "أحسب بصمات بياناتك الأصلية قبل التجربة..." "Fingerprinting the everyday data..."
$t0 = Get-Date
$before = AllFingerprints
$before | ConvertTo-Json -Depth 4 | Set-Content -LiteralPath (Join-Path $checks "$stamp-before.json") -Encoding UTF8
Say ("{0} ملفًا في {1:N0} ثانية" -f (Count $before), ((Get-Date) - $t0).TotalSeconds) "files fingerprinted"

# ---- 4. the copy, checked; the memory as it was
if (-not (Test-Path -LiteralPath $marker)) {
    Say "أنسخ بياناتك إلى مجلد التجربة (المصدر للقراءة فقط)..." "Copying the everyday data into the isolated folder (the source only read)..."
    foreach ($o in $places) {
        if (-not $o.To -or -not (Test-Path -LiteralPath $o.Path)) { continue }
        & robocopy $o.Path $o.To /E /XJ /COPY:DAT /DCOPY:T /R:1 /W:1 /NFL /NDL /NJH /NJS /NP | Out-Null
        if ($LASTEXITCODE -ge 8) { Stop-Here "تعذّر نسخ: $($o.Path)" "Copy failed: $($o.Path)" }
        $src = $before[$o.Name]; $dst = Fingerprints $o.To
        $bad = @($src.Keys | Where-Object { $dst[$_] -ne $src[$_] })
        if ($bad.Count -gt 0) { Stop-Here "النسخة لا تطابق الأصل في $($bad.Count) ملفًا ($($o.Name)). لم يُشغَّل البرنامج." "The copy differs from the source: $($o.Name)" }
    }
    if (Test-Path -LiteralPath $memoryNow) {
        & robocopy $memoryNow $baseline /E /XJ /COPY:DAT /R:1 /W:1 /NFL /NDL /NJH /NJS /NP | Out-Null
        if ($LASTEXITCODE -ge 8) { Stop-Here "تعذّر حفظ الذاكرة كما كانت" "Baseline copy failed" }
    }
    ("copied $stamp from:`r`n" + (($places | Where-Object { $_.To } | ForEach-Object { $_.Path }) -join "`r`n")) | Set-Content -LiteralPath $marker -Encoding UTF8
    Say "نُسخت بياناتك وتُحقق من النسخة ملفًا ملفًا." "Copied and checked, file by file."
}

# ---- 5. the experimental program on the isolated folder
$result = 0
if ($SelfTest) {
    $code = Tool @("--fork-data", $Root, "--fork-isolation-selftest") "selftest"
    Get-Content -LiteralPath (Join-Path $checks "$stamp-selftest.out.txt") | Write-Host
    if ($code -ne 0) { $result = 2 }
} else {
    Say "أشغّل النسخة التجريبية على مجلد التجربة: $Root" "Starting the experimental build on the isolated folder: $Root"
    $p = Start-Process -FilePath $Exe -ArgumentList ('--fork-data "' + $Root + '"') -PassThru
    $null = $p.Handle
    $p.WaitForExit()
    Say "أُغلقت النسخة التجريبية (رمز الخروج $($p.ExitCode))." "The experimental build closed (exit code $($p.ExitCode))."
    # (its webview's own processes closing after it)
    Start-Sleep -Seconds 3
}

# ---- 6. the everyday data as it was
Say "أتحقق من أن بياناتك الأصلية لم تتغير..." "Checking the everyday data is as it was..."
$after = AllFingerprints
$after | ConvertTo-Json -Depth 4 | Set-Content -LiteralPath (Join-Path $checks "$stamp-after.json") -Encoding UTF8
$changes = @(Differences $before $after)
$report = Join-Path $checks "$stamp-report.txt"
$unreadable = @($after.Values | ForEach-Object { $_.Values } | Where-Object { $_ -like "*:unreadable" }).Count
if ($changes.Count -eq 0) {
    ("unchanged: the everyday data's {0} files as they were ({1}); unreadable files: {2}" -f (Count $after), $stamp, $unreadable) | Set-Content -LiteralPath $report -Encoding UTF8
    $summary = "بياناتك الأصلية كما هي ملفًا ملفًا ($(Count $after) ملفًا)."
} else {
    $changes | Set-Content -LiteralPath $report -Encoding UTF8
    $summary = "تنبيه: تغيّر $($changes.Count) ملفًا في بياناتك الأصلية أثناء التجربة. التفاصيل في:`n$report`nأرسلها لي قبل أي تشغيل آخر."
    $result = 3
}

# ---- 7. the lines translated during the trial, for review
$out = Join-Path $Root "new-translations.jsonl"
if ((Test-Path -LiteralPath $baseline) -and (Test-Path -LiteralPath $memoryNow)) {
    if ((Tool @("--fork-data", $Root, "--fork-new-translations", $baseline, $memoryNow, "--out", $out) "new-translations") -eq 0) {
        $n = @(Get-Content -LiteralPath $out | Where-Object { $_.Trim() }).Count
        $summary += "`n`nالترجمات الجديدة في التجربة: $n سطرًا، محفوظة للمراجعة في:`n$out`n(لم يُدمج شيء في ذاكرتك الأصلية.)"
    } else {
        $summary += "`n`nتعذّر حصر الترجمات الجديدة: التفاصيل في $checks"
    }
}
if ($result -eq 2) { $summary = "فشل الفحص الذاتي للعزل. التفاصيل في $checks`n`n" + $summary }
Tell $summary "Everyday data unchanged: $($changes.Count -eq 0). Report: $report" ($(if ($result -eq 0) { "info" } else { "warn" }))
exit $result
