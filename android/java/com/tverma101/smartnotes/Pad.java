package com.tverma101.smartnotes;

import android.content.Context;
import android.os.SystemClock;
import android.view.InputDevice;
import android.view.MotionEvent;
import android.view.Surface;
import android.view.SurfaceHolder;
import android.view.SurfaceView;

/** The whole window. Hands the screen and every pen sample to Rust. */
final class Pad extends SurfaceView implements SurfaceHolder.Callback {
    static {
        System.loadLibrary("smartnotes");
    }

    private static final int FINGER = 0, PEN = 1, ERASER = 2, MOUSE = 3;
    private static final int DOWN = 0, MOVE = 1, UP = 2, CANCEL = 3;

    static native void surface(Surface s, int w, int h, float density);
    static native void gone();
    static native void touch(int id, int kind, int phase, float x, float y, float pressure, float age);
    static native void hover();
    static native boolean back();

    private final float density;

    Pad(Context c) {
        super(c);
        density = getResources().getDisplayMetrics().density;
        getHolder().addCallback(this);
    }

    @Override
    public void surfaceCreated(SurfaceHolder h) {}

    @Override
    public void surfaceChanged(SurfaceHolder h, int format, int w, int hh) {
        h.getSurface().setFrameRate(120f, Surface.FRAME_RATE_COMPATIBILITY_DEFAULT);
        surface(h.getSurface(), w, hh, density);
    }

    @Override
    public void surfaceDestroyed(SurfaceHolder h) {
        gone();
    }

    private static int kind(MotionEvent e, int i) {
        switch (e.getToolType(i)) {
            case MotionEvent.TOOL_TYPE_STYLUS:
                return (e.getButtonState() & MotionEvent.BUTTON_STYLUS_PRIMARY) != 0 ? ERASER : PEN;
            case MotionEvent.TOOL_TYPE_ERASER:
                return ERASER;
            case MotionEvent.TOOL_TYPE_MOUSE:
                return MOUSE;
            default:
                return FINGER;
        }
    }

    @Override
    public boolean onTouchEvent(MotionEvent e) {
        int action = e.getActionMasked();
        // Samsung renumbers these while the S Pen button is held.
        if (action >= 211 && action <= 214) action -= 211;
        int at = e.getActionIndex();
        switch (action) {
            case MotionEvent.ACTION_DOWN:
                // Every sample as it happens, not one batch per screen refresh.
                requestUnbufferedDispatch(e);
                // fall through
            case MotionEvent.ACTION_POINTER_DOWN:
                send(e, at, DOWN);
                break;
            case MotionEvent.ACTION_MOVE:
                for (int h = 0; h < e.getHistorySize(); h++) {
                    float age = (SystemClock.uptimeMillis() - e.getHistoricalEventTime(h)) / 1000f;
                    for (int i = 0; i < e.getPointerCount(); i++) {
                        touch(e.getPointerId(i), kind(e, i), MOVE, e.getHistoricalX(i, h) / density,
                                e.getHistoricalY(i, h) / density, e.getHistoricalPressure(i, h), age);
                    }
                }
                for (int i = 0; i < e.getPointerCount(); i++) send(e, i, MOVE);
                break;
            case MotionEvent.ACTION_UP:
            case MotionEvent.ACTION_POINTER_UP:
                send(e, at, (e.getFlags() & MotionEvent.FLAG_CANCELED) != 0 ? CANCEL : UP);
                break;
            case MotionEvent.ACTION_CANCEL:
                send(e, at, CANCEL);
                break;
            default:
                return super.onTouchEvent(e);
        }
        return true;
    }

    private void send(MotionEvent e, int i, int phase) {
        float age = (SystemClock.uptimeMillis() - e.getEventTime()) / 1000f;
        touch(e.getPointerId(i), kind(e, i), phase, e.getX(i) / density, e.getY(i) / density, e.getPressure(i), age);
    }

    @Override
    public boolean onHoverEvent(MotionEvent e) {
        if (e.isFromSource(InputDevice.SOURCE_STYLUS)) hover();
        return true;
    }
}
