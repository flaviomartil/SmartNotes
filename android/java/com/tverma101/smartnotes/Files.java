package com.tverma101.smartnotes;

import android.content.Context;
import android.database.Cursor;
import android.graphics.Bitmap;
import android.graphics.Color;
import android.graphics.ImageDecoder;
import android.graphics.Matrix;
import android.graphics.pdf.PdfRenderer;
import android.net.Uri;
import android.os.ParcelFileDescriptor;
import android.provider.OpenableColumns;
import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.file.StandardCopyOption;

/** Pictures and PDFs, in and out of the notes folder. Not for the main thread. */
final class Files {
    /** A page, in pixels. Same shape as a page in model.rs. */
    private static final int PAGE_W = 1504, PAGE_H = 2000;
    private static final int LARGEST_PICTURE = 2000;
    /** Ids Rust sets aside for one PDF. */
    private static final int MOST_PAGES = 1000;

    static void picture(Context c, Uri from, long id) {
        try {
            Bitmap b = ImageDecoder.decodeBitmap(ImageDecoder.createSource(c.getContentResolver(), from), (d, info, s) -> {
                d.setAllocator(ImageDecoder.ALLOCATOR_SOFTWARE);
                int w = info.getSize().getWidth(), h = info.getSize().getHeight();
                float k = Math.min(1f, LARGEST_PICTURE / (float) Math.max(w, h));
                d.setTargetSize(Math.max(1, Math.round(w * k)), Math.max(1, Math.round(h * k)));
            });
            png(c, b, id);
            Pad.done(Pad.PICTURE, id, 1);
        } catch (IOException | RuntimeException e) {
            c.getMainExecutor().execute(() -> toast(c, "That picture won't open"));
        }
    }

    static void pdf(Context c, Uri from, long first) {
        int n = 0;
        try (ParcelFileDescriptor f = c.getContentResolver().openFileDescriptor(from, "r");
                PdfRenderer pdf = new PdfRenderer(f)) {
            c.getMainExecutor().execute(() -> toast(c, "Opening PDF"));
            java.nio.file.Files.write(new File(c.getFilesDir(), "name.txt").toPath(), title(c, from).getBytes("UTF-8"));
            Bitmap b = Bitmap.createBitmap(PAGE_W, PAGE_H, Bitmap.Config.ARGB_8888);
            int pages = Math.min(pdf.getPageCount(), MOST_PAGES);
            for (int i = 0; i < pages; i++) {
                try (PdfRenderer.Page p = pdf.openPage(i)) {
                    b.eraseColor(Color.WHITE);
                    float k = Math.min(PAGE_W / (float) p.getWidth(), PAGE_H / (float) p.getHeight());
                    Matrix m = new Matrix();
                    m.setScale(k, k);
                    m.postTranslate((PAGE_W - p.getWidth() * k) / 2, (PAGE_H - p.getHeight() * k) / 2);
                    p.render(b, null, m, PdfRenderer.Page.RENDER_MODE_FOR_DISPLAY);
                }
                png(c, b, first + i);
                n++;
            }
        } catch (IOException | RuntimeException e) {
            // Keep the pages that worked. With none, the app says so.
        }
        Pad.done(Pad.PDF, first, n);
    }

    static void export(Context c, Uri to) {
        try (InputStream in = java.nio.file.Files.newInputStream(new File(c.getFilesDir(), "export.pdf").toPath());
                OutputStream out = c.getContentResolver().openOutputStream(to, "wt")) {
            byte[] some = new byte[1 << 16];
            for (int n; (n = in.read(some)) > 0; ) out.write(some, 0, n);
            c.getMainExecutor().execute(() -> toast(c, "Saved"));
        } catch (IOException | RuntimeException e) {
            c.getMainExecutor().execute(() -> toast(c, "Couldn't save the PDF"));
        }
    }

    /** The note's name, left here by Rust. */
    static String name(Context c) {
        try {
            byte[] b = java.nio.file.Files.readAllBytes(new File(c.getFilesDir(), "name.txt").toPath());
            return new String(b, "UTF-8").replaceAll("[/\\\\:*?\"<>|\\p{Cntrl}]", " ").trim();
        } catch (IOException e) {
            return "Note";
        }
    }

    private static String title(Context c, Uri from) {
        String[] want = {OpenableColumns.DISPLAY_NAME};
        try (Cursor q = c.getContentResolver().query(from, want, null, null, null)) {
            if (q != null && q.moveToFirst() && !q.isNull(0)) return q.getString(0).replaceAll("(?i)\\.pdf$", "");
        }
        return "";
    }

    private static void png(Context c, Bitmap b, long id) throws IOException {
        File at = new File(c.getFilesDir(), "asset-" + id + ".png"), part = new File(c.getCacheDir(), "part.png");
        try (OutputStream out = new FileOutputStream(part)) {
            if (!b.compress(Bitmap.CompressFormat.PNG, 100, out)) throw new IOException("not a picture");
        }
        java.nio.file.Files.move(part.toPath(), at.toPath(), StandardCopyOption.REPLACE_EXISTING);
    }

    private static void toast(Context c, String s) {
        android.widget.Toast.makeText(c, s, android.widget.Toast.LENGTH_SHORT).show();
    }
}
