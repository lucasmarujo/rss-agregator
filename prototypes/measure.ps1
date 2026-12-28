# Mede um protótipo como manda a etapa 1 do PLANEJAMENTO.md:
# 3 rodadas, 2 minutos de espera e 10 minutos parado, com a pílula visível.
param(
    [Parameter(Mandatory)][string]$Exe,
    [int]$Rounds = 3,
    [int]$WaitSeconds = 120,
    [int]$MeasureSeconds = 600
)

$ErrorActionPreference = 'Stop'

Add-Type @'
using System;
using System.Runtime.InteropServices;
using System.Text;

public static class PillWindow {
    delegate bool Visitor(IntPtr window, IntPtr data);
    [DllImport("user32.dll")] static extern bool EnumWindows(Visitor visitor, IntPtr data);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr window, out uint process);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr window);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    static extern int GetWindowText(IntPtr window, StringBuilder text, int size);

    public static bool IsVisible(int process) {
        bool found = false;
        EnumWindows((window, data) => {
            uint owner;
            GetWindowThreadProcessId(window, out owner);
            if (owner != process || !IsWindowVisible(window)) return true;
            var title = new StringBuilder(64);
            GetWindowText(window, title, title.Capacity);
            found = title.ToString() == "Wave Tech";
            return !found;
        }, IntPtr.Zero);
        return found;
    }
}
'@

# O programa e todos os processos que ele abriu, como os do WebView2 no Tauri.
function Get-ProcessTree([Diagnostics.Process]$Root) {
    $all = Get-CimInstance Win32_Process -Property ProcessId, ParentProcessId, CreationDate
    $ids = New-Object Collections.Generic.List[int]
    $ids.Add($Root.Id)
    for ($i = 0; $i -lt $ids.Count; $i++) {
        foreach ($item in $all) {
            # O Windows reaproveita números: um filho nunca é mais velho que o programa.
            if ($item.ParentProcessId -eq $ids[$i] -and -not $ids.Contains($item.ProcessId) -and
                $item.CreationDate -ge $Root.StartTime.AddSeconds(-1)) {
                $ids.Add($item.ProcessId)
            }
        }
    }
    Get-Process -Id $ids -ErrorAction SilentlyContinue
}

function Get-Median([double[]]$Values) {
    $sorted = @($Values | Sort-Object)
    $middle = [math]::Floor($sorted.Count / 2)
    if ($sorted.Count % 2) { $sorted[$middle] } else { ($sorted[$middle - 1] + $sorted[$middle]) / 2 }
}

function Measure-Round([string]$Path) {
    $clock = [Diagnostics.Stopwatch]::StartNew()
    $program = Start-Process $Path -PassThru
    try {
        while (-not [PillWindow]::IsVisible($program.Id)) {
            if ($program.HasExited) { throw 'O programa fechou antes de mostrar a pílula.' }
            if ($clock.Elapsed.TotalSeconds -gt 30) { throw 'A pílula não apareceu em 30 segundos.' }
            Start-Sleep -Milliseconds 5
        }
        $opening = $clock.Elapsed.TotalSeconds

        Start-Sleep -Seconds $WaitSeconds

        $before = @{}
        foreach ($item in Get-ProcessTree $program) { $before[$item.Id] = $item.TotalProcessorTime.TotalSeconds }
        $latest = $before.Clone()
        $memory = @()
        $clock.Restart()
        do {
            $left = $MeasureSeconds - $clock.Elapsed.TotalSeconds
            Start-Sleep -Milliseconds ([math]::Max(0, [math]::Min(10, $left) * 1000))
            if ($program.HasExited) { throw 'O programa fechou durante a medição.' }
            $elapsed = $clock.Elapsed.TotalSeconds
            $tree = @(Get-ProcessTree $program)
            foreach ($item in $tree) { $latest[$item.Id] = $item.TotalProcessorTime.TotalSeconds }
            $memory += ($tree | Measure-Object PrivateMemorySize64 -Sum).Sum / 1MB
        } while ($clock.Elapsed.TotalSeconds -lt $MeasureSeconds)

        $used = 0
        foreach ($id in $latest.Keys) { $used += $latest[$id] - [double]$before[$id] }
        [pscustomobject]@{
            Opening   = $opening
            Memory    = ($memory | Measure-Object -Average).Average
            Peak      = ($memory | Measure-Object -Maximum).Maximum
            Cpu       = 100 * $used / $elapsed / [Environment]::ProcessorCount
            Processes = $tree.Count
        }
    }
    finally {
        if (-not $program.HasExited) { Get-ProcessTree $program | Stop-Process -Force -ErrorAction SilentlyContinue }
    }
}

$path = (Resolve-Path $Exe).Path
$name = [IO.Path]::GetFileNameWithoutExtension($path)
if (Get-Process $name -ErrorAction SilentlyContinue) {
    throw "Feche o programa antes de medir: Stop-Process -Name $name"
}

$results = foreach ($round in 1..$Rounds) {
    Write-Host "Rodada $round de ${Rounds}: $($WaitSeconds + $MeasureSeconds) segundos. Não mexa na pílula."
    $result = Measure-Round $path
    Write-Host ('  abertura {0:N2} s, memória {1:N1} MB (pico {2:N1}), CPU {3:N3}%, processos {4}' -f
        $result.Opening, $result.Memory, $result.Peak, $result.Cpu, $result.Processes)
    $result
}

$opening = Get-Median $results.Opening
$memory = Get-Median $results.Memory
$cpu = Get-Median $results.Cpu
function Get-Verdict([bool]$Passed) { if ($Passed) { 'passa' } else { 'NÃO passa' } }

Write-Host "`nMediana de $Rounds rodadas: $name"
Write-Host ('  Memória   {0:N1} MB  (até 60)          {1}' -f $memory, (Get-Verdict ($memory -le 60)))
Write-Host ('  CPU       {0:N3}%   (até 0,5)         {1}' -f $cpu, (Get-Verdict ($cpu -le 0.5)))
Write-Host ('  Abertura  {0:N2} s   (menos de 1)      {1}' -f $opening, (Get-Verdict ($opening -lt 1)))
