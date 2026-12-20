param(
    [Parameter(Mandatory)][uint16]$Port,
    [Parameter(Mandatory)][ValidatePattern('^parity-[a-z0-9-]+$')][string]$Database,
    [string]$DesktopPath = (Join-Path $PSScriptRoot '../remake/target/debug/crabgame-desktop.exe'),
    [string]$CaptureDirectory,
    [switch]$CheckOfflineRecap
)

# An interactive Windows desktop is required. Together with the in-memory module this
# opens a disposable anonymous hero; it does not load the user's existing identity.
$ErrorActionPreference = 'Stop'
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
function Find-Control([string]$Name) {
    $root = Root
    if ($root) {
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
function Press-GameKey([int]$Key) {
    # Send the physical scan as well as the virtual key; GPUI derives printable
    # bindings from both. Key-up includes the repeat/transition bits.
    Initialize-GameInput
    $scan = [long][CrabgameSmoke.Wheel]::MapVirtualKey([uint32]$Key, 0)
    $down = 1 -bor ($scan -shl 16)
    Send-GameMessage 0x0100 ([IntPtr]$Key) ([IntPtr]$down)
    Send-GameMessage 0x0101 ([IntPtr]$Key) ([IntPtr]($down -bor 3221225472))
    Start-Sleep -Milliseconds 550
}
function Invoke-Control([string]$Name) {
    $limit = [DateTime]::UtcNow.AddSeconds(7)
    do {
        $root = Root
        if ($root) {
            $query = [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::NameProperty, $Name)
            $matches = $root.FindAll([Windows.Automation.TreeScope]::Descendants, $query)
            # Prefer the top bar over duplicate links in a clipped scroll view.
            foreach ($el in ($matches | Sort-Object { $_.Current.BoundingRectangle.Top })) {
                $pattern = $null
                $bounds = $el.Current.BoundingRectangle
                if (!$el.Current.IsOffscreen -and !$bounds.IsEmpty -and
                    $el.TryGetCurrentPattern([Windows.Automation.InvokePattern]::Pattern, [ref]$pattern)) {
                    $pattern.Invoke()
                    Write-Output "Invoked $Name"
                    Start-Sleep -Milliseconds 420
                    return
                }
            }
        }
        Start-Sleep -Milliseconds 120
    } while ([DateTime]::UtcNow -lt $limit)
    throw "Could not invoke '$Name'."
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
try {
    Start-Sleep -Milliseconds 1100
    Invoke-Control 'Dark'
    Capture 'title'
    Invoke-Control 'New Game'
    Invoke-Control 'Artisan'
    Invoke-Control 'Next'
    Invoke-Control 'Next'
    Invoke-Control 'Roll a name'
    Invoke-Control 'Next'
    Invoke-Control 'Next'
    Invoke-Control 'Tutorial: on'
    Invoke-Control 'Gradual menus: on'
    Invoke-Control 'Begin adventure'
    Invoke-Control 'Continue'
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
    Invoke-Control 'Potato seed · 5 gold'
    Invoke-Control 'Buy 1 · 5 gold'
    Capture 'shop'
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
    Invoke-Control 'ADVENTURE     +'
    Invoke-Control 'Weekly Boss'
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
