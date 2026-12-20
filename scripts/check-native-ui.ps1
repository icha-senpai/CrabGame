param(
    [Parameter(Mandatory)][uint16]$Port,
    [Parameter(Mandatory)][ValidatePattern('^parity-[a-z0-9-]+$')][string]$Database,
    [string]$DesktopPath = (Join-Path $PSScriptRoot '../remake/target/debug/crabgame-desktop.exe'),
    [string]$CaptureDirectory,
    [ValidateSet('Full', 'Rebirth', 'Recap', 'GuildNews', 'Realm')][string]$Scenario = 'Full',
    [switch]$CheckOfflineRecap
)

# An interactive Windows desktop is required. Together with the in-memory module this
# opens a disposable anonymous hero; it does not load the user's existing identity.
$ErrorActionPreference = 'Stop'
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
            # UI Automation can report clipped GPUI descendants as onscreen.
            if (!$bounds.IsEmpty -and $middle -gt ($window.Top + 150) -and $middle -lt ($window.Bottom - 12)) {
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
try {
    Start-Sleep -Milliseconds 1100
    if ($Scenario -notin 'GuildNews', 'Realm') { Invoke-Control 'Dark' }
    Capture 'title'
    Invoke-Control 'New Game'
    if ($Scenario -eq 'GuildNews') { Invoke-Control 'Warrior' } else { Invoke-Control 'Artisan' }
    Invoke-Control 'Next'
    Invoke-Control 'Next'
    Invoke-Control 'Roll a name'
    Invoke-Control 'Next'
    Invoke-Control 'Next'
    Invoke-Control 'Tutorial: on'
    Invoke-Control 'Gradual menus: on'
    Invoke-Control 'Begin adventure'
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
