package com.tverma101.smartnotes;

import android.app.Activity;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.graphics.Insets;
import android.net.Uri;
import android.os.Bundle;
import android.system.ErrnoException;
import android.system.Os;
import android.view.WindowInsets;
import android.view.WindowInsetsController;
import android.view.WindowManager.LayoutParams;
import android.widget.FrameLayout;
import java.util.TimeZone;

public final class Main extends Activity {
    /** The window on screen. Replies from Rust outlive any one of them. */
    private static volatile Main top;
    private static boolean listening;
    /** BASE in theme.rs. */
    private static final int BASE = 0xfff4f6f3;

    private Pad pad;

    @Override
    protected void onCreate(Bundle saved) {
        super.onCreate(saved);
        LayoutParams p = getWindow().getAttributes();
        p.layoutInDisplayCutoutMode = LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_ALWAYS;
        getWindow().setAttributes(p);
        getWindow().setDecorFitsSystemWindows(false);
        try {
            Os.setenv("SMARTNOTES_DIR", getFilesDir().getPath(), true);
            int minutes = TimeZone.getDefault().getOffset(System.currentTimeMillis()) / 60000;
            Os.setenv("SMARTNOTES_TZ", Integer.toString(minutes), true);
        } catch (ErrnoException e) {
            throw new IllegalStateException(e);
        }
        top = this;
        pad = new Pad(this);
        FrameLayout frame = new FrameLayout(this);
        frame.setBackgroundColor(BASE);
        frame.addView(pad);
        // The clock stays in view; the page runs under the gesture bar.
        frame.setOnApplyWindowInsetsListener((v, in) -> {
            Insets top = in.getInsets(WindowInsets.Type.statusBars() | WindowInsets.Type.displayCutout());
            Insets low = in.getInsets(WindowInsets.Type.tappableElement());
            v.setPadding(Math.max(top.left, low.left), top.top, Math.max(top.right, low.right), Math.max(top.bottom, low.bottom));
            return in;
        });
        setContentView(frame);
        getWindow().setStatusBarColor(0);
        getWindow().setNavigationBarColor(0);
        getWindow().setNavigationBarContrastEnforced(false);
        int dark = WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS | WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS;
        getWindow().getInsetsController().setSystemBarsAppearance(dark, dark);
        pad.requestFocus();
        if (!listening) {
            listening = true;
            new Thread(Main::listen, "asks").start();
        }
    }

    private static void listen() {
        while (true) {
            long ask = Pad.next();
            Main m = top;
            m.runOnUiThread(() -> m.answer((int) (ask & 255), ask >> 8));
        }
    }

    private void answer(int what, long id) {
        switch (what) {
            case Pad.KEYBOARD:
                pad.type(id != 0);
                break;
            case Pad.PICTURE:
                pick(what, id, new Intent(Intent.ACTION_OPEN_DOCUMENT).setType("image/*"));
                break;
            case Pad.PDF:
                pick(what, id, new Intent(Intent.ACTION_OPEN_DOCUMENT).setType("application/pdf"));
                break;
            case Pad.EXPORT:
                pick(what, id, new Intent(Intent.ACTION_CREATE_DOCUMENT).setType("application/pdf")
                        .putExtra(Intent.EXTRA_TITLE, Files.name(this) + ".pdf"));
                break;
            case Pad.RECORD:
                if (checkSelfPermission("android.permission.RECORD_AUDIO") == PackageManager.PERMISSION_GRANTED) {
                    Sound.record(this, id);
                } else {
                    // Say yes, then press record again.
                    requestPermissions(new String[] {"android.permission.RECORD_AUDIO"}, what);
                    Pad.done(Pad.RECORD, id, 0);
                }
                break;
            case Pad.STOP_RECORDING:
                Sound.stopRecording();
                break;
            case Pad.PLAY:
                Sound.play(this, id);
                break;
            case Pad.STOP_PLAYING:
                Sound.stopPlaying();
                break;
        }
    }

    // ---- choosing files ----

    private long picking;

    private void pick(int what, long id, Intent i) {
        picking = id;
        startActivityForResult(i.addCategory(Intent.CATEGORY_OPENABLE), what);
    }

    @Override
    protected void onSaveInstanceState(Bundle b) {
        super.onSaveInstanceState(b);
        b.putLong("picking", picking);
    }

    @Override
    protected void onRestoreInstanceState(Bundle b) {
        super.onRestoreInstanceState(b);
        picking = b.getLong("picking");
    }

    @Override
    protected void onActivityResult(int what, int result, Intent data) {
        Uri from = data == null ? null : data.getData();
        if (result != RESULT_OK || from == null) return;
        long id = picking;
        new Thread(() -> {
            if (what == Pad.PICTURE) Files.picture(this, from, id);
            if (what == Pad.PDF) Files.pdf(this, from, id);
            if (what == Pad.EXPORT) Files.export(this, from);
        }, "files").start();
    }

    // ---- the window ----

    @Override
    protected void onPause() {
        Pad.save();
        super.onPause();
    }

    @Override
    protected void onStop() {
        Sound.stopPlaying();
        Pad.done(Pad.PLAY, 0, 0);
        super.onStop();
    }

    @Override
    public void onBackPressed() {
        if (!Pad.back()) moveTaskToBack(true);
    }
}
