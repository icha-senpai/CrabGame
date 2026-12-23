param(
    [Parameter(Mandatory)][uint16]$Port,
    [Parameter(Mandatory)][ValidatePattern('^parity-[a-z0-9-]+$')][string]$Database,
    [string]$DesktopPath = (Join-Path $PSScriptRoot '../remake/target/debug/crabgame-desktop.exe'),
    [string]$CaptureDirectory,
    [ValidateSet('Full', 'Rebirth', 'Recap', 'GuildNews', 'Realm', 'Company', 'Hero', 'Creator')][string]$Scenario = 'Full',
    [switch]$CheckOfflineRecap,
    [switch]$CreatorCapturesOnly
)

# An interactive Windows desktop is required. Together with the in-memory module this
# opens a disposable anonymous hero; it does not load the user's existing identity.
$ErrorActionPreference = 'Stop'
if ($CreatorCapturesOnly -and ($Scenario -ne 'Creator' -or !$CaptureDirectory)) {
    throw '-CreatorCapturesOnly requires -Scenario Creator and -CaptureDirectory.'
}
if ($Scenario -eq 'Rebirth' -and $Database -ne 'parity-rebirth-ui') {
    throw 'The Rebirth scenario requires the disposable parity-rebirth-ui fixture database.'
}
if ($Scenario -eq 'Recap' -and $Database -ne 'parity-recap-ui') {
    throw 'The Recap scenario requires the disposable parity-recap-ui fixture database.'
}
if ($Scenario -eq 'GuildNews' -and $Database -ne 'parity-guild-news-ui') {
    throw 'The GuildNews scenario requires the disposable parity-guild-news-ui fixture database.'
}
if ($Scenario -eq 'Realm' -and $Database -ne 'parity-realm-ui') {
    throw 'The Realm scenario requires the disposable parity-realm-ui fixture database.'
}
if ($Scenario -eq 'Company' -and $Database -ne 'parity-company-ui') {
    throw 'The Company scenario requires the disposable parity-company-ui fixture database.'
}
if ($Scenario -eq 'Hero' -and $Database -ne 'parity-hero-ui') {
    throw 'The Hero scenario requires the disposable parity-hero-ui fixture database.'
}
if ($Scenario -eq 'Creator' -and $Database -ne 'parity-creator') {
    throw 'The Creator scenario requires the disposable parity-creator database.'
}
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
if ($CaptureDirectory) {
    Add-Type -AssemblyName System.Drawing
    New-Item -ItemType Directory -Force $CaptureDirectory | Out-Null
}
$savedPort = $env:CRABGAME_PORT
$savedDb = $env:CRABGAME_DATABASE
$savedEphemeral = $env:CRABGAME_EPHEMERAL
$env:CRABGAME_PORT = "$Port"
$env:CRABGAME_DATABASE = $Database
$env:CRABGAME_EPHEMERAL = '1'
$client = $null
$creatorLayout = [ordered]@{}
$startOptions = @{}
if ($CaptureDirectory) {
    $startOptions.RedirectStandardError = Join-Path $CaptureDirectory 'client-stderr.log'
    $startOptions.RedirectStandardOutput = Join-Path $CaptureDirectory 'client-stdout.log'
}
try {
    $client = Start-Process -FilePath (Resolve-Path -LiteralPath $DesktopPath) -PassThru @startOptions
} finally {
    $env:CRABGAME_PORT = $savedPort
    $env:CRABGAME_DATABASE = $savedDb
    $env:CRABGAME_EPHEMERAL = $savedEphemeral
}
function Root {
    $client.Refresh()
    if ($client.HasExited) { throw "Native window exited ($($client.ExitCode))." }
    if ($client.MainWindowHandle -ne 0) {
        [Windows.Automation.AutomationElement]::FromHandle($client.MainWindowHandle)
    }
}
function Find-Control([string]$Name, [switch]$Prefix) {
    $root = Root
    if ($root) {
        if ($Prefix) {
            foreach ($control in $root.FindAll([Windows.Automation.TreeScope]::Descendants, [Windows.Automation.Condition]::TrueCondition)) {
                if ($control.Current.Name.StartsWith($Name)) { return $control }
            }
            return
        }
        $root.FindFirst([Windows.Automation.TreeScope]::Descendants,
            [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::NameProperty, $Name))
    }
}
function Initialize-GameInput {
    if (-not ('CrabgameSmoke.Wheel' -as [type])) {
        Add-Type @'
using System;
using System.Runtime.InteropServices;
namespace CrabgameSmoke {
    public static class Wheel {
        [DllImport("user32.dll")]
        public static extern bool PostMessage(IntPtr window, uint message, IntPtr wParam, IntPtr lParam);
        [DllImport("user32.dll")]
        public static extern uint MapVirtualKey(uint code, uint mapType);
        [DllImport("user32.dll")]
        private static extern bool GetClientRect(IntPtr window, out Rect rect);
        [DllImport("user32.dll")]
        private static extern bool GetWindowRect(IntPtr window, out Rect rect);
        [DllImport("user32.dll")]
        private static extern bool ScreenToClient(IntPtr window, ref Point point);
        [DllImport("user32.dll")]
        private static extern bool ClientToScreen(IntPtr window, ref Point point);
        [DllImport("user32.dll")]
        private static extern bool SetWindowPos(IntPtr window, IntPtr after, int x, int y, int width, int height, uint flags);
        [DllImport("user32.dll")]
        public static extern uint GetDpiForWindow(IntPtr window);
        [DllImport("user32.dll")]
        public static extern IntPtr GetForegroundWindow();
        [StructLayout(LayoutKind.Sequential)]
        private struct Rect { public int Left, Top, Right, Bottom; }
        [StructLayout(LayoutKind.Sequential)]
        private struct Point { public int X, Y; }

        public static bool Hover(IntPtr window, int x, int y) {
            var point = new Point { X = x, Y = y };
            if (!ScreenToClient(window, ref point)) return false;
            return PostMessage(window, 0x0200, IntPtr.Zero,
                (IntPtr)((point.Y & 65535) * 65536L + (point.X & 65535)));
        }

        public static int[] ClientSize(IntPtr window) {
            Rect rect;
            if (!GetClientRect(window, out rect)) throw new InvalidOperationException("Could not measure the game client area.");
            return new[] { rect.Right - rect.Left, rect.Bottom - rect.Top };
        }
        public static int[] ClientOrigin(IntPtr window) {
            var point = new Point();
            if (!ClientToScreen(window, ref point)) throw new InvalidOperationException("Could not locate the game client area.");
            return new[] { point.X, point.Y };
        }
        public static bool ResizeClient(IntPtr window, int width, int height) {
            Rect outer;
            var current = ClientSize(window);
            return GetWindowRect(window, out outer) && SetWindowPos(window, IntPtr.Zero, 0, 0,
                width + outer.Right - outer.Left - current[0], height + outer.Bottom - outer.Top - current[1], 0x16);
        }
    }
}
'@
    }
}
function Send-GameMessage([uint32]$Message, [IntPtr]$WParam, [IntPtr]$LParam) {
    Initialize-GameInput
    if (![CrabgameSmoke.Wheel]::PostMessage($client.MainWindowHandle, $Message, $WParam, $LParam)) {
        throw 'Could not send input to the disposable desktop window.'
    }
}
function Scroll-Game([int]$Delta) {
    $bounds = (Root).Current.BoundingRectangle
    $x = [int]($bounds.Left + $bounds.Width * 0.65)
    $y = [int]($bounds.Top + $bounds.Height * 0.65)
    $position = [IntPtr]([long]($y -band 65535) * 65536 + ($x -band 65535))
    $wheel = [IntPtr]([long]($Delta -band 65535) * 65536)
    Send-GameMessage 0x020A $wheel $position
    Start-Sleep -Milliseconds 500
}
function Press-GameKey([int]$Key, [int]$DelayMs = 550, [switch]$Shift) {
    # Send the physical scan as well as the virtual key; GPUI derives printable
    # bindings from both. Key-up includes the repeat/transition bits.
    Initialize-GameInput
    $scan = [long][CrabgameSmoke.Wheel]::MapVirtualKey([uint32]$Key, 0)
    $down = 1 -bor ($scan -shl 16)
    if ($Shift) {
        if ([CrabgameSmoke.Wheel]::GetForegroundWindow() -ne $client.MainWindowHandle) {
            throw 'The disposable game window lost foreground focus during Shift+Tab.'
        }
        [Windows.Forms.SendKeys]::SendWait('+{TAB}')
    } else {
        Send-GameMessage 0x0100 ([IntPtr]$Key) ([IntPtr]$down)
        Send-GameMessage 0x0101 ([IntPtr]$Key) ([IntPtr]($down -bor 3221225472))
    }
    Start-Sleep -Milliseconds $DelayMs
}
function Invoke-Control([string]$Name, [switch]$Prefix) {
    $limit = [DateTime]::UtcNow.AddSeconds(7)
    do {
        $root = Root
        if ($root) {
            $matches = if ($Prefix) {
                $root.FindAll([Windows.Automation.TreeScope]::Descendants, [Windows.Automation.Condition]::TrueCondition) |
                    Where-Object { $_.Current.Name.StartsWith($Name) }
            } else {
                $query = [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::NameProperty, $Name)
                $root.FindAll([Windows.Automation.TreeScope]::Descendants, $query)
            }
            # Prefer the top bar over duplicate links in a clipped scroll view.
            foreach ($el in ($matches | Sort-Object { $_.Current.BoundingRectangle.Top })) {
                $pattern = $null
                $bounds = $el.Current.BoundingRectangle
                if ($el.Current.IsOffscreen -or $bounds.IsEmpty) { continue }
                if ($el.TryGetCurrentPattern([Windows.Automation.InvokePattern]::Pattern, [ref]$pattern)) {
                    $pattern.Invoke()
                } elseif ($el.TryGetCurrentPattern([Windows.Automation.TogglePattern]::Pattern, [ref]$pattern)) {
                    $pattern.Toggle()
                } else { continue }
                Write-Output "Invoked $Name"
                Start-Sleep -Milliseconds 420
                return
            }
        }
        Start-Sleep -Milliseconds 120
    } while ([DateTime]::UtcNow -lt $limit)
    throw "Could not invoke '$Name'."
}
function Type-GameText([string]$Field, [string]$Text) {
    $inputField = Find-Control $Field
    if (!$inputField -or $inputField.Current.IsOffscreen) { throw "Could not focus '$Field'." }
    $inputField.SetFocus()
    Start-Sleep -Milliseconds 250
    foreach ($character in $Text.ToCharArray()) {
        Send-GameMessage 0x0102 ([IntPtr][int]$character) ([IntPtr]1)
    }
    Start-Sleep -Milliseconds 420
}
function Capture([string]$Name) {
    if (!$CaptureDirectory) { return }
    $limit = [DateTime]::UtcNow.AddSeconds(5)
    do {
        $root = Root
        $bounds = if ($root) { $root.Current.BoundingRectangle }
        if ($bounds -and !$bounds.IsEmpty -and $bounds.Width -gt 0 -and $bounds.Height -gt 0) { break }
        Start-Sleep -Milliseconds 120
    } while ([DateTime]::UtcNow -lt $limit)
    if (!$bounds -or $bounds.IsEmpty -or $bounds.Width -le 0 -or $bounds.Height -le 0) {
        throw "The window has no capture bounds for '$Name'."
    }
    if ($Scenario -eq 'Creator' -and $Name.StartsWith('creator-')) {
        Initialize-GameInput
        $origin = [CrabgameSmoke.Wheel]::ClientOrigin($client.MainWindowHandle)
        $size = [CrabgameSmoke.Wheel]::ClientSize($client.MainWindowHandle)
        $bounds = [Windows.Rect]::new($origin[0], $origin[1], $size[0], $size[1])
        if ($Name -notlike '*-tooltip' -and $Name -notlike '*-keyboard') {
            if (![CrabgameSmoke.Wheel]::Hover($client.MainWindowHandle, ($origin[0] + 1), ($origin[1] + 1))) {
                throw "Could not clear hover before capture '$Name'."
            }
            Start-Sleep -Milliseconds 150
        }
        $scale = [CrabgameSmoke.Wheel]::GetDpiForWindow($client.MainWindowHandle) / 96
        $layout = [ordered]@{ width = $size[0] / $scale; height = $size[1] / $scale }
        foreach ($key in 'wizard', 'character sheet') {
            $control = Find-Control "Creator $key"
            if (!$control) { throw "Creator $key is missing from the layout capture." }
            $rect = $control.Current.BoundingRectangle
            $layout[$key.Replace('character ', '')] = [ordered]@{
                x = ($rect.X - $origin[0]) / $scale; y = ($rect.Y - $origin[1]) / $scale
                width = $rect.Width / $scale; height = $rect.Height / $scale
            }
        }
        $creatorLayout[$Name] = $layout
        $creatorLayout | ConvertTo-Json -Depth 5 | Set-Content (Join-Path $CaptureDirectory 'creator-layout.json')
    }
    $image = [Drawing.Bitmap]::new([int]$bounds.Width, [int]$bounds.Height)
    $graphics = [Drawing.Graphics]::FromImage($image)
    try {
        $graphics.CopyFromScreen([int]$bounds.X, [int]$bounds.Y, 0, 0, $image.Size)
        $image.Save((Join-Path $CaptureDirectory "$Name.png"), [Drawing.Imaging.ImageFormat]::Png)
    } finally {
        $graphics.Dispose()
        $image.Dispose()
    }
}
function Assert-Control([string]$Name, [switch]$Prefix, [int]$TimeoutSec = 5) {
    $limit = [DateTime]::UtcNow.AddSeconds($TimeoutSec)
    do {
        if (Find-Control $Name -Prefix:$Prefix) { return }
        Start-Sleep -Milliseconds 120
    } while ([DateTime]::UtcNow -lt $limit)
    throw "Expected '$Name' in the native window."
}
function Invoke-ScrolledControl([string]$Name, [int]$Delta) {
    for ($i = 0; $i -lt 16; $i++) {
        $control = Find-Control $Name
        if ($control -and !$control.Current.IsOffscreen) {
            $bounds = $control.Current.BoundingRectangle
            $window = (Root).Current.BoundingRectangle
            $middle = $bounds.Top + $bounds.Height / 2
            # UI Automation can report GPUI descendants clipped by the activity dock as onscreen.
            $bottom = $window.Bottom - 12
            $stop = Find-Control 'Stop activity'
            if ($stop -and !$stop.Current.BoundingRectangle.IsEmpty) {
                $bottom = [Math]::Min($bottom, $stop.Current.BoundingRectangle.Top - 12)
            }
            if (!$bounds.IsEmpty -and $middle -gt ($window.Top + 150) -and $middle -lt $bottom) {
                Invoke-Control $Name
                return
            }
        }
        Scroll-Game $Delta
    }
    throw "Could not scroll '$Name' into view."
}
function Test-UnlockedRebirth {
    $before = '0 Aether shards · 0 earned · 5 lives completed'
    $after = '79 Aether shards · 79 earned · 6 lives completed'
    $review = 'This cannot be undone. This life ends and earns 79 Aether shards. The next life starts as Dwarf with Sleepless.'

    Invoke-Control 'ADVENTURE     −'
    Invoke-Control 'Ascension'
    Assert-Control $before
    Assert-Control '+79 Aether shards'
    Invoke-ScrolledControl 'Slot 1 · Empty' -240
    Scroll-Game -240
    Type-GameText 'Search mementos' 'IRON BAR'
    if (Find-Control 'Bronze bar ×10') { throw 'Memento search did not hide another bag item.' }
    Invoke-ScrolledControl 'Iron bar ×1000' -240
    Assert-Control 'Slot 1 · Iron bar ×1000'
    Invoke-ScrolledControl 'Dwarf' -240
    Invoke-ScrolledControl 'Choose trial: Sleepless' -240
    Invoke-ScrolledControl 'Ascend' 240
    Assert-Control 'Start a new life?'
    Assert-Control $review -Prefix
    Capture 'rebirth-unlocked-review'
    Invoke-Control 'Cancel'
    Assert-Control $before
    if (Find-Control 'Start a new life?') { throw 'Cancel left the rebirth confirmation open.' }

    Invoke-Control 'Ascend'
    Assert-Control $review -Prefix
    Invoke-Control 'Confirm'
    Assert-Control 'Edit appearance'
    Assert-Control 'Dismiss: Reborn. Gained 79 Aether shards.'
    Capture 'rebirth-unlocked-hero'
    Invoke-Control 'Dismiss: Reborn. Gained 79 Aether shards.'

    Invoke-Control 'Ascension'
    Assert-Control $after
    if (Find-Control 'Ascend') { throw 'The new life still qualifies for the same rebirth.' }
    Invoke-Control 'Life record'
    Assert-Control 'Current life 7 · Dwarf'
    Assert-Control 'Active trial: Sleepless'
    Assert-Control 'Life 6 · Human'
    Assert-Control 'Trial completed: Fasting'
    Assert-Control '79 Aether shards earned'
    Capture 'rebirth-unlocked-life-record'

    Invoke-Control 'Inventory'
    Assert-Control 'Iron bar ×1000'
    Invoke-Control 'Settings'
    Invoke-Control 'Save and return to title'
    Invoke-Control 'Continue'
    Invoke-Control 'Ascension'
    Assert-Control $after
    if (Find-Control 'Dismiss: Reborn. Gained 79 Aether shards.') { throw 'Reopen replayed the rebirth alert.' }
    Invoke-Control 'Life record'
    Assert-Control 'Current life 7 · Dwarf'
    Assert-Control 'Active trial: Sleepless'
    Assert-Control 'Life 6 · Human'
    Assert-Control '79 Aether shards earned'
    if (Find-Control 'Life 7 · Dwarf') { throw 'Reopen recorded an extra finished life.' }
    Invoke-Control 'Inventory'
    Assert-Control 'Iron bar ×1000'
}
function Test-OfflineMoments {
    Invoke-Control 'Start Copper rock'
    Invoke-Control 'Settings'
    Invoke-Control 'Save and return to title'
    Start-Sleep -Seconds 61
    Invoke-Control 'Continue'
    Assert-Control 'Notable moments'
    Assert-Control 'Achievement: Tireless 100. +50 gold.'
    Capture 'offline-moments'
    Invoke-Control 'Continue after recap'
    if (Find-Control 'Dismiss: Achievement: Tireless 100.') {
        throw 'The offline achievement replayed as a live alert.'
    }
    Invoke-Control 'Settings'
    Invoke-Control 'Save and return to title'
    Invoke-Control 'Continue'
    Assert-Control 'Settings'
    if ((Find-Control 'Continue after recap') -or (Find-Control 'Dismiss: Achievement: Tireless 100.')) {
        throw 'The recap or achievement replayed on an immediate reopen.'
    }
}
function Assert-GuildNewsFixture {
    Assert-Control 'Defector Two, formerly of ' -Prefix
    $news = (Root).FindAll([Windows.Automation.TreeScope]::Descendants, [Windows.Automation.Condition]::TrueCondition)
    if (!($news | Where-Object { $_.Current.Name -like '*landed a league deal: +295 renown.' })) {
        throw 'The recorded league deal did not appear in Guild news.'
    }
}
function Open-GuildNews {
    Invoke-Control 'Search'
    Type-GameText 'Search query' 'GUILDS'
    Invoke-Control 'Guilds · Page'
    Invoke-Control 'Guild news'
}
function Test-GuildNews {
    Open-GuildNews
    Assert-GuildNewsFixture
    Capture 'guild-news'
    Invoke-Control 'Settings'
    Invoke-Control 'Save and return to title'
    Invoke-Control 'Continue'
    Open-GuildNews
    Assert-GuildNewsFixture
}
function Open-Meadow {
    Invoke-Control 'Search'
    Type-GameText 'Search query' 'DAWN MEADOWS'
    Invoke-Control 'Dawn Meadows · Region'
}
function Test-Realm {
    Open-Meadow
    Assert-Control 'Threat: Calm' -Prefix
    Assert-Control 'Bounty: ' -Prefix
    Capture 'realm-bounty'
    Invoke-ScrolledControl 'Fight: Chicken' -240
    Assert-Control 'Dismiss: Dawn Meadows cleansed.' -Prefix -TimeoutSec 16
    if (Find-Control 'Bounty: ' -Prefix) { throw 'The bounty stayed available after the cleanse.' }
    Capture 'realm-cleansed'
    Invoke-ScrolledControl 'Stop fight: Chicken' -240
    Invoke-Control 'Settings'
    Invoke-Control 'Save and return to title'
    Invoke-Control 'Continue'
    Open-Meadow
    Assert-Control 'Threat: Calm' -Prefix
    if ((Find-Control 'Bounty: ' -Prefix) -or (Find-Control 'Dismiss: Dawn Meadows cleansed.' -Prefix)) {
        throw 'The bounty or cleanse alert replayed after reopening.'
    }
}
function Check-CreatorTooltip([string]$Target, [string]$Title, [string]$Detail, [string]$CaptureName) {
    Assert-Control $Target
    $control = Find-Control $Target
    $bounds = $control.Current.BoundingRectangle
    if ($bounds.IsEmpty -or ![CrabgameSmoke.Wheel]::Hover($client.MainWindowHandle,
            [int]($bounds.Left + $bounds.Width / 2), [int]($bounds.Top + $bounds.Height / 2))) {
        throw "Could not hover '$Target'."
    }
    Assert-Control "Tooltip: $Title" -Prefix
    if ($Detail -and (Find-Control "Tooltip: $Title" -Prefix).Current.Name -notlike "*$Detail*") {
        throw "Tooltip for '$Target' did not contain '$Detail'."
    }
    Capture $CaptureName
    $window = (Root).Current.BoundingRectangle
    if (![CrabgameSmoke.Wheel]::Hover($client.MainWindowHandle, [int]($window.Left + 40), [int]($window.Top + 87))) {
        throw "Could not move away from '$Target'."
    }
    Start-Sleep -Milliseconds 550
    if (Find-Control "Tooltip: $Title" -Prefix) { throw "Tooltip for '$Target' did not dismiss." }
}
function Wait-CreatorFocus([string]$Expected, [string]$Action) {
    $limit = [DateTime]::UtcNow.AddSeconds(2)
    do {
        if ([CrabgameSmoke.Wheel]::GetForegroundWindow() -ne $client.MainWindowHandle) {
            throw 'The disposable game window lost foreground focus during the Creator keyboard check.'
        }
        $actual = [Windows.Automation.AutomationElement]::FocusedElement.Current.Name
        if ($actual -eq $Expected) { return }
        Start-Sleep -Milliseconds 50
    } while ([DateTime]::UtcNow -lt $limit)
    throw "$Action reached '$actual'; expected '$Expected'."
}
function Assert-CreatorTabOrder([string]$Start, [string[]]$Expected) {
    Assert-Control $Start
    (Find-Control $Start).SetFocus()
    Start-Sleep -Milliseconds 180
    foreach ($name in $Expected) {
        Press-GameKey 0x09 140
        Wait-CreatorFocus $name "Tab from '$Start'"
    }
    if ($Expected.Length -gt 1) {
        Press-GameKey 0x09 180 -Shift
        Wait-CreatorFocus $Expected[-2] 'Shift+Tab'
        # Leave focus on the last control for callers that activate it next.
        Press-GameKey 0x09 140
        Wait-CreatorFocus $Expected[-1] 'Tab after Shift+Tab'
    }
}
function Assert-CreatorInViewport([string]$Name) {
    Assert-Control $Name
    $bounds = (Find-Control $Name).Current.BoundingRectangle
    $window = $client.MainWindowHandle
    $top = [CrabgameSmoke.Wheel]::ClientOrigin($window)[1]
    $bottom = $top + [CrabgameSmoke.Wheel]::ClientSize($window)[1]
    if ($bounds.IsEmpty -or $bounds.Top -lt $top -or $bounds.Bottom -gt $bottom) {
        throw "'$Name' is outside the creator client viewport."
    }
}
function Test-Creator {
    Initialize-GameInput
    $hwnd = $client.MainWindowHandle
    $size = [CrabgameSmoke.Wheel]::ClientSize($hwnd)
    $scale = [CrabgameSmoke.Wheel]::GetDpiForWindow($hwnd) / 96
    Add-Type -AssemblyName System.Windows.Forms
    $work = [Windows.Forms.Screen]::PrimaryScreen.WorkingArea
    if ($work.Width -ge (1600 * $scale + 20) -and $work.Height -ge (900 * $scale + 42)) {
        if ([Math]::Abs($size[0] / $scale - 1600) -gt 1 -or [Math]::Abs($size[1] / $scale - 900) -gt 1) {
            throw "First window client size is $($size[0]) × $($size[1]) at DPI scale $scale, not 1600 × 900 logical pixels."
        }
    }
    Write-Output "Creator launch client area: $($size[0]) × $($size[1]) at scale $scale."
    if ($CreatorCapturesOnly) { Write-Output 'Creator capture mode: Tab order and keyboard focus reveal are not being tested.' }

    Assert-Control 'Step 1 of 6: Class'
    Assert-Control 'Preview: Nameless'
    Check-CreatorTooltip 'Fury' '+5% melee damage per rank' '' 'creator-talent-tooltip'
    Check-CreatorTooltip 'Bronze sword ×1' 'Bronze sword' '6% crit chance' 'creator-kit-tooltip'
    Capture 'creator-class'
    if ($CreatorCapturesOnly) {
        Invoke-Control 'Artisan'
    } else {
        Assert-CreatorTabOrder 'Cancel' @('Step 1 of 6: Class', 'Warrior', 'Ranger', 'Mage', 'Artisan', 'Rogue', 'Paladin', 'Next')
        (Find-Control 'Artisan').SetFocus()
        Press-GameKey 0x20
    }
    Assert-Control 'Bronze bar ×10'
    if ($CreatorCapturesOnly) {
        Invoke-Control 'Next'
    } else {
        (Find-Control 'Next').SetFocus()
        Press-GameKey 0x0D
    }
    Assert-Control 'Step 2 of 6: Race'
    Invoke-Control 'Dwarf'
    Capture 'creator-race'
    if (!$CreatorCapturesOnly) {
        Assert-CreatorTabOrder 'Cancel' @('Step 2 of 6: Race', 'Human', 'Dwarf', 'Elf', 'Bogkin', 'Frostborn', 'Drakeborn', 'Starborn', 'Back', 'Next')
    }
    Invoke-ScrolledControl 'Next' -240
    Assert-Control 'Step 3 of 6: Appearance'
    Check-CreatorTooltip 'Random name' 'Random name' '' 'creator-name-tooltip'
    Type-GameText 'Hero name' 'A'
    Press-GameKey 0x0D # Enter must not advance for an invalid one-letter name.
    Assert-Control 'Step 3 of 6: Appearance'
    Type-GameText 'Hero name' 'rden'
    Assert-Control 'Preview: Arden'
    Invoke-Control 'Portrait 2'
    Invoke-Control 'Colour 3'
    Capture 'creator-appearance'
    $appearanceOrder = @('Random name') + @(1..16 | ForEach-Object { "Portrait $_" }) +
        @(1..12 | ForEach-Object { "Colour $_" }) + @('Back', 'Next')
    if ($CreatorCapturesOnly) {
        Invoke-ScrolledControl 'Next' -240
    } else {
        Assert-CreatorTabOrder 'Hero name' $appearanceOrder
        Type-GameText 'Hero name' ''
        Press-GameKey 0x0D
    }
    Assert-Control 'Step 4 of 6: Difficulty'
    if (!$CreatorCapturesOnly) {
        Assert-CreatorTabOrder 'Cancel' @('Step 4 of 6: Difficulty', 'Adventurer', 'Veteran', 'Hero', 'Legend', 'Back', 'Next')
    }
    Invoke-Control 'Hero'
    Capture 'creator-difficulty'
    Invoke-Control 'Next'
    Assert-Control 'Step 5 of 6: Origin'
    Check-CreatorTooltip 'Origin reward: Bronze bar ×6' 'Bronze bar' 'Sells for 8 gold' 'creator-origin-tooltip'
    Invoke-Control 'Child of the Forge'
    Capture 'creator-origin'
    if (!$CreatorCapturesOnly) {
        Assert-CreatorTabOrder 'Cancel' @('Step 5 of 6: Origin', 'Wanderer', 'Child of the Forge', 'Harbour-born', 'Street Orphan',
            'Observatory Apprentice', 'Valley Farmstead', 'Child of the Watch', 'Back', 'Next')
    }
    Invoke-ScrolledControl 'Next' -240
    Assert-Control 'Step 6 of 6: Begin'
    Assert-Control 'Guided tutorial: on'
    if ($CreatorCapturesOnly) {
        Invoke-Control 'Discover the menu little by little: on'
    } else {
        Assert-CreatorTabOrder 'Cancel' @('Step 6 of 6: Begin', 'Guided tutorial: on', 'Discover the menu little by little: on', 'Back', 'Begin the adventure')
        (Find-Control 'Discover the menu little by little: on').SetFocus()
        Press-GameKey 0x20 # Space operates the focused switch without toggling the other.
    }
    Assert-Control 'Guided tutorial: on'
    Assert-Control 'Discover the menu little by little: off'
    Invoke-Control 'Back'
    Assert-Control 'Step 5 of 6: Origin'
    Assert-Control 'Bronze bar ×16'
    Invoke-ScrolledControl 'Next' -240
    Assert-Control 'Discover the menu little by little: off'
    Capture 'creator-begin'
    if (![CrabgameSmoke.Wheel]::ResizeClient($hwnd, [int](880 * $scale), $size[1])) {
        throw 'Could not resize the disposable test window.'
    }
    Assert-Control 'Class details'
    Assert-Control 'Preview: Arden'
    Capture 'creator-narrow'
    if (!$CreatorCapturesOnly) {
        Assert-CreatorTabOrder 'Cancel' @('Class details')
        Press-GameKey 0x0D
        Assert-Control 'Bronze bar ×16'
        Press-GameKey 0x20
        if (Find-Control 'Bronze bar ×16') { throw 'Space did not close compact class details.' }
    }
    Invoke-ScrolledControl 'Back' -240
    $sheetTop = (Find-Control 'Creator character sheet').Current.BoundingRectangle.Top
    $wizardTop = (Find-Control 'Creator wizard').Current.BoundingRectangle.Top
    Scroll-Game -240
    $sheetMoved = $sheetTop - (Find-Control 'Creator character sheet').Current.BoundingRectangle.Top
    $wizardMoved = $wizardTop - (Find-Control 'Creator wizard').Current.BoundingRectangle.Top
    if ($sheetMoved -le 0 -or [Math]::Abs($sheetMoved - $wizardMoved) -gt 1) {
        throw 'The compact creator sheet and chooser did not scroll on the same page.'
    }
    Scroll-Game 1440
    if (!$CreatorCapturesOnly) {
        Assert-CreatorTabOrder 'Cancel' @('Class details', 'Step 5 of 6: Origin', 'Wanderer', 'Child of the Forge', 'Harbour-born',
            'Street Orphan', 'Observatory Apprentice', 'Valley Farmstead', 'Child of the Watch')
        Assert-CreatorInViewport 'Child of the Watch'
        Capture 'creator-narrow-keyboard'
        # Revisit Appearance at the minimum window height: the last swatch is
        # initially out of view, then must be visible after keyboard traversal.
        if (![CrabgameSmoke.Wheel]::ResizeClient($hwnd, [int](880 * $scale), [int](560 * $scale))) {
            throw 'Could not shrink the disposable test window.'
        }
        Press-GameKey 0x09
        Assert-CreatorInViewport 'Back'
        Press-GameKey 0x0D
        Invoke-ScrolledControl 'Back' -240
        Assert-CreatorTabOrder 'Hero name' $appearanceOrder[0..($appearanceOrder.Length - 3)]
        Assert-CreatorInViewport 'Colour 12'
        Capture 'creator-short-keyboard'
    }
    if (![CrabgameSmoke.Wheel]::ResizeClient($hwnd, $size[0], $size[1])) {
        throw 'Could not restore the disposable test window size.'
    }
    Scroll-Game 1440
    Invoke-Control 'Cancel'
    Assert-Control 'New Game'
    if (Find-Control 'Continue') { throw 'Cancel saved the draft before Begin.' }

    Invoke-Control 'Light'
    Invoke-Control 'New Game'
    Assert-Control 'Preview: Nameless'
    Capture 'creator-class-light'
    Invoke-Control 'Artisan'
    Invoke-Control 'Next'
    Invoke-ScrolledControl 'Next' -240
    Type-GameText 'Hero name' 'Arden'
    Capture 'creator-appearance-light'
    Invoke-Control 'Next'
    Invoke-Control 'Next'
    Invoke-Control 'Child of the Forge'
    Invoke-ScrolledControl 'Next' -240
    Invoke-Control 'Guided tutorial: on'
    Assert-Control 'Discover the menu little by little: on'
    Capture 'creator-begin-light'
    Invoke-Control 'Begin the adventure'
    Invoke-Control 'Continue'
    Assert-Control 'Arden'
    Assert-Control 'Start Copper rock'
    Invoke-Control 'Settings'
    Invoke-Control 'Save and return to title'
    Invoke-Control 'Continue'
    Assert-Control 'Arden'
    Press-GameKey 0x49
    Assert-Control 'Bronze bar ×16'
}
function Test-Hero {
    Press-GameKey 0x48 # H: the opening route is Mining.
    Assert-Control 'Overview'
    Capture 'hero-overview'
    Invoke-Control 'Hero card'
    Assert-Control 'Hero card preview'
    Assert-Control 'Save PNG'
    Assert-Control 'Copy image'
    Capture 'hero-share-card'
    Invoke-Control 'Close'
    Invoke-Control 'Attributes'
    Assert-Control '9 attribute points available'
    Invoke-ScrolledControl 'Add 5 to Strength' -240
    Assert-Control '4 attribute points available'
    Capture 'hero-attributes'
    Scroll-Game 960
    Invoke-Control 'Talents'
    Invoke-ScrolledControl 'Learn Diligence' -240
    Capture 'hero-talents'
    Scroll-Game 960
    Invoke-Control 'Attributes'
    Invoke-ScrolledControl 'Reset points · 2000 gold' -240
    Invoke-Control 'Cancel'
    Assert-Control '4 attribute points available'
    Invoke-ScrolledControl 'Reset points · 2000 gold' -240
    Invoke-Control 'Confirm'
    Assert-Control '9 attribute points available'

    Invoke-Control 'Search'
    Type-GameText 'Search query' 'COPPER ROCK'
    Invoke-Control 'Copper rock · Action'
    Invoke-ScrolledControl 'Start Copper rock' -240
    Assert-Control 'Stop activity'
    Press-GameKey 0x48 # H: Hero defaults to its Overview on entry.
    Assert-Control 'Unequip Pickaxe: ' -Prefix
    $unequip = (Find-Control 'Unequip Pickaxe: ' -Prefix).Current.Name
    Invoke-ScrolledControl $unequip -240
    if ((Find-Control 'Return ' -Prefix).Current.Name -notlike '*This will stop Copper rock.') {
        throw 'The busy-tool confirmation did not warn about the active mine.'
    }
    Invoke-Control 'Cancel'
    Assert-Control 'Stop activity'
    Invoke-ScrolledControl $unequip -240
    Invoke-Control 'Confirm'
    if (Find-Control 'Stop activity') { throw 'Mining continued after removing its pickaxe.' }
    Invoke-Control 'Settings'
    Invoke-Control 'Save and return to title'
    Invoke-Control 'Continue'
    Press-GameKey 0x48
    Assert-Control 'Overview'
    if (Find-Control $unequip) { throw 'The removed pickaxe was equipped again after reopening.' }
}
function Test-Company {
    Open-Meadow
    Assert-Control 'Party: 0 / 3 selected'
    Invoke-ScrolledControl 'Manage company' -240
    foreach ($role in 'Squire', 'Archer', 'Cleric') {
        $hire = 'Hire ' + $role + ' for '
        Assert-Control $hire -Prefix
        $offer = (Find-Control $hire -Prefix).Current.Name
        Invoke-ScrolledControl $offer -240
    }
    Assert-Control 'Party: 3 / 3 selected'
    Assert-Control '3 ready · 84 gold per encounter'
    Invoke-ScrolledControl 'Combat preparation' 480
    Assert-Control 'Party: 3 / 3 selected'
    Capture 'company-region'

    Invoke-ScrolledControl 'Fight: Chicken' -240
    Assert-Control 'Party waiting · Outdoor hunt'
    Scroll-Game 960
    Capture 'company-waiting'
    Invoke-ScrolledControl 'Fight: Goblin Warren' -240
    Assert-Control 'Party at your side'
    Scroll-Game 1200
    Capture 'company-deployed'

    Invoke-ScrolledControl 'Manage company' -240
    Assert-Control 'Remove from party: ' -Prefix
    $remove = (Find-Control 'Remove from party: ' -Prefix).Current.Name
    $add = $remove.Replace('Remove from party:', 'Add to party:')
    Invoke-ScrolledControl $remove -240
    Assert-Control 'Party: 2 / 3 selected'
    Assert-Control '2 ready · 56 gold per encounter'
    Assert-Control 'Party at your side'
    Assert-Control $add
    Invoke-Control 'Settings'
    Invoke-Control 'Save and return to title'
    Invoke-Control 'Continue'
    Open-Meadow
    Assert-Control 'Party: 2 / 3 selected'
}
try {
    Start-Sleep -Milliseconds 1100
    if ($Scenario -notin 'GuildNews', 'Realm', 'Company', 'Hero') { Invoke-Control 'Dark' }
    Capture 'title'
    Invoke-Control 'New Game'
    if ($Scenario -eq 'Creator') {
        Test-Creator
        Write-Output 'Native character creator scenario passed.'
        return
    }
    if ($Scenario -eq 'GuildNews') { Invoke-Control 'Warrior' } else { Invoke-Control 'Artisan' }
    Invoke-Control 'Next'
    Invoke-Control 'Next'
    Invoke-Control 'Random name'
    Invoke-Control 'Next'
    Invoke-Control 'Next'
    Invoke-Control 'Next'
    Invoke-Control 'Guided tutorial: on'
    Invoke-Control 'Discover the menu little by little: on'
    Invoke-Control 'Begin the adventure'
    Invoke-Control 'Continue'
    if ($Scenario -eq 'Rebirth') {
        Test-UnlockedRebirth
        Write-Output 'Native unlocked rebirth scenario passed.'
        return
    }
    if ($Scenario -eq 'Recap') {
        Test-OfflineMoments
        Write-Output 'Native offline moments scenario passed.'
        return
    }
    if ($Scenario -eq 'GuildNews') {
        Test-GuildNews
        Write-Output 'Native guild news scenario passed.'
        return
    }
    if ($Scenario -eq 'Realm') {
        Test-Realm
        Write-Output 'Native realm cleansing scenario passed.'
        return
    }
    if ($Scenario -eq 'Company') {
        Test-Company
        Write-Output 'Native company scenario passed.'
        return
    }
    if ($Scenario -eq 'Hero') {
        Test-Hero
        Write-Output 'Native Hero scenario passed.'
        return
    }
    Invoke-Control 'Start Copper rock'
    Start-Sleep -Milliseconds 3700
    Invoke-Control 'Stop activity'
    Press-GameKey 0x49 # I: inventory
    Invoke-Control 'Copper ore ×1'
    Invoke-Control 'Lock'
    if (!(Find-Control 'Unlock')) { throw 'The selected inventory stack did not lock.' }
    Invoke-Control 'Unlock'
    Capture 'inventory'
    Invoke-Control 'Copper rock · Mining 1'
    Scroll-Game 960 # The exact source jumps to the card, below its filters.
    Invoke-Control 'Technique: rich veins'
    Invoke-Control 'Technique: rich veins'
    Invoke-Control 'List'
    Invoke-Control 'Locked'
    if (Find-Control 'Start Copper rock') { throw 'The Locked filter still shows the level-one copper action.' }
    Press-GameKey 0xBF # OEM slash: search
    foreach ($character in 'COPPER ROCK'.ToCharArray()) {
        Send-GameMessage 0x0102 ([IntPtr][int]$character) ([IntPtr]1)
    }
    Start-Sleep -Milliseconds 350
    Press-GameKey 13
    $copper = Find-Control 'Start Copper rock'
    if (!$copper -or $copper.Current.IsOffscreen) { throw 'Search did not reveal an action hidden by a filter.' }
    Capture 'skill-list'
    Invoke-Control 'Start Copper rock'
    Invoke-Control 'Queue Copper rock ×5'
    Invoke-Control 'Queue Copper rock ×5'
    Invoke-Control 'Queue (2)'
    Invoke-Control 'Move Copper rock up'
    Invoke-Control 'Clear waiting batches'
    Invoke-Control 'Close queue'
    Press-GameKey 0x49
    Press-GameKey 0x41 # A: back to the current activity
    if (!(Find-Control 'Stop Copper rock')) { throw 'The current-activity shortcut did not return to mining.' }
    Invoke-Control 'Stop activity'
    Invoke-Control 'Compendium'
    Invoke-Control 'Items'
    Capture 'compendium'
    Invoke-Control 'Masterworks'
    Invoke-Control 'Inventory'
    Invoke-Control 'ADVENTURE     −'
    Invoke-Control 'PROGRESS     −'
    Invoke-Control 'Shop'
    Invoke-Control 'Lowest price'
    Type-GameText 'Search shop shelves' 'POTATO'
    if (Find-Control 'Purchase quantity for Bronze sword') { throw 'The shelf search did not filter out other offers.' }
    Type-GameText 'Purchase quantity for Potato seed' '2'
    Invoke-Control 'Buy 2 × Potato seed · 10 gold'
    if (!(Find-Control 'Bought 2 × Potato seed.')) { throw 'The completed purchase did not show a receipt.' }
    Capture 'live-purchase-alert'
    Invoke-Control 'Dismiss: Bought 2 × Potato seed.'
    if (Find-Control 'Dismiss: Bought 2 × Potato seed.') { throw 'The dismissed alert reappeared.' }
    Capture 'shop'
    Invoke-Control 'Settings'
    Invoke-Control 'Display preferences'
    Invoke-Control 'Warnings only'
    Invoke-Control 'Game preferences'
    Invoke-Control 'Auto-chain: on'
    Invoke-Control 'Inventory'
    Invoke-Control 'Potato seed ×8'
    Invoke-Control 'Sell at shop'
    Scroll-Game 960
    Type-GameText 'Search sellable items' 'POTATO'
    Invoke-Control 'Sell shown (1)' -Prefix
    Invoke-Control 'Cancel'
    Invoke-Control 'Sell shown (1)' -Prefix
    Invoke-Control 'Confirm'
    if (Find-Control 'Dismiss: Sold for ' -Prefix) { throw 'Warnings-only still shows purchase or sale pop-ups.' }
    Capture 'shop-after-filtered-sale'
    Invoke-Control 'Inventory'
    if (Find-Control 'Potato seed ×8') { throw 'The reviewed seed stack was not sold.' }
    if (!(Find-Control 'Shrimp ×10')) { throw 'Selling shown items touched the hidden food stack.' }
    Invoke-Control 'Bronze bar ×10'
    Invoke-Control 'Bronze bar · Smithing 1'
    Invoke-Control 'Queue Bronze bar ×5'
    Capture 'live-queue-warning'
    Invoke-Control 'Dismiss: Skipped Bronze bar: not ready.'
    Invoke-Control 'Settings'
    Invoke-Control 'Auto-chain: off'
    Invoke-Control 'Display preferences'
    Invoke-Control 'All messages'
    Invoke-Control 'Game preferences'
    Invoke-Control 'Tavern'
    Capture 'staff'
    Invoke-Control 'Games'
    Invoke-Control 'Morris'
    Invoke-Control 'Play'
    Invoke-Control 'Morris cell 1: Empty'
    Capture 'morris'
    Invoke-Control 'Settings'
    Invoke-Control 'Save and return to title'
    Invoke-Control 'Continue'
    Invoke-Control 'Tavern'
    $root = Root
    $cell = $root.FindFirst([Windows.Automation.TreeScope]::Descendants,
        [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::NameProperty, 'Morris cell 1: Yours'))
    if (!$cell) { throw 'The Morris round did not survive returning to the title.' }
    Invoke-Control 'Dice'
    Invoke-Control 'Roll dice'
    Capture 'dice'
    Invoke-Control 'Pets'
    Capture 'pets'
    Invoke-Control 'Housing'
    Capture 'house'
    Invoke-Control 'Church'
    Capture 'church'
    Invoke-Control 'Settings'
    Invoke-Control 'Tracking count: on'
    Invoke-Control 'Display preferences'
    Invoke-Control 'Light'
    Invoke-Control 'Large text'
    Invoke-Control 'High contrast: off'
    Invoke-Control 'Plain font: off'
    Invoke-Control 'Reduced motion: off'
    Capture 'display-preferences'
    Invoke-Control 'Normal text'
    Invoke-Control 'High contrast: on'
    Invoke-Control 'Plain font: on'
    Invoke-Control 'Inventory'
    Invoke-Control 'Tracking board'
    Invoke-Control 'Story'
    Capture 'tracking-board'
    Invoke-Control 'Complete your first quest'
    $offer = Find-Control 'Accept quest'
    if (!$offer -or $offer.Current.BoundingRectangle.Bottom -gt ((Root).Current.BoundingRectangle.Bottom - 60)) {
        Scroll-Game -480
    }
    Invoke-Control 'Accept quest'
    Invoke-Control 'Tracking board'
    Invoke-Control 'Collect Tin ore'
    $tin = Find-Control 'Start Tin rock'
    if (!$tin -or $tin.Current.IsOffscreen) { throw 'Expected the tracked Tin rock recipe to be in view.' }
    Capture 'tracked-tin-rock'
    Invoke-Control 'Search'
    foreach ($character in 'TIN ROCK'.ToCharArray()) {
        Send-GameMessage 0x0102 ([IntPtr][int]$character) ([IntPtr]1)
    }
    Start-Sleep -Milliseconds 600
    if (!(Find-Control 'Tin rock · Action')) { throw 'Expected the case-insensitive Tin rock action result.' }
    Capture 'global-search'
    Send-GameMessage 0x0100 ([IntPtr]13) ([IntPtr]1)
    Send-GameMessage 0x0101 ([IntPtr]13) ([IntPtr]1)
    Start-Sleep -Milliseconds 540
    if (!(Find-Control 'Start Tin rock')) { throw 'Expected Enter to open and reveal Tin rock.' }
    Capture 'inventory-light'
    Invoke-Control 'Routines'
    Invoke-Control 'Add rule'
    Invoke-Control 'Change condition'
    Invoke-Control 'During the day'
    Invoke-Control 'Routines on'
    Capture 'routines'
    # Disabling the automation does not stop work it already started.
    if (Find-Control 'Stop activity') { Invoke-Control 'Stop activity' }
    Invoke-Control 'ADVENTURE     +'
    Invoke-Control 'Weekly boss'
    Capture 'weekly'
    Invoke-Control 'Omens'
    Capture 'omens'
    Invoke-Control 'Festival'
    Capture 'festival'
    Invoke-Control 'Inventory'
    Invoke-Control 'ADVENTURE     −'
    Invoke-Control 'Forge'
    Invoke-Control 'Relic Forge'
    Invoke-Control 'Fuse'
    Capture 'forge'
    Invoke-Control 'Inventory'
    Invoke-Control 'TOWN     −'
    Invoke-Control 'Fishing'
    Invoke-Control 'Dawn River · Lv 1 · Mastery 1'
    Scroll-Game -480
    Invoke-Control 'Cast line'
    Start-Sleep -Milliseconds 3700
    Invoke-Control 'Reel in'
    Capture 'fishing'
    Invoke-Control 'Farming'
    Invoke-Control 'Select empty plot'
    Capture 'farming'
    Invoke-Control 'Thieving'
    Capture 'thieving'
    Invoke-Control 'Inventory'
    Invoke-Control 'GATHERING     −'
    Invoke-Control 'PROGRESS     +'
    Invoke-Control 'Quests'
    Capture 'tasks'
    Invoke-Control 'Ascension'
    Invoke-Control 'Life record'
    if (!(Find-Control 'Current life 1' -Prefix) -or !(Find-Control 'No finished lives yet.')) {
        throw 'A fresh hero did not show the current life and empty history.'
    }
    Capture 'life-record-fresh'
    Invoke-Control 'Rebirth'
    if (!(Find-Control 'Rebirth unlocks at total level' -Prefix) -or (Find-Control 'Ascend')) {
        throw 'Rebirth was not shown as locked for a fresh hero.'
    }
    Capture 'rebirth-locked'
    Invoke-Control 'Aether tree'
    Invoke-Control 'Fortune'
    Capture 'aether-tree'
    Invoke-Control 'Inventory'
    Invoke-Control 'PROGRESS     −'
    Invoke-Control 'TOWN     +'
    Invoke-Control 'Guilds'
    Capture 'guild-board'
    Invoke-Control 'Inventory'
    Invoke-Control 'TOWN     −'
    Invoke-Control 'ADVENTURE     +'
    Invoke-Control 'Slayer'
    Invoke-Control 'Bounties'
    Capture 'lodge-bounties'
    Invoke-Control 'Roaming beast'
    Capture 'lodge-roamer'
    Invoke-Control 'Crafts'
    Invoke-Control 'Take craft task'
    Capture 'lodge-craft'
    Invoke-Control 'Compendium'
    Invoke-Control 'Legends'
    Capture 'legends'
    Invoke-Control 'Endless Tower'
    Capture 'tower-rivals'
    Invoke-Control 'Combat preparation'
    Invoke-Control 'Tactics'
    Invoke-Control 'Brace for charged strikes · On'
    Invoke-Control 'Brace for charged strikes · Off'
    Invoke-Control 'Combat preparation'
    Invoke-Control 'Climb from floor 1'
    Capture 'tower-encounter'
    Invoke-Control 'Leave floor 1'
    Invoke-Control 'World map'
    Invoke-Control 'Zoom in'
    Invoke-Control 'Pan right'
    Capture 'world-map-zoomed'
    Invoke-Control 'Show all'
    Capture 'world-map'
    Invoke-Control 'Enter full map'
    Invoke-Control 'Zoom in'
    Capture 'world-map-expanded'
    Invoke-Control 'Exit full map'
    Invoke-Control 'Show all'
    Invoke-Control 'Dawn Meadows · Level 1 · 0/3 creatures'
    Invoke-Control 'Back to world map'
    Invoke-Control 'Hero'
    Invoke-Control 'Edit appearance'
    Invoke-Control 'the Apprentice'
    Capture 'appearance-title'
    Invoke-Control 'No title'
    Invoke-Control 'Close appearance'
    Invoke-Control 'PROGRESS     +'
    Invoke-Control 'Journal'
    Invoke-Control 'Memories'
    Capture 'journal-memories'
    # A second reopen supplies another real wall-clock sample without a ten-minute wait.
    Invoke-Control 'Settings'
    Invoke-Control 'Save and return to title'
    Invoke-Control 'Continue'
    Invoke-Control 'ADVENTURE     −'
    Invoke-Control 'Statistics'
    Capture 'statistics'
    Invoke-Control 'Earlier XP / hour sample'
    Capture 'statistics-sample'
    Invoke-Control 'Later XP / hour sample'
    Invoke-Control 'Show XP / hour data'
    Capture 'statistics-data'
    Invoke-Control 'Hide XP / hour data'
    Invoke-Control 'Settings'
    Invoke-Control 'Game preferences'
    Invoke-Control 'Offline recap: on'
    Invoke-Control 'Save and recovery'
    Invoke-Control 'Make manual backup'
    Capture 'save-and-recovery'
    Invoke-Control 'Game preferences'
    Invoke-Control 'Offline recap: off'
    Invoke-Control 'Save and recovery'
    Invoke-Control 'Review Manual backup'
    Capture 'confirm-backup'
    Invoke-Control 'Restore backup'
    Invoke-Control 'Game preferences'
    # Restoring the snapshot restored the old, off preference.
    Invoke-Control 'Offline recap: off'
    Invoke-Control 'Save and return to title'
    Invoke-Control 'Load Game'
    Invoke-Control 'Review backups'
    Invoke-Control 'Review Before replacement'
    Invoke-Control 'Restore backup'
    Invoke-Control 'Close backups'
    Invoke-Control 'Open slot'
    if ($CheckOfflineRecap) {
        Invoke-Control 'Settings'
        Invoke-Control 'Game preferences'
        Invoke-Control 'Offline recap: on'
        Invoke-Control 'Offline recap: off'
        Invoke-Control 'PROGRESS     −'
        Invoke-Control 'GATHERING     +'
        Invoke-Control 'Mining'
        if (Find-Control 'Stop activity') { Invoke-Control 'Stop activity' }
        Invoke-Control 'Start Copper rock'
        Invoke-Control 'Settings'
        Invoke-Control 'Save and return to title'
        Start-Sleep -Seconds 61
        Invoke-Control 'Continue'
        Capture 'offline-recap'
        Invoke-Control 'Continue after recap'
        Invoke-Control 'Stop activity'
    }
    Write-Output 'Native UI smoke passed.'
} catch {
    if (!$client.HasExited) {
        Capture 'failure'
        (Root).FindAll([Windows.Automation.TreeScope]::Descendants, [Windows.Automation.Condition]::TrueCondition) |
            ForEach-Object { $_.Current.Name } | Where-Object { $_ }
    }
    if ($startOptions.RedirectStandardError -and (Test-Path $startOptions.RedirectStandardError)) {
        Get-Content -LiteralPath $startOptions.RedirectStandardError
    }
    throw
} finally {
    if ($client -and !$client.HasExited) { $null = $client.CloseMainWindow() }
}
