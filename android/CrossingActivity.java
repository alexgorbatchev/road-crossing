package dev.gpui.mobile;

import android.os.Build;
import android.os.Bundle;
import android.os.SystemClock;
import android.view.DisplayCutout;
import android.view.KeyEvent;
import android.view.MotionEvent;
import android.view.WindowManager.LayoutParams;

/** Preserve the first pointer and the timestamps Android supplied, including
 * historical samples batched by the input dispatcher. */
public final class CrossingActivity extends GpuiInputActivity {
    private static native boolean event(int action, float x, float y, long time, long age);
    private int first = -1;
    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        // Route touches through the Activity instead of NativeActivity's
        // mouse emulation, which drops pointer identity and cancellation.
        getWindow().takeInputQueue(null);
        // Keep a single full-height surface even when the camera cutout
        // extends beyond the status bar. Only the controls need padding.
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
            LayoutParams params = getWindow().getAttributes();
            params.layoutInDisplayCutoutMode = Build.VERSION.SDK_INT >= Build.VERSION_CODES.R
                    ? LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_ALWAYS
                    : LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES;
            getWindow().setAttributes(params);
        }
        getWindow().getDecorView().setOnApplyWindowInsetsListener((view, insets) -> {
            float density = getResources().getDisplayMetrics().density;
            int top = insets.getSystemWindowInsetTop();
            int bottom = insets.getSystemWindowInsetBottom();
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
                DisplayCutout cutout = insets.getDisplayCutout();
                if (cutout != null) {
                    top = Math.max(top, cutout.getSafeInsetTop());
                    bottom = Math.max(bottom, cutout.getSafeInsetBottom());
                }
            }
            event(7, top/density, bottom/density, SystemClock.uptimeMillis(), 0);
            return view.onApplyWindowInsets(insets);
        });
    }

    private void point(int action, float x, float y, long time) {
        float scale = getResources().getDisplayMetrics().density;
        event(action, x/scale, y/scale, time,
                SystemClock.uptimeMillis()-time);
    }

    @Override public boolean dispatchTouchEvent(MotionEvent e) {
        int action = e.getActionMasked();
        if (action == MotionEvent.ACTION_DOWN) {
            first = e.getPointerId(0);
        }
        if (first < 0) return true;
        int index = e.findPointerIndex(first);
        if (index < 0 || action == MotionEvent.ACTION_CANCEL) {
            point(3, 0, 0, e.getEventTime());
            first = -1;
            return true;
        }
        if (action == MotionEvent.ACTION_POINTER_DOWN) return true;
        if (action == MotionEvent.ACTION_POINTER_UP) {
            if (index != e.getActionIndex()) return true;
            action = MotionEvent.ACTION_UP;
        }
        for (int i = 0; i < e.getHistorySize(); i++) {
            point(2, e.getHistoricalX(index, i), e.getHistoricalY(index, i),
                    e.getHistoricalEventTime(i));
        }
        point(action, e.getX(index), e.getY(index), e.getEventTime());
        if (action == MotionEvent.ACTION_UP) first = -1;
        return true;
    }

    private boolean signal(int action) {
        first = -1;
        return event(action, 0, 0, SystemClock.uptimeMillis(), 0);
    }

    @Override public boolean dispatchKeyEvent(KeyEvent e) {
        if (e.getKeyCode() != KeyEvent.KEYCODE_BACK) return super.dispatchKeyEvent(e);
        if (e.getAction() == KeyEvent.ACTION_UP && !e.isCanceled()) onBackPressed();
        return true;
    }

    @Override public void onBackPressed() {
        if (signal(4)) moveTaskToBack(true);
    }

    @Override public void onWindowFocusChanged(boolean focused) {
        signal(focused ? 6 : 5);
        super.onWindowFocusChanged(focused);
    }

    @Override protected void onResume() {
        super.onResume();
        // Reopening a singleTask activity can pause and resume it without
        // a window focus change. Re-enable input, leaving play paused.
        if (hasWindowFocus()) signal(6);
    }

    @Override protected void onPause() {
        signal(5);
        super.onPause();
    }
}
