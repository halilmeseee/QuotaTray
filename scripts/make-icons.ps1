param(
    [Parameter(Mandatory = $true)][string]$SourcePath,
    [string]$OutDir = (Join-Path (Split-Path -Parent $PSScriptRoot) 'src-tauri\icons')
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

if (-not (Test-Path -LiteralPath $SourcePath)) {
    throw "Source image not found: $SourcePath"
}

New-Item -ItemType Directory -Force -Path $OutDir | Out-Null

$csharp = @'
using System;
using System.Collections.Generic;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Imaging;
using System.IO;
using System.Runtime.InteropServices;

public static class IconBuilder
{
    public static void BuildAll(string sourcePath, string outDir)
    {
        Bitmap cropped;
        using (var srcRaw = new Bitmap(sourcePath))
        using (var src = ToArgb32(srcRaw))
        {
            RemoveExteriorBackground(src);
            cropped = CropAndPadSquare(src);
        }

        try
        {
            // Direct PNG outputs
            SavePng(cropped, 512, Path.Combine(outDir, "icon.png"));
            SavePng(cropped, 32,  Path.Combine(outDir, "32x32.png"));
            SavePng(cropped, 128, Path.Combine(outDir, "128x128.png"));
            SavePng(cropped, 256, Path.Combine(outDir, "128x128@2x.png"));
            SavePng(cropped, 64,  Path.Combine(outDir, "tray.png"));

            // Multi-size ICO (PNG-compressed entries)
            int[] icoSizes = { 16, 24, 32, 48, 64, 128, 256 };
            WriteIco(cropped, icoSizes, Path.Combine(outDir, "icon.ico"));

            // ICNS (ic07=128, ic08=256, ic09=512)
            WriteIcns(cropped, Path.Combine(outDir, "icon.icns"));
        }
        finally
        {
            cropped.Dispose();
        }
    }

    private static Bitmap ToArgb32(Bitmap src)
    {
        var bmp = new Bitmap(src.Width, src.Height, PixelFormat.Format32bppArgb);
        using (var g = Graphics.FromImage(bmp))
        {
            g.CompositingMode = CompositingMode.SourceCopy;
            g.DrawImage(src, 0, 0, src.Width, src.Height);
        }
        return bmp;
    }

    private static void RemoveExteriorBackground(Bitmap bmp)
    {
        int w = bmp.Width;
        int h = bmp.Height;
        var rect = new Rectangle(0, 0, w, h);
        var data = bmp.LockBits(rect, ImageLockMode.ReadWrite, PixelFormat.Format32bppArgb);
        int stride = data.Stride;
        byte[] buf = new byte[stride * h];
        Marshal.Copy(data.Scan0, buf, 0, buf.Length);

        // Estimate exterior background color from the four corners (handles light or dark exteriors)
        int[,] corners = { { 0, 0 }, { w - 1, 0 }, { 0, h - 1 }, { w - 1, h - 1 } };
        double bgR = 0, bgG = 0, bgB = 0;
        for (int i = 0; i < 4; i++)
        {
            int off = corners[i, 1] * stride + corners[i, 0] * 4;
            bgB += buf[off];
            bgG += buf[off + 1];
            bgR += buf[off + 2];
        }
        bgR /= 4.0;
        bgG /= 4.0;
        bgB /= 4.0;

        // Probe interior near edges to gauge contrast against exterior
        int[,] probes = {
            { w / 2, Math.Max(0, h / 16) },
            { w / 2, Math.Min(h - 1, h - 1 - h / 16) },
            { Math.Max(0, w / 16), h / 2 },
            { Math.Min(w - 1, w - 1 - w / 16), h / 2 }
        };
        double maxContrast = 0.0;
        for (int i = 0; i < 4; i++)
        {
            int off = probes[i, 1] * stride + probes[i, 0] * 4;
            double dr = buf[off + 2] - bgR;
            double dg = buf[off + 1] - bgG;
            double db = buf[off] - bgB;
            double dist = Math.Sqrt(dr * dr + dg * dg + db * db);
            if (dist > maxContrast) maxContrast = dist;
        }
        int chanTol = (int)Math.Round(Math.Max(10.0, Math.Min(32.0, maxContrast * 0.22)));
        double distTolSq = (chanTol * 1.45) * (chanTol * 1.45);

        bool[] exterior = new bool[w * h];
        var queue = new Queue<int>(w * 4);

        // Seed border pixels matching exterior background color
        for (int x = 0; x < w; x++)
        {
            TryEnqueueExterior(x, 0, w, stride, buf, bgR, bgG, bgB, chanTol, distTolSq, exterior, queue);
            TryEnqueueExterior(x, h - 1, w, stride, buf, bgR, bgG, bgB, chanTol, distTolSq, exterior, queue);
        }
        for (int y = 1; y < h - 1; y++)
        {
            TryEnqueueExterior(0, y, w, stride, buf, bgR, bgG, bgB, chanTol, distTolSq, exterior, queue);
            TryEnqueueExterior(w - 1, y, w, stride, buf, bgR, bgG, bgB, chanTol, distTolSq, exterior, queue);
        }

        // BFS flood-fill exterior background
        while (queue.Count > 0)
        {
            int idx = queue.Dequeue();
            int x = idx % w;
            int y = idx / w;

            if (x > 0)     TryEnqueueExterior(x - 1, y, w, stride, buf, bgR, bgG, bgB, chanTol, distTolSq, exterior, queue);
            if (x < w - 1) TryEnqueueExterior(x + 1, y, w, stride, buf, bgR, bgG, bgB, chanTol, distTolSq, exterior, queue);
            if (y > 0)     TryEnqueueExterior(x, y - 1, w, stride, buf, bgR, bgG, bgB, chanTol, distTolSq, exterior, queue);
            if (y < h - 1) TryEnqueueExterior(x, y + 1, w, stride, buf, bgR, bgG, bgB, chanTol, distTolSq, exterior, queue);
        }

        // Set exterior pixels fully transparent
        for (int y = 0; y < h; y++)
        {
            int row = y * stride;
            int yw = y * w;
            for (int x = 0; x < w; x++)
            {
                if (exterior[yw + x])
                {
                    buf[row + x * 4 + 3] = 0;
                }
            }
        }

        // Collect 4px edge band + 2px interior reference band for generic AA de-fringing
        bool[] ring = new bool[w * h];
        Array.Copy(exterior, ring, exterior.Length);
        const int edgeBandPx = 4;
        const int refBandPx = 2;
        var edgePixels = new List<int>();
        double fgR = 0, fgG = 0, fgB = 0;
        int fgCount = 0;

        for (int step = 0; step < edgeBandPx + refBandPx; step++)
        {
            var nextBand = new List<int>();
            for (int y = 0; y < h; y++)
            {
                int yw = y * w;
                for (int x = 0; x < w; x++)
                {
                    int idx = yw + x;
                    if (ring[idx]) continue;

                    bool touches =
                        (x > 0     && ring[idx - 1]) ||
                        (x < w - 1 && ring[idx + 1]) ||
                        (y > 0     && ring[idx - w]) ||
                        (y < h - 1 && ring[idx + w]);

                    if (touches) nextBand.Add(idx);
                }
            }

            foreach (int idx in nextBand)
            {
                ring[idx] = true;
                if (step < edgeBandPx)
                {
                    edgePixels.Add(idx);
                }
                else
                {
                    int x = idx % w;
                    int y = idx / w;
                    int off = y * stride + x * 4;
                    int b = buf[off], g = buf[off + 1], r = buf[off + 2];
                    int maxC = Math.Max(r, Math.Max(g, b));
                    int minC = Math.Min(r, Math.Min(g, b));
                    if ((maxC - minC) <= 28)
                    {
                        fgR += r; fgG += g; fgB += b;
                        fgCount++;
                    }
                }
            }
        }

        if (fgCount > 0)
        {
            fgR /= fgCount;
            fgG /= fgCount;
            fgB /= fgCount;

            double dR = fgR - bgR;
            double dG = fgG - bgG;
            double dB = fgB - bgB;
            double denom = dR * dR + dG * dG + dB * dB;

            if (denom > 400.0)
            {
                foreach (int idx in edgePixels)
                {
                    int x = idx % w;
                    int y = idx / w;
                    int off = y * stride + x * 4;
                    int b = buf[off], g = buf[off + 1], r = buf[off + 2];

                    double t = ((r - bgR) * dR + (g - bgG) * dG + (b - bgB) * dB) / denom;
                    if (t >= 0.98) continue;

                    double alpha = t < 0.0 ? 0.0 : t;
                    double pR = bgR + alpha * dR;
                    double pG = bgG + alpha * dG;
                    double pB = bgB + alpha * dB;
                    double perpSq = (r - pR) * (r - pR) + (g - pG) * (g - pG) + (b - pB) * (b - pB);

                    // Only de-fringe pixels blended along the bg->fg transition
                    if (perpSq <= 28.0 * 28.0)
                    {
                        if (alpha > 0.02)
                        {
                            buf[off + 3] = (byte)Math.Round(alpha * 255.0);
                            buf[off]     = ClampByte((b - (1.0 - alpha) * bgB) / alpha);
                            buf[off + 1] = ClampByte((g - (1.0 - alpha) * bgG) / alpha);
                            buf[off + 2] = ClampByte((r - (1.0 - alpha) * bgR) / alpha);
                        }
                        else
                        {
                            buf[off + 3] = 0;
                        }
                    }
                }
            }
        }

        Marshal.Copy(buf, 0, data.Scan0, buf.Length);
        bmp.UnlockBits(data);
    }

    private static void TryEnqueueExterior(
        int x, int y, int w, int stride, byte[] buf,
        double bgR, double bgG, double bgB, int chanTol, double distTolSq,
        bool[] exterior, Queue<int> queue)
    {
        int idx = y * w + x;
        if (exterior[idx]) return;

        int off = y * stride + x * 4;
        double db = buf[off] - bgB;
        double dg = buf[off + 1] - bgG;
        double dr = buf[off + 2] - bgR;

        if (Math.Abs(dr) <= chanTol && Math.Abs(dg) <= chanTol && Math.Abs(db) <= chanTol &&
            (dr * dr + dg * dg + db * db) <= distTolSq)
        {
            exterior[idx] = true;
            queue.Enqueue(idx);
        }
    }

    private static byte ClampByte(double v)
    {
        if (v < 0.0) return 0;
        if (v > 255.0) return 255;
        return (byte)Math.Round(v);
    }

    private static Bitmap CropAndPadSquare(Bitmap bmp)
    {
        int w = bmp.Width;
        int h = bmp.Height;
        var data = bmp.LockBits(new Rectangle(0, 0, w, h), ImageLockMode.ReadOnly, PixelFormat.Format32bppArgb);
        int stride = data.Stride;
        byte[] buf = new byte[stride * h];
        Marshal.Copy(data.Scan0, buf, 0, buf.Length);
        bmp.UnlockBits(data);

        int minX = w, minY = h, maxX = -1, maxY = -1;
        for (int y = 0; y < h; y++)
        {
            int row = y * stride;
            for (int x = 0; x < w; x++)
            {
                if (buf[row + x * 4 + 3] > 8)
                {
                    if (x < minX) minX = x;
                    if (x > maxX) maxX = x;
                    if (y < minY) minY = y;
                    if (y > maxY) maxY = y;
                }
            }
        }

        if (maxX < minX || maxY < minY)
            throw new InvalidOperationException("No opaque pixels remained after background removal.");

        int cropW = maxX - minX + 1;
        int cropH = maxY - minY + 1;
        int side = Math.Max(cropW, cropH);

        var square = new Bitmap(side, side, PixelFormat.Format32bppArgb);
        using (var g = Graphics.FromImage(square))
        {
            g.Clear(Color.Transparent);
            g.CompositingMode = CompositingMode.SourceCopy;
            int ox = (side - cropW) / 2;
            int oy = (side - cropH) / 2;
            g.DrawImage(bmp, new Rectangle(ox, oy, cropW, cropH), new Rectangle(minX, minY, cropW, cropH), GraphicsUnit.Pixel);
        }
        return square;
    }

    private static Bitmap ResizeHighQuality(Bitmap src, int size)
    {
        // Multi-step halving downscale avoids aliasing on small icon sizes (16/24/32)
        Bitmap current = src;
        bool ownsCurrent = false;

        try
        {
            while (current.Width > size * 2)
            {
                int next = Math.Max(size, current.Width / 2);
                var step = ResizeOnce(current, next);
                if (ownsCurrent) current.Dispose();
                current = step;
                ownsCurrent = true;
            }

            if (current.Width == size && current.Height == size && ownsCurrent)
            {
                ownsCurrent = false;
                return current;
            }

            var finalBmp = ResizeOnce(current, size);
            return finalBmp;
        }
        finally
        {
            if (ownsCurrent) current.Dispose();
        }
    }

    private static Bitmap ResizeOnce(Bitmap src, int size)
    {
        var dst = new Bitmap(size, size, PixelFormat.Format32bppArgb);
        using (var g = Graphics.FromImage(dst))
        using (var ia = new ImageAttributes())
        {
            g.Clear(Color.Transparent);
            g.CompositingMode = CompositingMode.SourceCopy;
            g.CompositingQuality = CompositingQuality.HighQuality;
            g.InterpolationMode = InterpolationMode.HighQualityBicubic;
            g.SmoothingMode = SmoothingMode.HighQuality;
            g.PixelOffsetMode = PixelOffsetMode.HighQuality;
            ia.SetWrapMode(WrapMode.TileFlipXY);
            g.DrawImage(src, new Rectangle(0, 0, size, size), 0, 0, src.Width, src.Height, GraphicsUnit.Pixel, ia);
        }
        if (size <= 24)
        {
            // Eliminate sub-pixel bicubic alpha ringing at transparent outer corners
            var rect = new Rectangle(0, 0, size, size);
            var data = dst.LockBits(rect, ImageLockMode.ReadWrite, PixelFormat.Format32bppArgb);
            byte[] buf = new byte[data.Stride * size];
            Marshal.Copy(data.Scan0, buf, 0, buf.Length);
            for (int y = 0; y < size; y++)
            {
                int row = y * data.Stride;
                for (int x = 0; x < size; x++)
                {
                    if (buf[row + x * 4 + 3] <= 12)
                    {
                        buf[row + x * 4 + 3] = 0;
                    }
                }
            }
            Marshal.Copy(buf, 0, data.Scan0, buf.Length);
            dst.UnlockBits(data);
        }
        return dst;
    }

    private static byte[] EncodePng(Bitmap src, int size)
    {
        using (var resized = ResizeHighQuality(src, size))
        using (var ms = new MemoryStream())
        {
            resized.Save(ms, ImageFormat.Png);
            return ms.ToArray();
        }
    }

    private static void SavePng(Bitmap src, int size, string path)
    {
        File.WriteAllBytes(path, EncodePng(src, size));
    }

    private static void WriteIco(Bitmap src, int[] sizes, string path)
    {
        var blobs = new byte[sizes.Length][];
        for (int i = 0; i < sizes.Length; i++)
        {
            blobs[i] = EncodePng(src, sizes[i]);
        }

        using (var fs = new FileStream(path, FileMode.Create, FileAccess.Write))
        using (var bw = new BinaryWriter(fs))
        {
            // ICONDIR
            bw.Write((ushort)0);
            bw.Write((ushort)1);
            bw.Write((ushort)sizes.Length);

            int offset = 6 + 16 * sizes.Length;
            for (int i = 0; i < sizes.Length; i++)
            {
                byte dim = sizes[i] >= 256 ? (byte)0 : (byte)sizes[i];
                bw.Write(dim);                  // width
                bw.Write(dim);                  // height
                bw.Write((byte)0);              // color count
                bw.Write((byte)0);              // reserved
                bw.Write((ushort)1);            // planes
                bw.Write((ushort)32);           // bit count
                bw.Write((uint)blobs[i].Length);// bytes in resource
                bw.Write((uint)offset);         // image offset
                offset += blobs[i].Length;
            }

            for (int i = 0; i < sizes.Length; i++)
            {
                bw.Write(blobs[i]);
            }
        }
    }

    private static void WriteIcns(Bitmap src, string path)
    {
        var tags = new[] { "ic07", "ic08", "ic09" };
        var sizes = new[] { 128, 256, 512 };
        var blobs = new byte[sizes.Length][];
        int totalSize = 8;

        for (int i = 0; i < sizes.Length; i++)
        {
            blobs[i] = EncodePng(src, sizes[i]);
            totalSize += 8 + blobs[i].Length;
        }

        using (var fs = new FileStream(path, FileMode.Create, FileAccess.Write))
        {
            WriteAscii4(fs, "icns");
            WriteBE32(fs, totalSize);
            for (int i = 0; i < sizes.Length; i++)
            {
                WriteAscii4(fs, tags[i]);
                WriteBE32(fs, 8 + blobs[i].Length);
                fs.Write(blobs[i], 0, blobs[i].Length);
            }
        }
    }

    private static void WriteAscii4(Stream s, string tag)
    {
        for (int i = 0; i < 4; i++) s.WriteByte((byte)tag[i]);
    }

    private static void WriteBE32(Stream s, int val)
    {
        s.WriteByte((byte)((val >> 24) & 0xFF));
        s.WriteByte((byte)((val >> 16) & 0xFF));
        s.WriteByte((byte)((val >> 8) & 0xFF));
        s.WriteByte((byte)(val & 0xFF));
    }
}
'@

if (-not ('IconBuilder' -as [type])) {
    Add-Type -TypeDefinition $csharp -ReferencedAssemblies 'System.Drawing'
}

[IconBuilder]::BuildAll($SourcePath, $OutDir)
Write-Host "Icons generated in $OutDir"
