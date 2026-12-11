# Pasang Hex (fork OpenRouter) untuk user ini: salin hex.exe dan hex.com ke
# %LOCALAPPDATA%\Programs\Hex OpenRouter, simpan API key OpenRouter, nyalain
# Labs > OpenRouter cloud transcription, bikin shortcut Start Menu, buka Hex,
# lalu pilih Qwen3-ASR 1.7B (OpenRouter) dengan bahasa Auto.
#
# Jalankan lewat Pasang-Hex.cmd (klik dua kali). Tidak butuh admin.
[CmdletBinding()]
param(
    # Lewati cek key ke OpenRouter (untuk tes tanpa internet).
    [switch]$SkipKeyCheck
)
$ErrorActionPreference = 'Stop'

$source = $PSScriptRoot
$dest = Join-Path $env:LOCALAPPDATA 'Programs\Hex OpenRouter'
$support = if ($env:HEX_APPLICATION_SUPPORT_DIR) { $env:HEX_APPLICATION_SUPPORT_DIR } else { Join-Path $env:APPDATA 'hex' }
$keyFile = Join-Path $support 'openrouter.key'
$model = 'openrouter_qwen3_asr_1_7b'

function Write-Step([string]$Text) { Write-Host ''; Write-Host "== $Text" -ForegroundColor Cyan }

foreach ($file in 'hex.exe', 'hex.com') {
    if (-not (Test-Path -LiteralPath (Join-Path $source $file))) {
        throw "$file gak ketemu di $source. Extract ZIP-nya dulu, jangan dijalanin langsung dari dalam ZIP."
    }
}

# Hex yang lagi jalan (resmi atau fork) harus ditutup dulu: dua-duanya pakai
# folder data yang sama dan cuma boleh jalan satu.
if (Get-Process -Name hex -ErrorAction SilentlyContinue) {
    Write-Step 'Hex lagi jalan, aku tutup dulu'
    & (Join-Path $source 'hex.com') quit | Out-Null
    Start-Sleep -Seconds 3
    if (Get-Process -Name hex -ErrorAction SilentlyContinue) {
        throw 'Hex masih jalan. Tutup Hex dulu (klik kanan ikonnya di tray > Quit), terus jalanin lagi Pasang-Hex.cmd.'
    }
}

Write-Step "Nyalin Hex ke $dest"
New-Item -ItemType Directory -Force $dest | Out-Null
foreach ($file in 'hex.exe', 'hex.com', 'LICENSE', 'THIRD_PARTY_NOTICES.md', 'BACA-DULU.txt') {
    $from = Join-Path $source $file
    if (Test-Path -LiteralPath $from) {
        Copy-Item -LiteralPath $from -Destination $dest -Force
        Unblock-File -LiteralPath (Join-Path $dest $file) -ErrorAction SilentlyContinue
    }
}
$hexExe = Join-Path $dest 'hex.exe'
$hexCom = Join-Path $dest 'hex.com'

Write-Step 'API key OpenRouter'
$existing = if (Test-Path -LiteralPath $keyFile) { (Get-Content -LiteralPath $keyFile -Raw).Trim() } else { '' }
$key = ''
if ($existing) {
    $answer = Read-Host 'Udah ada API key tersimpan. Pakai yang lama? (Y/n)'
    if ($answer -notmatch '^[nN]') { $key = $existing }
}
while (-not $key) {
    $secure = Read-Host 'Tempel API key OpenRouter kamu (sk-or-...), terus Enter' -AsSecureString
    $plain = [Runtime.InteropServices.Marshal]::PtrToStringBSTR([Runtime.InteropServices.Marshal]::SecureStringToBSTR($secure)).Trim()
    if ($plain -notmatch '^sk-or-') {
        Write-Host 'Itu kayaknya bukan API key OpenRouter (harusnya diawali sk-or-). Coba lagi ya.' -ForegroundColor Yellow
        continue
    }
    $key = $plain
}

if (-not $SkipKeyCheck) {
    try {
        $info = Invoke-RestMethod -Uri 'https://openrouter.ai/api/v1/key' -Headers @{ Authorization = "Bearer $key" } -TimeoutSec 20
        $limit = if ($null -ne $info.data.limit_remaining) { "sisa limit: `$$([math]::Round([double]$info.data.limit_remaining, 2))" } else { 'tanpa limit per key' }
        Write-Host "Key valid ($limit)." -ForegroundColor Green
    } catch {
        $status = $_.Exception.Response.StatusCode.value__
        if ($status -eq 401) { throw 'OpenRouter nolak key ini (401). Cek lagi key-nya di openrouter.ai/settings/keys.' }
        Write-Host "Gak bisa ngecek key ke OpenRouter sekarang ($($_.Exception.Message)). Lanjut aja." -ForegroundColor Yellow
    }
}

New-Item -ItemType Directory -Force $support | Out-Null
# ASCII tanpa BOM: Hex membaca file ini apa adanya.
[IO.File]::WriteAllText($keyFile, $key, [Text.Encoding]::ASCII)
Write-Host "Key disimpan di $keyFile"

Write-Step 'Nyalain Labs > OpenRouter cloud transcription'
& $hexCom labs on openrouter-cloud-transcription
if ($LASTEXITCODE -ne 0) { throw 'Gagal nyalain Labs OpenRouter.' }

Write-Step 'Bikin shortcut Start Menu'
$shortcutPath = Join-Path ([Environment]::GetFolderPath('Programs')) 'Hex (OpenRouter).lnk'
$shell = New-Object -ComObject WScript.Shell
$shortcut = $shell.CreateShortcut($shortcutPath)
$shortcut.TargetPath = $hexExe
$shortcut.Arguments = 'app'
$shortcut.WorkingDirectory = $env:USERPROFILE
$shortcut.Description = 'Hex dengan dikte cloud lewat OpenRouter'
$shortcut.Save()

Write-Step 'Buka Hex dan pilih Qwen3-ASR 1.7B (OpenRouter), bahasa Auto'
& $hexCom start
if ($LASTEXITCODE -ne 0) { throw 'Hex gak mau kebuka. Coba buka manual dari Start Menu: Hex (OpenRouter).' }
& $hexCom model use $model --language auto
if ($LASTEXITCODE -ne 0) { throw "Hex kebuka, tapi model belum kepilih. Pilih manual di Hex: Qwen3-ASR 1.7B (OpenRouter)." }

Write-Host ''
Write-Host 'Beres! Hex udah jalan pakai Qwen3-ASR 1.7B lewat OpenRouter.' -ForegroundColor Green
Write-Host 'Tahan shortcut dikte (lihat di jendela Hex), ngomong, lepas, teksnya langsung ke-paste.'
Write-Host 'Lain kali buka dari Start Menu: Hex (OpenRouter).'
