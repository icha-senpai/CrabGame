param(
    [Parameter(Mandatory)][string]$EdgeDirectory,
    [Parameter(Mandatory)][string]$NativeDirectory
)

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
if (-not ('CreatorPixelAudit' -as [type])) {
    Add-Type @'
using System;
using System.Runtime.InteropServices;

public static class CreatorPixelAudit {
    public static long[] Compare(int width, int height, IntPtr a, int aStride, IntPtr b, int bStride) {
        var left = new byte[width * 4];
        var right = new byte[left.Length];
        long changed = 0, error = 0;
        int max = 0;
        for (int y = 0; y < height; y++) {
            Marshal.Copy(IntPtr.Add(a, y * aStride), left, 0, left.Length);
            Marshal.Copy(IntPtr.Add(b, y * bStride), right, 0, right.Length);
            for (int x = 0; x < left.Length; x += 4) {
                if (left[x + 3] != 255 || right[x + 3] != 255)
                    throw new ArgumentException("Both captures must be fully opaque.");
                int r = Math.Abs(left[x + 2] - right[x + 2]);
                int g = Math.Abs(left[x + 1] - right[x + 1]);
                int bl = Math.Abs(left[x] - right[x]);
                error += r + g + bl;
                if (r + g + bl != 0) changed++;
                max = Math.Max(max, Math.Max(r, Math.Max(g, bl)));
            }
        }
        return new[] { changed, error, (long)max };
    }
}
'@
}

# Compare the clean editor states. Hover/focus interaction captures are checked by
# the UI runners and are not equivalent frames (e.g., the pointer is not aligned).
$observations = Get-Content -LiteralPath (Join-Path $EdgeDirectory 'observations.json') -Raw | ConvertFrom-Json
$shots = @($observations.snapshots | Where-Object { $_.layout -and $_.id -notlike '*-tooltip' })
if (!$shots.Count) { throw 'No matched creator states in observations.json.' }

$results = foreach ($shot in $shots) {
    $edgePath = Join-Path $EdgeDirectory $shot.file
    $nativePath = Join-Path $NativeDirectory "$($shot.id).png"
    $edge = $native = $a = $b = $null
    try {
        $edge = [Drawing.Bitmap]::new((Resolve-Path -LiteralPath $edgePath).ProviderPath)
        $native = [Drawing.Bitmap]::new((Resolve-Path -LiteralPath $nativePath).ProviderPath)
        if ($edge.RawFormat.Guid -ne [Drawing.Imaging.ImageFormat]::Png.Guid -or
            $native.RawFormat.Guid -ne [Drawing.Imaging.ImageFormat]::Png.Guid) {
            throw "$($shot.id): both captures must be lossless PNGs."
        }
        if ($native.Width -ne $edge.Width -or $native.Height -ne $edge.Height -or
            $edge.Width -ne $shot.width -or $edge.Height -ne $shot.height) {
            throw "$($shot.id): viewport $($shot.width)x$($shot.height), Edge $($edge.Width)x$($edge.Height), desktop $($native.Width)x$($native.Height). Compare at 100% scaling."
        }
        $rect = [Drawing.Rectangle]::new(0, 0, $edge.Width, $edge.Height)
        $mode = [Drawing.Imaging.ImageLockMode]::ReadOnly
        $format = [Drawing.Imaging.PixelFormat]::Format32bppArgb
        $a = $edge.LockBits($rect, $mode, $format)
        $b = $native.LockBits($rect, $mode, $format)
        $changed, $errorSum, $max = [CreatorPixelAudit]::Compare(
            $rect.Width, $rect.Height, $a.Scan0, $a.Stride, $b.Scan0, $b.Stride)
        $pixels = $edge.Width * $edge.Height
        [pscustomobject]@{
            State = $shot.id
            DifferentPixels = $changed
            PercentDifferent = [Math]::Round(100.0 * $changed / $pixels, 3)
            MeanChannelError = [Math]::Round($errorSum / (3.0 * $pixels), 4)
            MaxChannelError = $max
        }
    } finally {
        if ($b) { $native.UnlockBits($b) }
        if ($a) { $edge.UnlockBits($a) }
        if ($edge) { $edge.Dispose() }
        if ($native) { $native.Dispose() }
    }
}
$results | Format-Table -AutoSize
if ($results | Where-Object { $_.DifferentPixels -ne 0 }) {
    throw 'Creator captures are not pixel-identical (exact RGB, no tolerance).'
}
