package com.tverma101.smartnotes;

import android.app.Activity;
import android.os.Bundle;
import android.view.WindowInsets;
import android.view.WindowInsetsController;
import android.view.WindowManager.LayoutParams;

public final class Main extends Activity {
    @Override
    protected void onCreate(Bundle saved) {
        super.onCreate(saved);
        LayoutParams p = getWindow().getAttributes();
        p.layoutInDisplayCutoutMode = LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_ALWAYS;
        getWindow().setAttributes(p);
        getWindow().setDecorFitsSystemWindows(false);
        setContentView(new Pad(this));
    }

    @Override
    public void onWindowFocusChanged(boolean focused) {
        super.onWindowFocusChanged(focused);
        WindowInsetsController c = getWindow().getInsetsController();
        if (focused && c != null) {
            c.setSystemBarsBehavior(WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE);
            c.hide(WindowInsets.Type.systemBars());
        }
    }

    @Override
    public void onBackPressed() {
        if (!Pad.back()) super.onBackPressed();
    }
}
